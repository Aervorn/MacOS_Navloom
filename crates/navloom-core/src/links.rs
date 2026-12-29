//! Liens morts : est-ce que chaque page répond encore ? Lecture seule, aucun fichier modifié.
//!
//! On envoie un GET et on abandonne le corps dès les en-têtes (beaucoup de serveurs répondent
//! mal à HEAD). Les redirections sont suivies à la main, pour choisir à chaque saut s'il faut
//! vérifier le certificat : seuls les hôtes du réseau local peuvent en avoir un invalide.
//!
//! Sans connexion, tous les domaines semblent introuvables. Aucun lien n'est donc déclaré mort pour
//! cette raison sans avoir vérifié, juste après, qu'un autre site répond.

use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::future::Future;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use reqwest::{header, redirect, Client, Url};
use serde::Serialize;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 \
    (KHTML, like Gecko) Version/17.0 Safari/605.1.15";
const CONCURRENCY: usize = 16;
const RETRY_CONCURRENCY: usize = 6;
const PER_HOST: usize = 4;
const RETRY_DELAY: Duration = Duration::from_secs(5);
/// Interrogé pour savoir si la connexion marche, quand aucun site des favoris n'a encore répondu.
const REFERENCE: &str = "https://github.com/";

/// Pourquoi un lien n'est pas « vivant » ; l'interface traduit le code.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Reason {
    pub code: &'static str,
    pub value: Option<String>,
}

fn reason(code: &'static str) -> Reason {
    Reason { code, value: None }
}

fn with(code: &'static str, value: impl ToString) -> Reason {
    Reason { code, value: Some(value.to_string()) }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Alive,
    /// Répond, mais redirige ailleurs.
    Moved(Reason),
    Dead(Reason),
    /// DNS en échec : confirmé « mort » s'il l'est encore au second passage.
    Unresolved(Reason),
    /// On ne sait pas ; `true` : ça vaut la peine de réessayer.
    Uncertain(Reason, bool),
}

impl Verdict {
    fn is_retryable(&self) -> bool {
        matches!(self, Verdict::Unresolved(_) | Verdict::Uncertain(_, true))
    }

    /// Un serveur a répondu, même par une erreur : la connexion marche.
    fn answered(&self) -> bool {
        match self {
            Verdict::Alive | Verdict::Moved(_) => true,
            Verdict::Dead(r) | Verdict::Uncertain(r, _) => matches!(r.code, "http" | "redirectLoop"),
            Verdict::Unresolved(_) => false,
        }
    }
}

/// Box, imprimante, NAS… : réseau local ou machine elle-même.
pub fn is_private_host(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    // Une adresse IPv6 est entre crochets dans une URL.
    if let Some(ip) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        return ip.parse::<Ipv6Addr>().is_ok_and(|ip| ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local());
    }
    // Un nom sans point (« nas », « localhost ») n'existe pas sur Internet.
    if !host.contains('.')
        || [".local", ".lan", ".home.arpa", ".localdomain", ".internal"].iter().any(|s| host.ends_with(s))
    {
        return true;
    }
    host.parse::<Ipv4Addr>().is_ok_and(|ip| ip.is_private() || ip.is_loopback() || ip.is_link_local())
}

/// Une adresse d'Internet (ni box, ni NAS) : elle seule renseigne sur la connexion.
fn is_public(address: &str) -> bool {
    Url::parse(address).is_ok_and(|u| u.host_str().is_some_and(|h| !is_private_host(h)))
}

/// Nom introuvable. Celui d'un appareil local ne prouve rien : on est peut-être sur un autre réseau.
pub fn unresolved(host: &str) -> Verdict {
    if is_private_host(host) {
        Verdict::Uncertain(reason("dns"), true)
    } else {
        Verdict::Unresolved(reason("dns"))
    }
}

fn normalized_host(url: &Url) -> Option<String> {
    let host = url.host_str()?.to_ascii_lowercase();
    Some(host.strip_prefix("www.").map(str::to_string).unwrap_or(host))
}

/// http → https ou « /page/ » n'a rien d'anormal ; changer de site, ou atterrir sur l'accueil
/// alors qu'on visait une page précise (404 déguisée), si.
fn redirect_note(original: &Url, last: &Url) -> Option<Reason> {
    let target = normalized_host(last)?;
    if normalized_host(original).is_some_and(|h| h != target) {
        return Some(with("redirectHost", target));
    }
    let deep = !matches!(original.path(), "" | "/");
    (deep && matches!(last.path(), "" | "/")).then(|| reason("redirectHome"))
}

pub fn verdict(status: u16, original: &Url, last: &Url) -> Verdict {
    match status {
        200..=399 => redirect_note(original, last).map_or(Verdict::Alive, Verdict::Moved),
        404 | 410 => Verdict::Dead(with("http", status)),
        // Le serveur refuse un client automatique : la page existe très probablement.
        401 | 403 | 405 | 429 | 451 | 999 => Verdict::Alive,
        500..=599 => Verdict::Uncertain(with("http", status), true),
        _ => Verdict::Uncertain(with("http", status), false),
    }
}

