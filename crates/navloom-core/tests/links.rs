//! Verdicts, moteur avec un faux vérificateur, et le vrai vérificateur face à un serveur local.

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use navloom_core::links::{is_private_host, scan, verdict, Checker, Reason, Verdict};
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
    let report = scan(urls, check, Duration::ZERO, &AtomicBool::new(false), |_| {}).await;
    assert_eq!(report.checked, 3);
    assert_eq!(report.findings.len(), 1);
    assert_eq!((report.findings[0].url.as_str(), report.findings[0].category), ("nodns", "dead"));
    assert_eq!(calls.lock().unwrap()["ok"], 1);
    assert_eq!(calls.lock().unwrap()["slow"], 2);
}

#[tokio::test]
async fn cancel_stops_the_scan() {
    let check = |_: String| std::future::pending::<Verdict>();
    let report = scan(vec!["a".into()], check, Duration::ZERO, &AtomicBool::new(true), |_| {}).await;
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
    let report = tokio::time::timeout(Duration::from_secs(5), scan).await.expect("arrêt trop lent");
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
