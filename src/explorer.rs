use serde::Serialize;
use std::{fs, path::PathBuf, time::UNIX_EPOCH};
use tauri::{AppHandle, Manager};

#[derive(Serialize)]
pub struct LocalEntry {
    path: PathBuf,
    directory: bool,
    size: u64,
    modified: Option<u64>,
}

#[derive(Serialize)]
pub struct Folder {
    path: PathBuf,
    parent: Option<PathBuf>,
    items: Vec<LocalEntry>,
    skipped: usize,
}

#[tauri::command]
pub fn places(app: AppHandle) -> Vec<(&'static str, PathBuf)> {
    let p = app.path();
    [
        ("downloads", p.download_dir()),
        ("desktop", p.desktop_dir()),
        ("documents", p.document_dir()),
        ("pictures", p.picture_dir()),
        ("home", p.home_dir()),
    ]
    .into_iter()
    .filter_map(|(key, result)| result.ok().map(|path| (key, path)))
    .collect()
}

fn read_folder(path: PathBuf) -> Result<Folder, String> {
    if !path.is_absolute() {
        return Err("フォルダーを選択してください".into());
    }
    let entries = fs::read_dir(&path).map_err(|e| format!("フォルダーを開けません。{e}"))?;
    let mut items = Vec::new();
    let mut skipped = 0;
    for result in entries {
        let Ok(entry) = result else {
            skipped += 1;
            continue;
        };
        let Ok(meta) = entry.metadata() else {
            skipped += 1;
            continue;
        };
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x6 != 0 {
                continue; // Hidden or system.
            }
        }
        if entry.file_name().to_str().is_none() {
            skipped += 1;
            continue;
        }
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|t| t.as_secs());
        items.push(LocalEntry {
            path: entry.path(),
            directory: meta.is_dir(),
            size: meta.len(),
            modified,
        });
    }
    Ok(Folder {
        parent: path.parent().map(PathBuf::from),
        path,
        items,
        skipped,
    })
}

#[tauri::command]
pub async fn folder(path: PathBuf) -> Result<Folder, String> {
    tauri::async_runtime::spawn_blocking(move || read_folder(path))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_immediate_children_only() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("写真");
        fs::create_dir(&sub).unwrap();
        fs::write(sub.join("a.jpg"), b"inside").unwrap();
        let file = dir.path().join("例.zip");
        fs::write(&file, b"zip").unwrap();
        let info = read_folder(dir.path().into()).unwrap();
        assert_eq!(info.items.len(), 2);
        assert!(info.items.iter().any(|i| i.directory && i.path == sub));
        assert!(info.items.iter().any(|i| !i.directory && i.size == 3));
        assert!(read_folder(file).is_err());
        assert!(read_folder("relative".into()).is_err());
    }
}
