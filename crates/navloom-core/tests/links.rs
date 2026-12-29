//! Verdicts, moteur avec un faux vérificateur, et le vrai vérificateur face à un serveur local.

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use navloom_core::links::{is_private_host, scan, unresolved, verdict, Checker, Reason, Report, Verdict};
use reqwest::Url;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn judge(status: u16, from: &str, to: &str) -> Verdict {
    verdict(status, &Url::parse(from).unwrap(), &Url::parse(to).unwrap())
}

#[test]
fn verdicts() {
    let page = "https://a.example/page";
    assert_eq!(judge(200, page, page), Verdict::Alive);
    assert!(matches!(judge(404, page, page), Verdict::Dead(_)));
    assert!(matches!(judge(410, page, page), Verdict::Dead(_)));
    for code in [401, 403, 405, 429, 451, 999] {
        assert_eq!(judge(code, page, page), Verdict::Alive);
    }
    assert!(matches!(judge(503, page, page), Verdict::Uncertain(_, true)));
    assert!(matches!(judge(418, page, page), Verdict::Uncertain(_, false)));
    let moved = |to| match judge(200, page, to) {
        Verdict::Moved(Reason { code, .. }) => code,
        other => panic!("{other:?}"),
    };
    assert_eq!(moved("https://b.example/"), "redirectHost");
    assert_eq!(moved("https://a.example/"), "redirectHome");
    assert_eq!(judge(200, page, "https://www.a.example/page"), Verdict::Alive);
    assert_eq!(judge(200, "http://a.example/page", page), Verdict::Alive);
}

#[test]
fn private_hosts() {
    for host in ["localhost", "nas", "nas.local", "nas.internal", "192.168.1.45", "10.0.0.1", "172.20.0.1", "[::1]", "[fd12::1]", "[fe80::1]"] {
        assert!(is_private_host(host), "{host}");
    }
    for host in ["a.example", "172.32.0.1", "8.8.8.8", "[2001:4860:4860::8888]"] {
        assert!(!is_private_host(host), "{host}");
    }
}

#[tokio::test]
async fn second_pass_and_one_check_per_url() {
    let calls: Arc<Mutex<HashMap<String, usize>>> = Arc::default();
    let counter = calls.clone();
    let check = move |url: String| {
        let mut calls = counter.lock().unwrap();
        let count = calls.entry(url.clone()).or_default();
        *count += 1;
        let first = *count == 1;
        let verdict = match url.as_str() {
            "slow" if first => Verdict::Uncertain(Reason { code: "timeout", value: None }, true),
            "nodns" => Verdict::Unresolved(Reason { code: "dns", value: None }),
            _ => Verdict::Alive,
        };
        async move { verdict }
    };
    let urls = ["ok", "slow", "nodns", "ok"].map(String::from).to_vec();
    let report = scan(urls, check, Duration::ZERO, &AtomicBool::new(false), |_| {}).await.unwrap();
    assert_eq!(report.checked, 3);
    assert_eq!(report.findings.len(), 1);
    assert_eq!((report.findings[0].url.as_str(), report.findings[0].category), ("nodns", "dead"));
    assert_eq!(calls.lock().unwrap()["ok"], 1);
    assert_eq!(calls.lock().unwrap()["slow"], 2);
}

#[tokio::test]
async fn cancel_stops_the_scan() {
    let check = |_: String| std::future::pending::<Verdict>();
    let report = scan(vec!["a".into()], check, Duration::ZERO, &AtomicBool::new(true), |_| {}).await.unwrap();
    assert!(report.cancelled && report.findings.is_empty());
}

#[tokio::test]
async fn stop_does_not_wait_for_the_second_pass() {
    let cancel = Arc::new(AtomicBool::new(false));
    let stop = cancel.clone();
    let check = |_: String| async { Verdict::Uncertain(Reason { code: "timeout", value: None }, true) };
    let progress = move |p: navloom_core::links::Progress| {
        if p.pass == 2 {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    };
    let scan = scan(vec!["a".into()], check, Duration::from_secs(60), &cancel, progress);
    let report = tokio::time::timeout(Duration::from_secs(5), scan).await.expect("arrêt trop lent").unwrap();
    assert!(report.cancelled);
}

#[tokio::test]
async fn real_requests_on_a_local_server() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buffer = [0; 2048];
            let read = socket.read(&mut buffer).await.unwrap();
            let request = String::from_utf8_lossy(&buffer[..read]).to_string();
            let status = match request.split(' ').nth(1).unwrap_or("") {
                "/" => "200 OK",
                "/old/page" => "301 Moved\r\nLocation: /",
                _ => "404 Not Found",
            };
            let answer = format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            socket.write_all(answer.as_bytes()).await.unwrap();
        }
    });
    let checker = Checker::new().unwrap();
    assert_eq!(checker.check(&base).await, Verdict::Alive);
    assert!(matches!(checker.check(&format!("{base}/gone")).await, Verdict::Dead(_)));
    assert!(matches!(checker.check(&format!("{base}/old/page")).await, Verdict::Moved(_)));
    // Personne n'écoute sur ce port.
    assert!(matches!(checker.check("http://127.0.0.1:1/").await, Verdict::Uncertain(_, true)));
}

