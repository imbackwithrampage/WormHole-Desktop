//! Settings backup: one JSON file with the app's settings and add-ons, to keep or to move
//! to another PC. Sign-ins aren't in it (they're in the system's credential store), and
//! neither are the proxy setting (it can hold a password), downloads or caches.
//!
//! Restoring writes `<name>.restore` beside each file, and the next start moves them into
//! place before anything reads them (the running app would overwrite them on exit).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const VERSION: u32 = 1;
/// The files in the data dir a backup holds, besides `addons/*.json`.
const FILES: [&str; 5] = ["app.ron", "addons.json", "app_icon", "renderer", "sources.json"];

#[derive(Serialize, Deserialize)]
struct Backup {
    wormhole_backup: u32,
    files: BTreeMap<String, String>,
}

/// Whether `name` is a file a backup may hold: nothing else is ever written by a restore.
fn allowed(name: &str) -> bool {
    FILES.contains(&name)
        || name.strip_prefix("addons/").is_some_and(|f| f.ends_with(".json") && !f.contains(['/', '\\', ':']) && f.len() > ".json".len())
}

pub fn save(data_dir: &Path, to: &Path) -> anyhow::Result<()> {
    let mut files = BTreeMap::new();
    let mut names: Vec<String> = FILES.iter().map(|f| (*f).to_owned()).collect();
    if let Ok(rd) = std::fs::read_dir(data_dir.join("addons")) {
        names.extend(rd.filter_map(|e| e.ok()).map(|e| format!("addons/{}", e.file_name().to_string_lossy())));
    }
    for name in names.into_iter().filter(|n| allowed(n)) {
        if let Ok(text) = std::fs::read_to_string(data_dir.join(&name)) {
            files.insert(name, text);
        }
    }
    anyhow::ensure!(files.contains_key("app.ron"), "there are no saved settings yet");
    std::fs::write(to, serde_json::to_vec_pretty(&Backup { wormhole_backup: VERSION, files })?)?;
    Ok(())
}

fn staged(data_dir: &Path, name: &str) -> PathBuf {
    data_dir.join(format!("{name}.restore"))
}

/// Check the file and lay its contents beside the real ones, for the next start.
pub fn stage(from: &Path, data_dir: &Path) -> anyhow::Result<()> {
    anyhow::ensure!(std::fs::metadata(from)?.len() < 16 << 20, "the file is too large to be a settings backup");
    let backup: Backup = serde_json::from_slice(&std::fs::read(from)?).map_err(|_| anyhow::anyhow!("this isn't a WormHole settings backup"))?;
    anyhow::ensure!(backup.wormhole_backup == VERSION && backup.files.contains_key("app.ron"), "this isn't a WormHole settings backup");
    for (name, text) in backup.files.iter().filter(|(n, _)| allowed(n)) {
        let path = staged(data_dir, name);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, text)?;
    }
    Ok(())
}

/// At start, before settings are read: move what a restore staged into place.
pub fn apply_staged(data_dir: &Path) {
    let mut names: Vec<String> = FILES.iter().map(|f| (*f).to_owned()).collect();
    if let Ok(rd) = std::fs::read_dir(data_dir.join("addons")) {
        names.extend(rd.filter_map(|e| e.ok()).filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".restore").map(|n| format!("addons/{n}"))));
    }
    for name in names.into_iter().filter(|n| allowed(n)) {
        let from = staged(data_dir, &name);
        if from.is_file()
            && let Err(e) = std::fs::rename(&from, data_dir.join(&name))
        {
            log::warn!("restore: couldn't put {name} in place: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backup_restores_what_it_held_and_nothing_else() {
        let root = std::env::temp_dir().join(format!("wormhole-backup-{}", std::process::id()));
        let (a, b) = (root.join("a"), root.join("b"));
        std::fs::create_dir_all(a.join("addons")).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(a.join("app.ron"), "settings").unwrap();
        std::fs::write(a.join("proxy"), "http://user:pass@host").unwrap();
        std::fs::write(a.join("addons/mine.json"), "{}").unwrap();
        let file = root.join("backup.json");
        save(&a, &file).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(!text.contains("user:pass"));
        stage(&file, &b).unwrap();
        assert!(!b.join("app.ron").exists());
        apply_staged(&b);
        assert_eq!(std::fs::read_to_string(b.join("app.ron")).unwrap(), "settings");
        assert!(b.join("addons/mine.json").is_file() && !b.join("proxy").exists());
        assert!(!allowed("addons/../x.json") && !allowed("proxy") && !allowed("addons/x.exe"));
        std::fs::write(&file, "{\"wormhole_backup\":9,\"files\":{}}").unwrap();
        assert!(stage(&file, &b).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
