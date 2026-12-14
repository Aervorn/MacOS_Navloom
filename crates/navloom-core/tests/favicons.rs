use navloom_core::favicons::{load_from, site_prefix};
use rusqlite::Connection;

#[test]
fn site_prefixes() {
    assert_eq!(site_prefix("https://github.example/a/b?c=1").as_deref(), Some("https://github.example/"));
    assert_eq!(site_prefix("http://10.0.0.2:3456/x").as_deref(), Some("http://10.0.0.2:3456/"));
    assert_eq!(site_prefix("pas une url"), None);
}

#[test]
fn exact_page_then_same_site() {
    // Un dossier avec un espace et un « # », comme pourrait en avoir un chemin réel.
    let folder = std::env::temp_dir().join(format!("navloom test #{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("Favicons");
    let _ = std::fs::remove_file(&path);
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE icon_mapping (page_url TEXT, icon_id INTEGER);
         CREATE TABLE favicons (id INTEGER PRIMARY KEY, url TEXT, icon_type INTEGER);
         CREATE TABLE favicon_bitmaps (icon_id INTEGER, image_data BLOB, width INTEGER);
         INSERT INTO favicons VALUES (1, 'i', 1);
         INSERT INTO favicon_bitmaps VALUES (1, x'10', 16), (1, x'20', 32), (1, x'80', 128);
         INSERT INTO icon_mapping VALUES ('https://a_b.example/page', 1);",
    )
    .unwrap();
    drop(db);

    let urls: Vec<String> =
        ["https://a_b.example/page", "https://a_b.example/other", "https://axb.example/", "chrome://x"]
            .map(String::from)
            .to_vec();
    let found = load_from(&[path], &urls);
    assert_eq!(found.len(), 2);
    assert_eq!(found[&urls[0]], [0x20]);
    assert_eq!(found[&urls[1]], [0x20]);
    std::fs::remove_dir_all(folder).unwrap();
}