pub(crate) fn classify(error: &reqwest::Error, url: &Url) -> Verdict {
    if error.is_timeout() {
        return Verdict::Uncertain(reason("timeout"), true);
    }
    let mut text = String::new();
    let mut certificate = false;
    let mut source: Option<&dyn Error> = Some(error);
    while let Some(e) = source {
        certificate |= e.downcast_ref::<native_tls::Error>().is_some();
        text.push_str(&e.to_string().to_ascii_lowercase());
        text.push('\n');
        source = e.source();
    }
    let private = url.host_str().is_some_and(is_private_host);
    if text.contains("dns error") {
        unresolved(url.host_str().unwrap_or_default())
    } else if certificate || text.contains("certificate") {
        Verdict::Uncertain(reason("tls"), false)
    } else if private && text.contains("no route to host") {
        // macOS refuse ainsi le réseau local à une app qui n'y a pas droit.
        Verdict::Uncertain(reason("localNetwork"), true)
    } else if error.is_connect() || error.is_request() {
        Verdict::Uncertain(reason("connectionLost"), true)
    } else {
        Verdict::Uncertain(with("network", error), true)
    }
}

/// Le vrai vérificateur.
#[derive(Clone)]
pub struct Checker {
    strict: Client,
    lenient: Client,
}

impl Checker {
    pub fn new() -> Result<Self, String> {
        let builder = || {
            Client::builder()
                .user_agent(USER_AGENT)
                .timeout(Duration::from_secs(8))
                .redirect(redirect::Policy::none())
        };
        Ok(Checker {
            strict: builder().build().map_err(|e| e.to_string())?,
            lenient: builder().danger_accept_invalid_certs(true).build().map_err(|e| e.to_string())?,
        })
    }