const GITHUB: &str = "https://github.com/";

/// Vérifie `urls` ; `answer` reçoit l'adresse et le numéro de l'essai (toutes adresses confondues, à partir de 1).
async fn scan_with(urls: &[&str], answer: impl Fn(&str, usize) -> Verdict) -> Result<Report, String> {
    let calls = Mutex::new(0);
    let check = move |url: String| {
        let mut calls = calls.lock().unwrap();
        *calls += 1;
        let verdict = answer(&url, *calls);
        async move { verdict }
    };
    let urls = urls.iter().map(|u| u.to_string()).collect();
    scan(urls, check, Duration::ZERO, &AtomicBool::new(false), |_| {}).await
}

fn no_dns() -> Verdict {
    Verdict::Unresolved(Reason { code: "dns", value: None })
}

fn timeout() -> Verdict {
    Verdict::Uncertain(Reason { code: "timeout", value: None }, true)
}

const SITES: [&str; 3] = ["https://a.example/", "https://b.example/", "https://c.example/"];

#[tokio::test]
async fn offline_gives_no_results() {
    assert_eq!(scan_with(&SITES, |_, _| no_dns()).await.unwrap_err(), "offline");
    // Wi-Fi connecté mais sans Internet : les demandes expirent.
    assert_eq!(scan_with(&SITES, |_, _| timeout()).await.unwrap_err(), "offline");
    // Une adresse invalide ou un NAS qui répond ne prouve pas que la connexion marche.
    let mixed = |url: &str, _| match url {
        "http://nas:5000/" => Verdict::Alive,
        "https://bad/" => Verdict::Dead(Reason { code: "invalid", value: None }),
        _ => no_dns(),
    };
    assert_eq!(scan_with(&["https://a.example/", "http://nas:5000/", "https://bad/"], mixed).await.unwrap_err(), "offline");
}

#[tokio::test]
async fn connection_lost_during_the_first_pass() {
    // Le premier site répond, puis plus rien.
    let report = scan_with(&SITES, |_, call| if call == 1 { Verdict::Alive } else { no_dns() }).await;
    assert_eq!(report.unwrap_err(), "connectionLost");
}

#[tokio::test]
async fn connection_lost_only_while_confirming() {
    // Coupure pendant le second passage seulement : la connexion marche avant et après.
    // Essais 1 à 3 : premier passage ; 4 et 5 : témoins ; 6 à 8 : « b » et ses témoins ; ensuite « c ».
    let answer = |url: &str, call: usize| match (url, call) {
        ("https://a.example/", 1) => Verdict::Alive,
        (_, 1..=3 | 6..=8) => no_dns(),
        _ => Verdict::Alive,
    };
    assert_eq!(scan_with(&SITES, answer).await.unwrap_err(), "connectionLost");
}

#[tokio::test]
async fn connection_back_before_the_second_pass() {
    let report = scan_with(&SITES, |_, call| if call <= 3 { no_dns() } else { Verdict::Alive }).await.unwrap();
    assert_eq!((report.checked, report.findings.len()), (3, 0));
}

#[tokio::test]
async fn a_missing_domain_is_dead_when_the_connection_works() {
    // Un seul favori, mort : la référence prouve que la connexion marche.
    let report = scan_with(&SITES[..1], |url, _| if url == GITHUB { Verdict::Alive } else { no_dns() }).await.unwrap();
    assert_eq!((report.findings.len(), report.findings[0].category), (1, "dead"));
    // GitHub bloqué, mais un autre favori répond.
    let report = scan_with(&SITES, |url, _| if url == SITES[1] { Verdict::Alive } else { no_dns() }).await.unwrap();
    assert_eq!(report.findings.iter().map(|f| f.category).collect::<Vec<_>>(), ["dead", "dead"]);
}

#[tokio::test]
async fn local_devices_do_not_need_internet() {
    let report = scan_with(&["http://nas.local/"], |_, _| unresolved("nas.local")).await.unwrap();
    assert_eq!((report.findings.len(), report.findings[0].category), (1, "uncertain"));
    assert!(matches!(unresolved("a.example"), Verdict::Unresolved(_)));
}
