//! FaviconSync : trouver les icônes manquantes sur les sites. Aucune écriture ici.
//!
//! Une recherche par origine, partagée par tous ses favoris : `/favicon.ico`, puis les balises
//! `<link rel="icon">` de l'accueil, puis en dernier recours la page du favori.

use std::collections::HashMap;
use std::future::Future;
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use base64::Engine;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, RgbaImage};
use regex::Regex;
use reqwest::{header, redirect, Client, Url};
use resvg::{tiny_skia, usvg};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::links::{classify, is_private_host, pause, Progress, Reason, Verdict};

const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 \
    (KHTML, like Gecko) Version/17.0 Safari/605.1.15";
const CONCURRENCY: usize = 16;
const RETRY_CONCURRENCY: usize = 6;
const RETRY_DELAY: Duration = Duration::from_secs(5);
/// Un site très lent ne doit pas monopoliser une place.
const DEADLINE: Duration = Duration::from_secs(20);
const MAX_BODY: usize = 4 * 1024 * 1024;

/// Les deux tailles que les navigateurs écrivent eux-mêmes.
#[derive(Debug, Clone, PartialEq)]
pub struct Icon {
    pub png16: Vec<u8>,
    pub png32: Vec<u8>,
}

/// Ce qu'on interroge : en https par hôte sur Internet ; schéma et port gardés en local, pour que
/// deux services d'une même machine ne partagent jamais leur icône.
#[derive(Debug, Clone, PartialEq)]
pub struct Origin {
    pub base: Url,
    pub private: bool,
}

impl Origin {
    pub fn from(address: &str) -> Option<Origin> {
        let url = Url::parse(address).ok().filter(|u| matches!(u.scheme(), "http" | "https"))?;
        let host = url.host_str()?.to_ascii_lowercase();
        let private = is_private_host(&host);
        let mut base = url.clone();
        base.set_path("/");
        base.set_query(None);
        base.set_fragment(None);
        let _ = base.set_username("");
        let _ = base.set_password(None);
        if !private {
            base.set_scheme("https").ok()?;
            base.set_port(None).ok()?;
        }
        Some(Origin { base, private })
    }

    pub fn key(&self) -> String {
        self.base.to_string()
    }

    /// L'adresse notée dans la base : `www.x.fr` et `x.fr` la partagent.
    pub fn icon_source(&self) -> String {
        let mut url = self.base.clone();
        if !self.private {
            if let Some(bare) = url.host_str().and_then(|h| h.strip_prefix("www.")).map(str::to_string) {
                let _ = url.set_host(Some(&bare));
            }
        }
        format!("{url}favicon.ico")
    }

    /// La page d'un favori telle qu'on va la lire.
    fn page(&self, address: &str) -> Option<Url> {
        let mut url = Url::parse(address).ok()?;
        url.set_fragment(None);
        if !self.private {
            url.set_scheme("https").ok()?;
        }
        Some(url)
    }
}

