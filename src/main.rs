#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod explorer;
mod shell;
use fastzip::{Entry, Job, Outcome};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};
use tauri::{AppHandle, Emitter, Manager, State, Window};

#[derive(Default)]
struct Worker {
    busy: AtomicBool,
    cancel: AtomicBool,
    scan: std::sync::Mutex<Option<std::sync::Arc<AtomicBool>>>,
    preview: std::sync::Mutex<Option<std::sync::Arc<AtomicBool>>>,
}

#[tauri::command]
fn launch() -> (String, Vec<PathBuf>) {
    let mut args = std::env::args_os().skip(1).peekable();
    let action = match args.peek().and_then(|s| s.to_str()) {
        Some("--extract") => "extract",
        Some("--pack") => "pack",
        Some("--extract-to") => "extract-to",
        Some("--zip") => "zip",
        Some("--open") => "open",
        _ => "auto",
    };
    if action != "auto" {
        args.next();
    }
    (action.to_owned(), args.map(PathBuf::from).collect())
}

#[tauri::command]
fn stop_scan(worker: State<Worker>) {
    if let Some(flag) = worker.scan.lock().unwrap().take() {
        flag.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
async fn browse(path: PathBuf, worker: State<'_, Worker>) -> Result<Vec<Entry>, String> {
    let flag = std::sync::Arc::new(AtomicBool::new(false));
    if let Some(old) = worker.scan.lock().unwrap().replace(flag.clone()) {
        old.store(true, Ordering::Relaxed);
    }
    tauri::async_runtime::spawn_blocking(move || {
        fastzip::contents(&path, &flag)
            .map_err(|e| format!("圧縮ファイルを開けませんでした。{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct Item {
    path: PathBuf,
    directory: bool,
    size: u64,
}

#[tauri::command]
fn stop_preview(worker: State<Worker>) {
    if let Some(flag) = worker.preview.lock().unwrap().take() {
        flag.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
async fn preview(
    path: PathBuf,
    member: Option<String>,
    worker: State<'_, Worker>,
) -> Result<tauri::ipc::Response, String> {
    let flag = std::sync::Arc::new(AtomicBool::new(false));
    if let Some(old) = worker.preview.lock().unwrap().replace(flag.clone()) {
        old.store(true, Ordering::Relaxed);
    }
    tauri::async_runtime::spawn_blocking(move || {
        fastzip::preview(&path, member.as_deref(), &flag)
            .map(tauri::ipc::Response::new)
            .map_err(|e| format!("プレビューできません。{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn inspect(paths: Vec<PathBuf>) -> Result<Vec<Item>, String> {
    paths
        .into_iter()
        .map(|path| {
            let meta = path
                .metadata()
                .map_err(|e| format!("{} を開けません。{e}", path.display()))?;
            let path = std::path::absolute(path).map_err(|e| e.to_string())?;
            Ok(Item {
                path,
                directory: meta.is_dir(),
                size: meta.len(),
            })
        })
        .collect()
}

#[tauri::command]
async fn choose(window: Window, kind: String) -> Vec<PathBuf> {
    let dialog = rfd::FileDialog::new().set_parent(&window);
    match kind.as_str() {
        "archive" => dialog
            .set_title("展開する圧縮ファイルを選択")
            .add_filter("圧縮ファイル", &["zip", "7z", "tar.gz", "tgz"])
            .add_filter("すべてのファイル", &["*"])
            .pick_file()
            .into_iter()
            .collect(),
        "file" => dialog
            .set_title("圧縮するファイルを追加")
            .pick_files()
            .unwrap_or_default(),
        "folder" => dialog
            .set_title("圧縮するフォルダーを追加")
            .pick_folders()
            .unwrap_or_default(),
        "location" => dialog
            .set_title("表示するフォルダーを選択")
            .pick_folder()
            .into_iter()
            .collect(),
        "destination" => dialog
            .set_title("保存先を選択")
            .pick_folder()
            .into_iter()
            .collect(),
        _ => Vec::new(),
    }
}

#[tauri::command]
async fn process(
    app: AppHandle,
    job: Job,
    selected: Option<Vec<String>>,
) -> Result<Outcome, String> {
    let worker = app.state::<Worker>();
    if worker.busy.swap(true, Ordering::SeqCst) {
        return Err("すでに処理中です".into());
    }
    worker.cancel.store(false, Ordering::SeqCst);
    let handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let worker = handle.state::<Worker>();
        job.run_selected(
            &worker.cancel,
            |p| {
                let _ = handle.emit("progress", p);
            },
            selected.as_deref(),
        )
        .map_err(|e| {
            if worker.cancel.load(Ordering::SeqCst) {
                "cancelled".into()
            } else {
                format!("{e:#}")
            }
        })
    })
    .await;
    worker.busy.store(false, Ordering::SeqCst);
    result.map_err(|_| "処理を続行できませんでした".to_string())?
}

#[tauri::command]
fn close_after_success(window: Window, worker: State<Worker>) -> Result<(), String> {
    if worker.busy.load(Ordering::SeqCst) {
        return Err("処理中は閉じられません".into());
    }
    window.close().map_err(|e| e.to_string())
}

#[tauri::command]
fn cancel(worker: State<Worker>) {
    worker.cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
fn set_theme(window: Window, mode: &str) -> Result<(), String> {
    let theme = match mode {
        "dark" => Some(tauri::Theme::Dark),
        "light" => Some(tauri::Theme::Light),
        _ => None,
    };
    window.set_theme(theme).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_folder(path: PathBuf) -> Result<(), String> {
    if !path.is_absolute() || !path.is_dir() {
        return Err("フォルダーが見つかりません".into());
    }
    let windows = std::env::var_os("SystemRoot").ok_or("Windows の場所を取得できません")?;
    std::process::Command::new(PathBuf::from(windows).join("explorer.exe"))
        .arg(path)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

// A hint only. Older WebView2 versions can continue with their default policy.
#[tauri::command]
fn background_memory(webview: tauri::Webview, hidden: bool) {
    #[cfg(windows)]
    let _ = webview.with_webview(move |view| {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW as LOW,
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL as NORMAL, ICoreWebView2_19,
        };
        use windows_core::Interface;
        // SAFETY: Tauri delivers the live controller on its owning UI thread.
        // QueryInterface verifies support. No COM objects escape this callback.
        unsafe {
            if let Ok(core) = view.controller().CoreWebView2()
                && let Ok(memory) = core.cast::<ICoreWebView2_19>()
            {
                let _ = memory.SetMemoryUsageTargetLevel(if hidden { LOW } else { NORMAL });
            }
        }
    });
}

fn main() {
    shell::migrate_menu();
    tauri::Builder::default()
        .manage(Worker::default())
        .invoke_handler(tauri::generate_handler![
            launch,
            background_memory,
            explorer::places,
            explorer::folder,
            browse,
            preview,
            stop_preview,
            stop_scan,
            shell::integration,
            shell::default_apps,
            inspect,
            choose,
            process,
            cancel,
            close_after_success,
            set_theme,
            open_folder
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && window.state::<Worker>().busy.load(Ordering::SeqCst)
            {
                api.prevent_close();
                let _ = window.emit("busy-close", ());
            }
        })
        .run(tauri::generate_context!())
        .expect("FastZip を起動できませんでした");
}
