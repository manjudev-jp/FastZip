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

const TARGETS: [&str; 2] = ["*", "Directory"];
const ARCHIVES: &str = r#"System.FileName:~>".zip" OR System.FileName:~>".7z" OR System.FileName:~>".tgz" OR System.FileName:~>".tar.gz""#;
const COMMANDS: [(&str, &str); 5] = [
    ("pack", "圧縮設定を開く…"),
    ("zip", "ZIP に圧縮"),
    ("open", "中身を表示"),
    ("extract", "同名フォルダーに展開"),
    ("extract-to", "展開先を指定…"),
];

fn cascade(target: &str) -> String {
    format!(r"{CLASSES}\{target}\shell\FastZip")
}

fn command(exe: &str, action: &str) -> String {
    format!(r#""{exe}" --{action} "%1""#)
}

fn legacy() -> Vec<(String, &'static str)> {
    let mut keys = Vec::new();
    for ext in [".zip", ".7z", ".tgz", ".gz"] {
        for action in ["open", "extract"] {
            keys.push((
                format!(r"{CLASSES}\SystemFileAssociations\{ext}\shell\FastZip.{action}"),
                action,
            ));
        }
    }
    for target in TARGETS {
        keys.push((format!("{}.zip", cascade(target)), "zip"));
    }
    keys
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

fn matches_exe(hive: &RegKey, key: &str, exe: &str, action: &str) -> bool {
    owned(hive, key)
        && hive
            .open_subkey(format!(r"{key}\command"))
            .and_then(|k| k.get_value::<String, _>(""))
            .is_ok_and(|s| s.eq_ignore_ascii_case(&command(exe, action)))
}

fn menu(hive: &RegKey, exe: &str, on: bool) -> io::Result<()> {
    for target in TARGETS {
        let path = cascade(target);
        if !on {
            if owned(hive, &path)
                && hive
                    .open_subkey(&path)?
                    .get_value::<String, _>("FastZipExe")
                    .is_ok_and(|s| s.eq_ignore_ascii_case(exe))
            {
                remove(hive, &path)?;
            }
            continue;
        }
        let key = claim(hive, &path)?;
        key.set_value("FastZipExe", &exe)?;
        key.set_value("MUIVerb", &"FastZip")?;
        key.set_value("Icon", &format!(r#""{exe}",0"#))?;
        key.set_value("MultiSelectModel", &"Single")?;
        key.set_value("SubCommands", &"")?;
        for (idx, (action, label)) in COMMANDS.iter().enumerate() {
            if target == "Directory" && idx >= 2 {
                continue;
            }
            let verb = key.create_subkey(format!(r"shell\{idx}.{action}"))?.0;
            verb.set_value("MUIVerb", label)?;
            verb.set_value("MultiSelectModel", &"Single")?;
            if idx >= 2 {
                verb.set_value("AppliesTo", &ARCHIVES)?;
            }
            verb.create_subkey("command")?
                .0
                .set_value("", &command(exe, action))?;
        }
    }
    for (path, action) in legacy() {
        if matches_exe(hive, &path, exe, action) {
            remove(hive, &path)?;
        }
    }
    Ok(())
}

pub fn migrate_menu() {
    let hive = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(exe) = env::current_exe() else { return };
    let Some(exe) = exe.to_str() else { return };
    if legacy()
        .iter()
        .all(|(key, action)| matches_exe(&hive, key, exe, action))
        && TARGETS
            .iter()
            .all(|t| hive.open_subkey(cascade(t)).is_err())
    {
        let _ = menu(&hive, exe, true);
    }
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
        menu: TARGETS.iter().all(|t| {
            let path = cascade(t);
            owned(&hive, &path)
                && hive
                    .open_subkey(path)
                    .and_then(|k| k.get_value::<String, _>("FastZipExe"))
                    .is_ok_and(|s| s.eq_ignore_ascii_case(exe))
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
        assert_eq!(legacy().len(), 10);
        assert_eq!(cascade("*"), r"Software\Classes\*\shell\FastZip");
        for (action, _) in COMMANDS {
            assert_eq!(
                command(r"C:\My Apps\FastZip.exe", action),
                format!(r#""C:\My Apps\FastZip.exe" --{action} "%1""#)
            );
        }
    }
}
