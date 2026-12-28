use serde::Serialize;
use std::{fs, path::PathBuf, time::UNIX_EPOCH};

#[derive(Serialize)]
pub struct LocalEntry {
    pub name: String,
    pub directory: bool,
    pub size: u64,
    pub modified: Option<u64>,
}

#[derive(Serialize)]
pub struct Folder {
    pub path: PathBuf,
    pub parent: Option<PathBuf>,
    pub items: Vec<LocalEntry>,
    pub skipped: usize,
}

pub fn read_folder(path: PathBuf) -> Result<Folder, String> {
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
        let Ok(name) = entry.file_name().into_string() else {
            skipped += 1;
            continue;
        };
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|t| t.as_secs());
        items.push(LocalEntry {
            name,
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
        assert!(info.items.iter().any(|i| i.directory && i.name == "写真"));
        assert!(info.items.iter().any(|i| !i.directory && i.size == 3));
        assert!(read_folder(file).is_err());
        assert!(read_folder("relative".into()).is_err());
    }
}
