//! A walk through the plugin catalogue as the editor uses it, against a dev server on this machine:
//!   PXS_SERVER=http://127.0.0.1:8131 PXS_KEY=pxs_… cargo run -p pxs-api --example catalogue
//! It asks what the app asks (the categories, each category page by page, a search, each plugin's entry, its code,
//! the check of what is installed) and holds every answer against what the client expects: no plugin twice, every
//! code with the hash its entry names. It changes nothing, and it talks to this machine only.

use pxs_api::store::newer;
use pxs_api::Client;
use std::collections::BTreeSet;

fn main() {
    let base = std::env::var("PXS_SERVER").expect("PXS_SERVER names the dev server");
    assert!(base.starts_with("http://127.0.0.1:") || base.starts_with("http://localhost:"), "{base} is not on this machine");
    let c = Client::new(&base, std::env::var("PXS_KEY").ok());
    let categories = c.store_categories().expect("categories");
    let mut ids = BTreeSet::new();
    for cat in &categories {
        let (mut page, mut listed) = (1, 0);
        loop {
            let p = c.store_category(&cat.id, page).expect("a category's page");
            assert_eq!((p.page, p.total), (page, cat.count), "{}: page and total", cat.id);
            for s in &p.plugins {
                assert_eq!(s.category, cat.id, "{} is listed in a category that is not its own", s.id);
                assert!(ids.insert(s.id.clone()), "{} is listed twice", s.id);
                listed += 1;
            }
            if page >= p.pages {
                break;
            }
            page += 1;
        }
        assert_eq!(listed, cat.count, "{}: its count and its pages", cat.id);
        println!("{:<24} {:>3} plugins on {page} page(s)", cat.name, cat.count);
    }
    let mut installed = vec![];
    for id in &ids {
        let m = c.store_plugin(id).expect("a plugin's entry");
        assert_eq!(&m.id, id);
        let code = c.store_file(id, &m.entry).expect("a plugin's code");
        m.verify(&code).expect("the code has the hash its entry names");
        let found = c.store_search(&m.name, 1).expect("a search");
        assert!(found.plugins.iter().any(|s| &s.id == id) || found.pages > 1, "a search for “{}” does not find {id}", m.name);
        println!("  {id} {} by {}{}: {} bytes of Lua, may run [{}], is given [{}]", m.version, m.author, if m.ours { " (ours)" } else { "" }, code.len(), m.permissions.exec.join(", "), m.permissions.env.join(", "));
        installed.push((id.clone(), "0.0.1".to_string()));
    }
    installed.push(("nobody-wrote-this".into(), "1.0.0".into()));
    let said = c.store_check(&installed).expect("the check of what is installed");
    assert_eq!(said.len(), installed.len());
    for (l, (id, was)) in said.iter().zip(&installed) {
        assert_eq!(&l.id, id);
        assert!(l.unknown == (id == "nobody-wrote-this") && (l.unknown || newer(&l.version, was)), "{id}: {l:?}");
    }
    println!("{} plugins in {} categories: every answer is what the app expects.", ids.len(), categories.len());
}