fn render_svg(data: &[u8], size: u32) -> Option<RgbaImage> {
    let tree = usvg::Tree::from_data(data, &usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(size, size)?;
    let transform = tiny_skia::Transform::from_scale(size as f32 / tree.size().width(), size as f32 / tree.size().height());
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    // tiny-skia travaille en alpha prémultiplié, PNG en alpha droit.
    let pixels = pixmap.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    RgbaImage::from_raw(size, size, pixels.collect())
}

fn png(image: RgbaImage) -> Option<Vec<u8>> {
    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image).write_to(&mut out, ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// Les deux PNG carrés, ou `None` si ce n'est pas une image (page d'erreur HTML, etc.).
pub fn convert(data: &[u8]) -> Option<Icon> {
    if let Ok(image) = image::load_from_memory(data) {
        let at = |size| png(image.resize_exact(size, size, FilterType::Lanczos3).to_rgba8());
        return Some(Icon { png16: at(16)?, png32: at(32)? });
    }
    Some(Icon { png16: png(render_svg(data, 16)?)?, png32: png(render_svg(data, 32)?)? })
}

/// Les `href` des icônes déclarées, `rel="icon"` avant `apple-touch-icon`.
pub fn icon_links(html: &str) -> Vec<String> {
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<link\b[^>]*>").expect("regex"));
    static ATTRIBUTE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"([a-zA-Z][a-zA-Z0-9_-]*)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))"#).expect("regex")
    });
    let mut found: Vec<(u8, String)> = TAG
        .find_iter(html)
        .filter_map(|tag| {
            let attributes: HashMap<String, &str> = ATTRIBUTE
                .captures_iter(tag.as_str())
                .filter_map(|c| {
                    let value = c.get(2).or_else(|| c.get(3)).or_else(|| c.get(4))?;
                    Some((c[1].to_ascii_lowercase(), value.as_str()))
                })
                .collect();
            let rel = attributes.get("rel")?.to_ascii_lowercase();
            let href = attributes.get("href").filter(|h| !h.is_empty())?;
            let priority = if rel.split_whitespace().any(|t| t == "icon") {
                0
            } else if rel.split_whitespace().any(|t| t.starts_with("apple-touch-icon")) {
                1
            } else {
                return None;
            };
            Some((priority, href.replace("&amp;", "&")))
        })
        .collect();
    found.sort_by_key(|f| f.0);
    found.into_iter().map(|f| f.1).collect()
}

