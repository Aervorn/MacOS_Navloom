//! Lecture des pages, conversion des images, regroupement et écriture dans une fausse base.

use std::fs;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use navloom_core::icons::{convert, decode_data_uri, icon_links, search, Fetcher, Origin, Outcome};
use navloom_core::{backups, favicons, write};
use rusqlite::Connection;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><rect width="8" height="8" fill="#f00"/></svg>"##;

#[test]
fn finds_declared_icons() {
    let html = r#"<LINK rel='apple-touch-icon' href=/a.png><link href="/i.png?a=1&amp;b=2" rel="shortcut icon"><link rel="stylesheet" href="x.css">"#;
    assert_eq!(icon_links(html), ["/i.png?a=1&b=2", "/a.png"]);
}

#[test]
fn converts_images_and_rejects_the_rest() {
    let icon = convert(SVG.as_bytes()).unwrap();
    assert!(icon.png32.starts_with(b"\x89PNG"));
    assert_eq!(convert(&icon.png32).unwrap().png16.len(), icon.png16.len());
    assert!(convert(b"<!doctype html><p>404</p>").is_none());
    assert_eq!(decode_data_uri("data:image/svg+xml,%3Csvg%3E").unwrap(), b"<svg>");
    assert_eq!(decode_data_uri("data:image/png;base64,aGk=").unwrap(), b"hi");
}

#[test]
fn origins() {
    let origin = |u| Origin::from(u).unwrap();
    assert_eq!(origin("http://www.a.example:8080/p?q#f").key(), "https://www.a.example/");
    assert_eq!(origin("https://www.a.example/").icon_source(), "https://a.example/favicon.ico");
    assert_eq!(origin("http://192.168.1.45:3067/x").key(), "http://192.168.1.45:3067/");
    assert!(Origin::from("vivaldi://settings").is_none());
}

#[tokio::test]
async fn one_search_per_site_and_a_second_try() {
    use std::sync::{Arc, Mutex};
    let calls: Arc<Mutex<Vec<usize>>> = Arc::default();
    let counter = calls.clone();
    let resolve = move |_: Origin, pages: Vec<String>| {
        let mut calls = counter.lock().unwrap();
        calls.push(pages.len());
        let first = calls.len() == 1;
        let outcome = if first {
            Outcome::Failed(navloom_core::links::Reason { code: "timeout", value: None }, true)
        } else {
            Outcome::Found(convert(SVG.as_bytes()).unwrap())
        };
        async move { outcome }
    };
    let urls = ["https://a.example/1", "https://a.example/2", "https://a.example/1"].map(String::from).to_vec();
    let results = search(urls, resolve, Duration::ZERO, &AtomicBool::new(false), |_| {}).await;
    assert_eq!(*calls.lock().unwrap(), [2, 2]);
    assert_eq!(results.len(), 2);
    assert!(results.iter().all(|(_, o)| matches!(o, Outcome::Found(_))));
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
            let (status, body) = match request.split(' ').nth(1).unwrap_or("") {
                "/" => ("200 OK", r#"<link rel="icon" href="logo.svg">"#),
                "/logo.svg" => ("200 OK", SVG),
                _ => ("404 Not Found", ""),
            };
            let answer = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            socket.write_all(answer.as_bytes()).await.unwrap();
        }
    });
    let origin = Origin::from(&base).unwrap();
    assert!(matches!(Fetcher::new().unwrap().resolve(&origin, &[]).await, Outcome::Found(_)));
}

#[test]
fn writes_after_a_backup_and_only_missing_pages() {
    let root = std::env::temp_dir().join(format!("navloom-icons-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let database = Connection::open(root.join("Favicons")).unwrap();
    database
        .execute_batch(
            "CREATE TABLE favicons(id INTEGER PRIMARY KEY, url LONGVARCHAR NOT NULL, icon_type INTEGER DEFAULT 1);
             CREATE TABLE favicon_bitmaps(id INTEGER PRIMARY KEY, icon_id INTEGER NOT NULL, last_updated INTEGER DEFAULT 0,
                 image_data BLOB, width INTEGER DEFAULT 0, height INTEGER DEFAULT 0, last_requested INTEGER DEFAULT 0);
             CREATE TABLE icon_mapping(id INTEGER PRIMARY KEY, page_url LONGVARCHAR NOT NULL, icon_id INTEGER, page_url_type INTEGER DEFAULT 0);
             INSERT INTO icon_mapping(page_url, icon_id) VALUES ('https://known.example/', 9);",
        )
        .unwrap();
    drop(database);
    let icon = convert(SVG.as_bytes()).unwrap();
    let list: Vec<_> = ["https://www.a.example/x", "https://a.example/y", "https://known.example/"]
        .map(|u| (u.to_string(), icon.clone()))
        .to_vec();
    let saved = root.join("Backups");
    assert_eq!(write::add_icons(&root, "vivaldi/Default", &list, &saved).unwrap(), 2);
    assert_eq!(favicons::count(&root.join("Favicons")), Some(3));
    let database = Connection::open(root.join("Favicons")).unwrap();
    let count = |sql: &str| database.query_row::<i64, _, _>(sql, [], |r| r.get(0)).unwrap();
    assert_eq!(count("SELECT COUNT(*) FROM favicons"), 1);
    assert_eq!(count("SELECT COUNT(*) FROM favicon_bitmaps"), 2);
    let list = backups::list(&saved, "vivaldi/Default");
    assert_eq!((list.len(), list[0].tool), (1, Some("faviconsync")));
    assert_eq!(favicons::count(&saved.join(&list[0].id)), Some(1));
    drop(database);
    fs::remove_dir_all(root).unwrap();
}
