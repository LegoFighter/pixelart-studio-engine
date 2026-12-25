//! The plugin registry's check and its index, for a reviewer or an author (`scripts/check-plugins.sh` runs it):
//!   cargo run -p pxs-export --example registry -- check [<id> …]   reads and tries the plugins (all of them, with
//!                                                                    the registry's own files and its index, when
//!                                                                    none is named)
//!   cargo run -p pxs-export --example registry -- index             writes plugins/index.json from the folders
//! PXS_REGISTRY names another folder than this repository's plugins/. It ends with 1 when anything is found.

use pxs_export::registry;

fn main() {
    let dir = std::env::var_os("PXS_REGISTRY").map(std::path::PathBuf::from).unwrap_or_else(registry::here);
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("index") => match registry::index(&dir) {
            Ok(text) => {
                let path = dir.join("index.json");
                let same = std::fs::read_to_string(&path).is_ok_and(|was| was == text);
                std::fs::write(&path, text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                println!("{}: {}", path.display(), if same { "as it was" } else { "written anew" });
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        },
        Some("check") => {
            let rules = registry::Rules::read(&dir).unwrap_or_else(|e| {
                eprintln!("{e}");
                std::process::exit(1)
            });
            let all = args.len() == 1;
            let ids = if all { registry::plugin_ids(&dir) } else { args[1..].to_vec() };
            let mut found = 0;
            let mut say = |who: &str, lines: Vec<String>| {
                for l in lines {
                    found += 1;
                    println!("{who}: {l}");
                }
            };
            for id in &ids {
                let folder = dir.join(id);
                let mut read = registry::check_folder(&folder, &rules);
                // (with all of them, the registry's own check says it)
                if let (false, Ok((m, _))) = (all, registry::read_folder(&folder)) {
                    read.extend(registry::check_programs(&m.permissions));
                }
                let fine = read.is_empty();
                say(id, read);
                // (a plugin is run only once a read finds nothing wrong with it)
                if fine {
                    match registry::try_out(&folder) {
                        Ok(log) => println!("{id}: fine. Its run against a made-up export:\n{}", log.iter().map(|l| format!("    {l}")).collect::<Vec<_>>().join("\n")),
                        Err(e) => say(id, vec![e]),
                    }
                }
            }
            if all {
                say("plugins/", registry::check_registry(&dir));
                match registry::index(&dir) {
                    Ok(text) if std::fs::read_to_string(dir.join("index.json")).is_ok_and(|was| was == text) => {}
                    Ok(_) => say("plugins/", vec!["index.json is not what the folders make. Run scripts/check-plugins.sh --index and commit the file.".into()]),
                    Err(e) => say("plugins/", vec![e]),
                }
            }
            if found > 0 {
                println!("{found} to fix.");
                std::process::exit(1);
            }
            println!("{} checked: nothing to fix.", if all { format!("{} plugins and the registry", ids.len()) } else { ids.join(", ") });
        }
        _ => {
            eprintln!("registry check [<id> …] | registry index");
            std::process::exit(2);
        }
    }
}
