use serde::Serialize;
use std::{env, io, path::PathBuf};
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, KEY_SET_VALUE},
};

const CLASSES: &str = r"Software\Classes";
const CAPABILITIES: &str = r"Software\FastZip\Capabilities";
const REGISTERED: &str = r"Software\RegisteredApplications";
const PROG_ID: &str = "FastZip.Archive";
const OWNER: &str = "jp.fastzip.desktop";

struct Verb {
    key: String,
    label: &'static str,
    command: String,
    gzip: bool,
}

fn verbs(exe: &str) -> Vec<Verb> {
    let mut verbs = Vec::new();
    for ext in [".zip", ".7z", ".tgz", ".gz"] {
        for (action, label) in [
            ("open", "FastZip で中身を表示"),
            ("extract", "FastZip で同名フォルダーに展開"),
        ] {
            verbs.push(Verb {
                key: format!(r"{CLASSES}\SystemFileAssociations\{ext}\shell\FastZip.{action}"),
                label,
                command: format!(r#""{exe}" --{action} "%1""#),
                gzip: ext == ".gz",
            });
        }
    }
    for ty in ["*", "Directory"] {
        verbs.push(Verb {
            key: format!(r"{CLASSES}\{ty}\shell\FastZip.zip"),
            label: "FastZip で ZIP に圧縮",
            command: format!(r#""{exe}" --zip "%1""#),
            gzip: false,
        });
    }
    verbs
}

fn owned(hive: &RegKey, path: &str) -> bool {
    hive.open_subkey(path)
        .and_then(|k| k.get_value::<String, _>("FastZipOwner"))
        .is_ok_and(|s| s == OWNER)
}
fn claim(hive: &RegKey, path: &str) -> io::Result<RegKey> {
    if hive.open_subkey(path).is_ok() && !owned(hive, path) {
        return Err(io::Error::other("同名の登録が既にあります"));
    }
    let key = hive.create_subkey(path)?.0;
    key.set_value("FastZipOwner", &OWNER)?;
    Ok(key)
}
fn remove(hive: &RegKey, path: &str) -> io::Result<()> {
    if owned(hive, path) {
        hive.delete_subkey_all(path)?;
    }
    Ok(())
}

fn menu(hive: &RegKey, exe: &str, on: bool) -> io::Result<()> {
    for v in verbs(exe) {
        if on {
            let key = claim(hive, &v.key)?;
            key.set_value("", &v.label)?;
            key.set_value("Icon", &format!(r#""{exe}",0"#))?;
            key.set_value("MultiSelectModel", &"Single")?;
            if v.gzip {
                key.set_value("AppliesTo", &r#"System.FileName:~>".tar.gz""#)?;
            }
            key.create_subkey("command")?.0.set_value("", &v.command)?;
        } else {
            remove(hive, &v.key)?;
        }
    }
    Ok(())
}

fn candidate(hive: &RegKey, exe: &str, on: bool) -> io::Result<()> {
    let prog = format!(r"{CLASSES}\{PROG_ID}");
    let registered = hive
        .open_subkey(REGISTERED)
        .and_then(|k| k.get_value::<String, _>("FastZip"));
    if on {
        if registered.is_ok_and(|p| p != CAPABILITIES) {
            return Err(io::Error::other("FastZip は既に別の場所で登録されています"));
        }
        let key = claim(hive, &prog)?;
        key.set_value("", &"FastZip 圧縮ファイル")?;
        key.create_subkey("DefaultIcon")?
            .0
            .set_value("", &format!(r#""{exe}",0"#))?;
        key.create_subkey(r"shell\open\command")?
            .0
            .set_value("", &format!(r#""{exe}" --open "%1""#))?;
        let cap = claim(hive, CAPABILITIES)?;
        cap.set_value("ApplicationName", &"FastZip")?;
        cap.set_value("ApplicationDescription", &"圧縮ファイルの表示・圧縮・展開")?;
        let types = cap.create_subkey("FileAssociations")?.0;
        for ext in [".zip", ".7z", ".tgz"] {
            types.set_value(ext, &PROG_ID)?;
        }
        hive.create_subkey(REGISTERED)?
            .0
            .set_value("FastZip", &CAPABILITIES)?;
    } else {
        if registered.is_ok_and(|p| p == CAPABILITIES) && owned(hive, CAPABILITIES) {
            hive.open_subkey_with_flags(REGISTERED, KEY_SET_VALUE)?
                .delete_value("FastZip")?;
        }
        remove(hive, CAPABILITIES)?;
        remove(hive, &prog)?;
    }
    Ok(())
}

#[derive(Serialize)]
pub struct Settings {
    menu: bool,
    candidate: bool,
}

#[tauri::command]
pub fn integration(option: Option<String>, enabled: Option<bool>) -> Result<Settings, String> {
    let hive = RegKey::predef(HKEY_CURRENT_USER);
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let exe = exe.to_str().ok_or("FastZip の場所を確認できません")?;
    if let (Some(option), Some(enabled)) = (option, enabled) {
        let change = match option.as_str() {
            "menu" => menu,
            "candidate" => candidate,
            _ => return Err("無効な設定です".into()),
        };
        if let Err(e) = change(&hive, exe, enabled) {
            if enabled {
                let _ = change(&hive, exe, false);
            }
            return Err(format!("Windows への登録を変更できませんでした。{e}"));
        }
    }
    Ok(Settings {
        menu: verbs(exe).iter().all(|v| {
            hive.open_subkey(format!(r"{}\command", v.key))
                .and_then(|k| k.get_value::<String, _>(""))
                .is_ok_and(|s| s == v.command)
        }),
        candidate: owned(&hive, CAPABILITIES),
    })
}

#[tauri::command]
pub fn default_apps() -> Result<(), String> {
    let root = env::var_os("SystemRoot").ok_or("Windows が見つかりません")?;
    std::process::Command::new(PathBuf::from(root).join("explorer.exe"))
        .arg("ms-settings:defaultapps?registeredAppUser=FastZip")
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explorer_actions_are_scoped_and_quoted() {
        let list = verbs(r"C:\My Apps\FastZip.exe");
        assert_eq!(list.len(), 10);
        assert!(list.iter().all(|v| v.key.starts_with(CLASSES)
            && v.command.starts_with(r#""C:\My Apps\FastZip.exe" --"#)
            && v.command.ends_with(r#" "%1""#)));
        assert_eq!(list.iter().filter(|v| v.gzip).count(), 2);
    }
}
