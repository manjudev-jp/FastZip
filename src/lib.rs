mod deflate;
mod extract;
mod pack;
mod parallel;
pub use extract::{Entry, contents, preview};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

const MAX_ITEMS: usize = 100_000;
const MAX_BYTES: u64 = 64 * 1024 * 1024 * 1024;
const BUFFER: usize = 128 * 1024;

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    #[serde(rename = "zip")]
    Zip,
    #[serde(rename = "7z")]
    Seven,
    #[serde(rename = "tar.gz")]
    TarGz,
}

impl Format {
    fn suffix(self) -> &'static str {
        match self {
            Self::Zip => ".zip",
            Self::Seven => ".7z",
            Self::TarGz => ".tar.gz",
        }
    }
    pub fn detect(path: &Path) -> Result<Self> {
        let name = path.to_string_lossy().to_ascii_lowercase();
        if name.ends_with(".zip") {
            Ok(Self::Zip)
        } else if name.ends_with(".7z") {
            Ok(Self::Seven)
        } else if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
            Ok(Self::TarGz)
        } else {
            bail!("ZIP、7z、tar.gz のいずれかを選んでください")
        }
    }
}

#[derive(Deserialize, Debug)]
pub struct Job {
    pub inputs: Vec<PathBuf>,
    pub directory: PathBuf,
    pub name: String,
    // None means extract, with the format determined by the input.
    pub format: Option<Format>,
    pub level: u32,
}

#[derive(Serialize, Debug)]
pub struct Outcome {
    pub path: PathBuf,
    pub items: usize,
    pub bytes: u64,
    pub packed: u64,
}

#[derive(Clone, Serialize)]
pub struct Progress<'a> {
    pub name: &'a str,
    pub bytes: u64,
    pub total: u64,
    pub items: usize,
}

struct Tracker<'a> {
    cancel: &'a AtomicBool,
    notify: &'a dyn Fn(Progress),
    last: Instant,
    bytes: u64,
    total: u64,
    items: usize,
}

impl Tracker<'_> {
    fn check(&self) -> io::Result<()> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::other("処理をキャンセルしました"));
        }
        Ok(())
    }
    fn begin(&mut self, name: &str, size: u64) -> Result<()> {
        self.check()?;
        ensure!(
            self.items < MAX_ITEMS,
            "項目数の上限（10万件）を超えています"
        );
        ensure!(
            size <= MAX_BYTES - self.bytes,
            "合計サイズの上限（64 GiB）を超えています"
        );
        self.items += 1;
        self.report(name);
        Ok(())
    }
    fn report(&mut self, name: &str) {
        if self.last.elapsed() >= Duration::from_millis(80) {
            (self.notify)(Progress {
                name,
                bytes: self.bytes,
                total: self.total,
                items: self.items,
            });
            self.last = Instant::now();
        }
    }
}

// Bound the actual stream as well as the size declared by the archive.
struct Meter<'a, 'b, R> {
    source: R,
    tracker: &'a mut Tracker<'b>,
    name: &'a str,
    remaining: u64,
}

impl<R: Read> Read for Meter<'_, '_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.tracker.check()?;
        if buf.is_empty() {
            return Ok(0);
        }
        let n = self.source.read(buf)?;
        if n == 0 && self.remaining != 0 || n as u64 > self.remaining {
            return Err(io::Error::other(format!(
                "サイズが一致しません（{}）",
                self.name
            )));
        }
        self.remaining -= n as u64;
        self.tracker.bytes += n as u64;
        self.tracker.report(self.name);
        Ok(n)
    }
}

fn check_name(name: &str) -> Result<()> {
    let stem = name.split('.').next().unwrap_or("").trim_end();
    // Reserved DOS names fit in seven bytes, including COM/LPT with superscript digits.
    let device = if stem.len() <= 7 {
        let mut buf = [0u8; 7];
        let key = &mut buf[..stem.len()];
        key.copy_from_slice(stem.as_bytes());
        key.make_ascii_uppercase();
        matches!(
            &*key,
            b"CON" | b"PRN" | b"AUX" | b"NUL" | b"CONIN$" | b"CONOUT$"
        ) || ((key.starts_with(b"COM") || key.starts_with(b"LPT"))
            && matches!(&key[3..], [b'0'..=b'9'] | [0xc2, 0xb9 | 0xb2 | 0xb3]))
    } else {
        false
    };
    ensure!(
        !name.is_empty()
            && !device
            && !name.ends_with(['.', ' '])
            && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
            && !name.chars().any(char::is_control),
        "Windowsで使用できない名前です（{name}）"
    );
    Ok(())
}

impl Job {
    pub fn run(&self, cancel: &AtomicBool, notify: impl Fn(Progress)) -> Result<Outcome> {
        self.run_selected(cancel, notify, None)
    }

    pub fn run_selected(
        &self,
        cancel: &AtomicBool,
        notify: impl Fn(Progress),
        selected: Option<&[String]>,
    ) -> Result<Outcome> {
        let mut tracker = Tracker {
            cancel,
            notify: &notify,
            last: Instant::now() - Duration::from_secs(1),
            items: 0,
            bytes: 0,
            total: 0,
        };
        tracker.check()?;
        check_name(&self.name)?;
        ensure!(!self.inputs.is_empty(), "ファイルを選んでください");
        ensure!(
            self.directory.is_dir(),
            "保存先のフォルダーが見つかりません"
        );
        let (path, packed) = if let Some(format) = self.format {
            ensure!(matches!(self.level, 1 | 6 | 9), "圧縮レベルが無効です");
            pack::create(self, format, &mut tracker).context("圧縮できませんでした")?
        } else {
            ensure!(
                self.inputs.len() == 1,
                "展開する圧縮ファイルを1つ選んでください"
            );
            extract::unpack(self, &mut tracker, selected).context("展開できませんでした")?
        };
        Ok(Outcome {
            path,
            items: tracker.items,
            bytes: tracker.bytes,
            packed,
        })
    }

    fn destination(&self) -> Result<PathBuf> {
        let suffix = self.format.map(Format::suffix).unwrap_or("");
        for i in 1..=10000 {
            let number = if i == 1 {
                String::new()
            } else {
                format!(" ({i})")
            };
            let path = self
                .directory
                .join(format!("{}{number}{suffix}", self.name));
            if !path.try_exists()? {
                return Ok(path);
            }
        }
        bail!("同じ名前が多すぎます。別の名前を指定してください")
    }
}
