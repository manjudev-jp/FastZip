#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod explorer;
mod shell;

use fastzip::{Format, Job};
use std::{
    ffi::{OsString, c_void},
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

type Wide = *const u16;
type Context = *mut c_void;
#[repr(C)]
struct Request {
    inputs: *const Wide,
    count: usize,
    selected: *const Wide,
    selections: usize,
    directory: Wide,
    name: Wide,
    format: u32,
    level: u32,
}

// native/bridge.h. Arguments live for one synchronous call on the worker thread.
// Callbacks copy borrowed data immediately. Neither side releases the other's buffers.
unsafe extern "C" {
    fn desktop();
    fn item(ctx: Context, name: Wide, dir: bool, size: u64, modified: u64);
    fn data(ctx: Context, buf: *const u8, len: usize);
    fn message(ctx: Context, s: Wide, error: bool);
    fn progress(ctx: Context, s: Wide, bytes: u64, total: u64, items: usize);
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe fn read(ptr: Wide) -> OsString {
    let mut n = 0;
    unsafe {
        while *ptr.add(n) != 0 {
            n += 1;
        }
        OsString::from_wide(std::slice::from_raw_parts(ptr, n))
    }
}
fn report(ctx: Context, result: Result<(), String>) {
    if let Err(e) = result {
        unsafe { message(ctx, wide(&e).as_ptr(), true) }
    }
}

// A single worker per lane. A cancelled request drains before the next starts.
static FLAGS: [AtomicBool; 3] = [const { AtomicBool::new(false) }; 3];
#[unsafe(no_mangle)]
extern "C" fn interrupt(lane: usize, stop: bool) {
    FLAGS[lane].store(stop, Ordering::Relaxed);
}
#[unsafe(no_mangle)]
unsafe extern "C" fn scan(ctx: Context, path: Wide, archive: bool) {
    let path = PathBuf::from(unsafe { read(path) });
    let cancel = &FLAGS[0];
    if archive {
        report(
            ctx,
            fastzip::contents(&path, cancel)
                .map(|entries| {
                    for entry in entries {
                        if cancel.load(Ordering::Relaxed) {
                            break;
                        }
                        unsafe {
                            item(
                                ctx,
                                wide(&entry.path).as_ptr(),
                                entry.directory,
                                entry.size,
                                0,
                            )
                        }
                    }
                })
                .map_err(|e| format!("圧縮ファイルを開けませんでした。{e:#}")),
        );
    } else {
        report(
            ctx,
            explorer::read_folder(path).map(|folder| {
                for entry in folder.items {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    unsafe {
                        item(
                            ctx,
                            wide(&entry.name).as_ptr(),
                            entry.directory,
                            entry.size,
                            entry.modified.unwrap_or(0),
                        )
                    }
                }
                if folder.skipped > 0 {
                    unsafe {
                        message(
                            ctx,
                            wide(&format!("{} 件を読み取れませんでした", folder.skipped)).as_ptr(),
                            false,
                        )
                    }
                }
            }),
        );
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn inspect(ctx: Context, path: Wide, member: Wide) {
    let path = PathBuf::from(unsafe { read(path) });
    let member =
        (!member.is_null()).then(|| unsafe { read(member) }.to_string_lossy().into_owned());
    report(
        ctx,
        fastzip::preview(&path, member.as_deref(), &FLAGS[1])
            .map(|bytes| unsafe { data(ctx, bytes.as_ptr(), bytes.len()) })
            .map_err(|e| format!("{e:#}")),
    );
}
#[unsafe(no_mangle)]
unsafe extern "C" fn execute(ctx: Context, r: &Request) {
    let inputs = (0..r.count)
        .map(|i| PathBuf::from(unsafe { read(*r.inputs.add(i)) }))
        .collect();
    let selected: Vec<String> = (0..r.selections)
        .map(|i| {
            unsafe { read(*r.selected.add(i)) }
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let job = Job {
        inputs,
        directory: PathBuf::from(unsafe { read(r.directory) }),
        name: unsafe { read(r.name) }.to_string_lossy().into_owned(),
        format: match r.format {
            1 => Some(Format::Zip),
            2 => Some(Format::Seven),
            3 => Some(Format::TarGz),
            _ => None,
        },
        level: r.level,
    };
    report(
        ctx,
        job.run_selected(
            &FLAGS[2],
            |p| unsafe { progress(ctx, wide(p.name).as_ptr(), p.bytes, p.total, p.items) },
            (!selected.is_empty()).then_some(selected.as_slice()),
        )
        .map(|out| {
            let path: Vec<_> = out.path.as_os_str().encode_wide().chain([0]).collect();
            unsafe { message(ctx, path.as_ptr(), false) }
        })
        .map_err(|e| format!("{e:#}")),
    );
}
#[unsafe(no_mangle)]
extern "C" fn integrate(ctx: Context, change: i32, on: bool) -> i32 {
    if change == 3 {
        report(ctx, shell::default_apps());
        return 0;
    }
    let option = match change {
        1 => Some("menu".into()),
        2 => Some("candidate".into()),
        _ => None,
    };
    match shell::integration(option, Some(on)) {
        Ok(s) => i32::from(s.menu) + 2 * i32::from(s.candidate),
        Err(e) => {
            report(ctx, Err(e));
            -1
        }
    }
}
fn main() {
    shell::migrate_menu();
    unsafe { desktop() }
}