    pub async fn check(&self, address: &str) -> Verdict {
        let Ok(original) = Url::parse(address) else { return Verdict::Dead(reason("invalid")) };
        let mut url = original.clone();
        for _ in 0..10 {
            let client = if url.host_str().is_some_and(is_private_host) { &self.lenient } else { &self.strict };
            let response = client.get(url.clone()).header(header::ACCEPT, "text/html,*/*;q=0.8").send().await;
            let response = match response {
                Ok(response) => response,
                Err(e) => return classify(&e, &url),
            };
            let status = response.status().as_u16();
            let next = response
                .headers()
                .get(header::LOCATION)
                .and_then(|v| std::str::from_utf8(v.as_bytes()).ok())
                .and_then(|location| url.join(location).ok());
            match next {
                Some(next) if (300..400).contains(&status) && matches!(next.scheme(), "http" | "https") => url = next,
                _ => return verdict(status, &original, &url),
            }
        }
        Verdict::Uncertain(reason("redirectLoop"), false)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub pass: u8,
    pub done: usize,
    pub total: usize,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Finding {
    pub url: String,
    /// « dead », « uncertain » ou « moved ».
    pub category: &'static str,
    pub reason: Reason,
}

#[derive(Debug, Serialize)]
pub struct Report {
    /// Adresses distinctes vérifiées.
    pub checked: usize,
    pub findings: Vec<Finding>,
    pub cancelled: bool,
}

/// L'attente avant le second passage, interrompue par « Arrêter ».
pub(crate) async fn pause(delay: Duration, cancel: &AtomicBool) {
    let end = tokio::time::Instant::now() + delay;
    while !cancel.load(Ordering::Relaxed) && tokio::time::Instant::now() < end {
        tokio::time::sleep(Duration::from_millis(200).min(delay)).await;
    }
}

/// Des requêtes simultanées en nombre limité, au total et par hôte.
async fn pass<F, Fut>(
    urls: &[String],
    check: &F,
    concurrency: usize,
    number: u8,
    cancel: &AtomicBool,
    progress: &impl Fn(Progress),
) -> HashMap<String, Verdict>
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = Verdict> + Send + 'static,
{
    let global = Arc::new(Semaphore::new(concurrency));
    let hosts: Mutex<HashMap<String, Arc<Semaphore>>> = Mutex::default();
    let mut tasks = JoinSet::new();
    for url in urls {
        let host = Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
        let per_host = hosts
            .lock()
            .expect("verrou des hôtes")
            .entry(host)
            .or_insert_with(|| Arc::new(Semaphore::new(PER_HOST)))
            .clone();
        let global = global.clone();
        let url = url.clone();
        let request = check(url.clone());
        tasks.spawn(async move {
            // L'hôte d'abord : une place globale ne reste pas bloquée à attendre un hôte chargé.
            let _host = per_host.acquire_owned().await;
            let _slot = global.acquire_owned().await;
            (url, request.await)
        });
    }
    let mut results = HashMap::new();
    let mut tick = tokio::time::interval(Duration::from_millis(200));
    loop {
        tokio::select! {
            next = tasks.join_next() => match next {
                Some(Ok((url, verdict))) => {
                    results.insert(url.clone(), verdict);
                    progress(Progress { pass: number, done: results.len(), total: urls.len(), url });
                }
                Some(Err(_)) => {}
                None => break,
            },
            // Quitter la boucle abandonne les requêtes restantes.
            _ = tick.tick() => if cancel.load(Ordering::Relaxed) { break },
        }
    }
    results
}

/// Est-ce qu'un des sites témoins répond ?
async fn is_online<F, Fut>(witnesses: &[String], check: &F, cancel: &AtomicBool) -> bool
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = Verdict> + Send + 'static,
{
    pass(witnesses, check, witnesses.len(), 2, cancel, &|_| {}).await.values().any(Verdict::answered)
}

/// Une vérification par adresse exacte, puis un second passage sur les échecs passagers.
///
/// Erreurs : `offline` (aucun site d'Internet n'a répondu) et `connectionLost` (coupure en cours de
/// route). Il n'y a alors aucun résultat : ils seraient faux.
pub async fn scan<F, Fut>(
    urls: Vec<String>,
    check: F,
    retry_delay: Duration,
    cancel: &AtomicBool,
    progress: impl Fn(Progress),
) -> Result<Report, String>
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = Verdict> + Send + 'static,
{
    let mut seen = HashSet::new();
    let urls: Vec<String> = urls.into_iter().filter(|u| seen.insert(u.clone())).collect();
    let mut results = pass(&urls, &check, CONCURRENCY, 1, cancel, &progress).await;

    let again: Vec<String> =
        urls.iter().filter(|u| results.get(*u).is_some_and(Verdict::is_retryable)).cloned().collect();
    if !again.is_empty() && !cancel.load(Ordering::Relaxed) {
        progress(Progress { pass: 2, done: 0, total: again.len(), url: String::new() });
        pause(retry_delay, cancel).await;

        // Témoins : deux sites qui viennent de répondre, puis la référence.
        let mut witnesses: Vec<String> = urls
            .iter()
            .filter(|u| is_public(u) && results.get(*u).is_some_and(Verdict::answered))
            .take(2)
            .cloned()
            .collect();
        let no_connection = if witnesses.is_empty() { "offline" } else { "connectionLost" };
        witnesses.push(REFERENCE.into());
        // Un échec du réseau, pas une réponse du serveur
        let failed = |results: &HashMap<String, Verdict>| {
            again.iter().any(|u| is_public(u) && results.get(u).is_some_and(|v| v.is_retryable() && !v.answered()))
        };
        let stopped = || cancel.load(Ordering::Relaxed);

        if !stopped() && failed(&results) && !is_online(&witnesses, &check, cancel).await && !stopped() {
            return Err(no_connection.into());
        }
        let lost = Arc::new(AtomicBool::new(false));
        let confirm = |url: String| {
            let request = check(url);
            let witnesses: Vec<Fut> = witnesses.iter().map(|w| check(w.clone())).collect();
            let lost = lost.clone();
            async move {
                let verdict = request.await;
                // Vérifié à chaque fois : la connexion peut tomber, puis revenir avant la fin.
                if matches!(verdict, Verdict::Unresolved(_)) {
                    let mut online = false;
                    for witness in witnesses {
                        online = online || witness.await.answered();
                    }
                    if !online {
                        lost.store(true, Ordering::Relaxed);
                    }
                }
                verdict
            }
        };
        results.extend(pass(&again, &confirm, RETRY_CONCURRENCY, 2, cancel, &progress).await);
        let lost = lost.load(Ordering::Relaxed) || failed(&results) && !is_online(&witnesses, &check, cancel).await;
        if lost && !stopped() {
            return Err("connectionLost".into());
        }
    }

    let mut findings: Vec<Finding> = results
        .into_iter()
        .filter_map(|(url, verdict)| {
            let (category, reason) = match verdict {
                Verdict::Alive => return None,
                Verdict::Moved(r) => ("moved", r),
                Verdict::Dead(r) | Verdict::Unresolved(r) => ("dead", r),
                Verdict::Uncertain(r, _) => ("uncertain", r),
            };
            Some(Finding { url, category, reason })
        })
        .collect();
    findings.sort_by_key(|f| f.url.to_lowercase());
    Ok(Report { checked: urls.len(), findings, cancelled: cancel.load(Ordering::Relaxed) })
}

/// Vérifie de vraies adresses.
pub async fn check_all(urls: Vec<String>, cancel: &AtomicBool, progress: impl Fn(Progress)) -> Result<Report, String> {
    let checker = Checker::new()?;
    let check = move |url: String| {
        let checker = checker.clone();
        async move { checker.check(&url).await }
    };
    scan(urls, check, RETRY_DELAY, cancel, progress).await
}