fn percent_decode(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| bytes.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(bytes[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    out
}

/// `data:image/png;base64,…` ou `data:image/svg+xml,%3Csvg…`.
pub fn decode_data_uri(uri: &str) -> Option<Vec<u8>> {
    let (meta, payload) = uri.get(..5).filter(|p| p.eq_ignore_ascii_case("data:")).and_then(|_| uri[5..].split_once(','))?;
    let decoded = percent_decode(payload);
    if !meta.to_ascii_lowercase().contains(";base64") {
        return Some(decoded);
    }
    let clean: Vec<u8> = decoded.into_iter().filter(|b| !b.is_ascii_whitespace()).collect();
    base64::engine::general_purpose::STANDARD.decode(clean).ok()
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Found(Icon),
    /// Le site n'a vraiment pas d'icône.
    None(Reason),
    /// On ne sait pas ; `true` : ça vaut la peine de réessayer.
    Failed(Reason, bool),
}

fn reason(code: &'static str) -> Reason {
    Reason { code, value: Option::None }
}

fn http(status: u16) -> Reason {
    Reason { code: "http", value: Some(status.to_string()) }
}

fn retryable_status(status: u16) -> bool {
    matches!(status, 408 | 429 | 500..=599)
}

struct Answer {
    status: u16,
    url: Url,
    body: Vec<u8>,
}

#[derive(Clone)]
pub struct Fetcher {
    strict: Client,
    /// Accepte les certificats invalides : réseau local seulement.
    lenient: Client,
}

impl Fetcher {
    pub fn new() -> Result<Self, String> {
        let builder = || {
            Client::builder().user_agent(USER_AGENT).timeout(Duration::from_secs(8)).redirect(redirect::Policy::none())
        };
        Ok(Fetcher {
            strict: builder().build().map_err(|e| e.to_string())?,
            lenient: builder().danger_accept_invalid_certs(true).build().map_err(|e| e.to_string())?,
        })
    }

    /// GET en suivant les redirections à la main, pour choisir à chaque saut le bon client.
    async fn get(&self, start: Url) -> Result<Answer, (Reason, bool)> {
        let mut url = start;
        let failed = |e: &reqwest::Error, url: &Url| match classify(e, url) {
            Verdict::Unresolved(r) => (r, true),
            Verdict::Uncertain(r, retry) => (r, retry),
            _ => (reason("connectionLost"), true),
        };
        for _ in 0..10 {
            let client = if url.host_str().is_some_and(is_private_host) { &self.lenient } else { &self.strict };
            let mut response = client
                .get(url.clone())
                .header(header::ACCEPT, "*/*")
                .send()
                .await
                .map_err(|e| failed(&e, &url))?;
            let status = response.status().as_u16();
            let next = response
                .headers()
                .get(header::LOCATION)
                .and_then(|v| std::str::from_utf8(v.as_bytes()).ok())
                .and_then(|location| url.join(location).ok());
            if let Some(next) = next.filter(|n| (300..400).contains(&status) && matches!(n.scheme(), "http" | "https")) {
                url = next;
                continue;
            }
            let mut body = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(|e| failed(&e, &url))? {
                body.extend_from_slice(&chunk);
                if body.len() > MAX_BODY {
                    break;
                }
            }
            return Ok(Answer { status, url, body });
        }
        Err((reason("redirectLoop"), false))
    }

    /// L'icône déclarée par une page HTML.
    async fn from_page(&self, page: Url) -> Outcome {
        let answer = match self.get(page.clone()).await {
            Ok(answer) => answer,
            Err((r, retry)) => return Outcome::Failed(r, retry),
        };
        if !(200..300).contains(&answer.status) {
            return Outcome::Failed(http(answer.status), retryable_status(answer.status));
        }
        let mut links = icon_links(&String::from_utf8_lossy(&answer.body));
        let declared = !links.is_empty();
        // Rien de déclaré mais redirigé ailleurs : le navigateur essaierait là-bas.
        if !declared && answer.url.host_str() != page.host_str() {
            links.push("/favicon.ico".into());
        }
        for href in links.iter().take(4) {
            if let Some(data) = decode_data_uri(href) {
                if let Some(icon) = convert(&data) {
                    return Outcome::Found(icon);
                }
                continue;
            }
            let Ok(url) = answer.url.join(href) else { continue };
            if let Ok(found) = self.get(url).await {
                if let Some(icon) = convert(&found.body).filter(|_| found.status == 200) {
                    return Outcome::Found(icon);
                }
            }
        }
        if declared {
            Outcome::Failed(reason("unreadableIcon"), false)
        } else {
            Outcome::None(reason("noIcon"))
        }
    }

    /// `/favicon.ico` puis l'accueil, pour un hôte.
    async fn host(&self, base: &Url) -> Outcome {
        let mut retry_root = false;
        if let Ok(ico) = base.join("favicon.ico") {
            match self.get(ico).await {
                Ok(answer) => {
                    if let Some(icon) = convert(&answer.body).filter(|_| answer.status == 200) {
                        return Outcome::Found(icon);
                    }
                    retry_root = retryable_status(answer.status);
                }
                // Domaine introuvable : inutile d'aller plus loin.
                Err((r, _)) if r.code == "dns" => return Outcome::Failed(r, true),
                Err((_, retry)) => retry_root = retry,
            }
        }
        match self.from_page(base.clone()).await {
            Outcome::Failed(r, retry) => Outcome::Failed(r, retry || retry_root),
            other => other,
        }
    }

    /// La racine (avec, sur Internet, la version sans « www. »), puis les pages des favoris.
    pub async fn resolve(&self, origin: &Origin, pages: &[String]) -> Outcome {
        let mut bases = vec![origin.base.clone()];
        if let Some(bare) = origin.base.host_str().and_then(|h| h.strip_prefix("www.")).filter(|_| !origin.private) {
            let mut url = origin.base.clone();
            if url.set_host(Some(bare)).is_ok() {
                bases.push(url);
            }
        }
        let mut result: Option<Outcome> = Option::None;
        for base in bases {
            match self.host(&base).await {
                Outcome::Found(icon) => return Outcome::Found(icon),
                // Une vraie erreur (à réessayer) prime sur une absence confirmée.
                other => {
                    if result.is_none() || matches!(other, Outcome::Failed(..)) && matches!(result, Some(Outcome::None(_))) {
                        result = Some(other);
                    }
                }
            }
        }
        let mut result = result.unwrap_or(Outcome::None(reason("noIcon")));
        // Indispensable pour les sites de projet dont la racine n'a pas d'icône.
        for page in pages.iter().filter_map(|p| origin.page(p)).filter(|u| u.path() != "/").take(3) {
            match self.from_page(page).await {
                Outcome::Found(icon) => return Outcome::Found(icon),
                Outcome::None(r) if matches!(result, Outcome::Failed(..)) => result = Outcome::None(r),
                _ => {}
            }
        }
        result
    }

    async fn resolve_in_time(&self, origin: &Origin, pages: &[String]) -> Outcome {
        tokio::time::timeout(DEADLINE, self.resolve(origin, pages))
            .await
            .unwrap_or(Outcome::Failed(reason("timeout"), true))
    }
}

async fn pass<F, Fut>(
    jobs: &[(Origin, Vec<String>)],
    resolve: &F,
    concurrency: usize,
    number: u8,
    cancel: &AtomicBool,
    progress: &impl Fn(Progress),
) -> HashMap<String, Outcome>
where
    F: Fn(Origin, Vec<String>) -> Fut,
    Fut: Future<Output = Outcome> + Send + 'static,
{
    let slots = Arc::new(Semaphore::new(concurrency));
    let mut tasks = JoinSet::new();
    for (origin, pages) in jobs {
        let key = origin.key();
        let request = resolve(origin.clone(), pages.clone());
        let slots = slots.clone();
        tasks.spawn(async move {
            let _slot = slots.acquire_owned().await;
            (key, request.await)
        });
    }
    let mut results = HashMap::new();
    let mut tick = tokio::time::interval(Duration::from_millis(200));
    loop {
        tokio::select! {
            next = tasks.join_next() => match next {
                Some(Ok((key, outcome))) => {
                    results.insert(key.clone(), outcome);
                    progress(Progress { pass: number, done: results.len(), total: jobs.len(), url: key });
                }
                Some(Err(_)) => {}
                None => break,
            },
            _ = tick.tick() => if cancel.load(Ordering::Relaxed) { break },
        }
    }
    results
}

/// Le résultat de chaque adresse de page demandée.
pub async fn search<F, Fut>(
    urls: Vec<String>,
    resolve: F,
    retry_delay: Duration,
    cancel: &AtomicBool,
    progress: impl Fn(Progress),
) -> Vec<(String, Outcome)>
where
    F: Fn(Origin, Vec<String>) -> Fut,
    Fut: Future<Output = Outcome> + Send + 'static,
{
    let mut jobs: Vec<(Origin, Vec<String>)> = Vec::new();
    let mut pages: Vec<(String, Option<String>)> = Vec::new();
    for url in urls {
        if pages.iter().any(|(seen, _)| *seen == url) {
            continue;
        }
        let origin = Origin::from(&url);
        pages.push((url.clone(), origin.as_ref().map(Origin::key)));
        let Some(origin) = origin else { continue };
        match jobs.iter_mut().find(|(known, _)| known.base == origin.base) {
            Some((_, list)) => list.push(url),
            Option::None => jobs.push((origin, vec![url])),
        }
    }
    let mut results = pass(&jobs, &resolve, CONCURRENCY, 1, cancel, &progress).await;
    let again: Vec<_> = jobs
        .iter()
        .filter(|(o, _)| matches!(results.get(&o.key()), Some(Outcome::Failed(_, true))))
        .cloned()
        .collect();
    if !again.is_empty() && !cancel.load(Ordering::Relaxed) {
        progress(Progress { pass: 2, done: 0, total: again.len(), url: String::new() });
        pause(retry_delay, cancel).await;
        results.extend(pass(&again, &resolve, RETRY_CONCURRENCY, 2, cancel, &progress).await);
    }
    pages
        .into_iter()
        .filter_map(|(url, key)| match key {
            Some(key) => results.get(&key).map(|o| (url, o.clone())),
            Option::None => Some((url, Outcome::Failed(reason("invalid"), false))),
        })
        .collect()
}

/// Cherche sur les vrais sites.
pub async fn search_all(urls: Vec<String>, cancel: &AtomicBool, progress: impl Fn(Progress)) -> Result<Vec<(String, Outcome)>, String> {
    let fetcher = Fetcher::new()?;
    let resolve = move |origin: Origin, pages: Vec<String>| {
        let fetcher = fetcher.clone();
        async move { fetcher.resolve_in_time(&origin, &pages).await }
    };
    Ok(search(urls, resolve, RETRY_DELAY, cancel, progress).await)
}
