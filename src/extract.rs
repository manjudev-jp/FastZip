use super::*;
use crossbeam_channel::{Receiver, bounded};
use flate2::bufread::MultiGzDecoder;
use sevenz_rust2::{Archive, ArchiveReader, BlockDecoder, EntryDecision, Password};
use std::borrow::Cow;
use std::sync::Arc;
use std::{
    collections::HashSet,
    fs::File,
    io::{BufReader, Write},
    sync::atomic::AtomicU64,
    time::SystemTime,
};

fn relative(name: &str) -> Result<PathBuf> {
    Ok(PathBuf::from(validated_path(
        name,
        std::path::MAIN_SEPARATOR,
    )?))
}

fn normalized(name: &str) -> Result<String> {
    validated_path(name, '/')
}

fn validated_path(name: &str, separator: char) -> Result<String> {
    ensure!(
        !name.starts_with(['/', '\\']),
        "絶対パスは展開できません（{name}）"
    );
    let mut path = String::with_capacity(name.len());
    for part in name.split(['/', '\\']) {
        if part == "." || part.is_empty() {
            continue;
        }
        check_name(part)?;
        if !path.is_empty() {
            path.push(separator);
        }
        path.push_str(part);
    }
    Ok(path)
}

#[derive(Serialize, Debug)]
pub struct Entry {
    pub path: String,
    pub size: u64,
    pub directory: bool,
}

fn zip_name(raw: &[u8], fallback: impl FnOnce() -> Result<String>) -> Result<Cow<'_, str>> {
    if let Ok(s) = std::str::from_utf8(raw) {
        return Ok(Cow::Borrowed(s));
    }
    if let Some(s) = encoding_rs::SHIFT_JIS.decode_without_bom_handling_and_without_replacement(raw)
    {
        return Ok(s);
    }
    fallback().map(Cow::Owned)
}

// TAR skips unselected members by reading through them. Check cancellation
// inside the stream even if the next header is several GiB away.
pub(crate) struct Cancellable<'a, R>(pub(crate) R, pub(crate) &'a AtomicBool);

impl<R: Read> Read for Cancellable<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.1.load(Ordering::Relaxed) {
            return Err(io::Error::other("読み込みを中止しました"));
        }
        self.0.read(buf)
    }
}

// ZIP and 7z expose their directory without inflating the data. A gzip
// stream has no index, so TAR headers have to be visited in sequence.
pub fn contents(input: &Path, cancel: &AtomicBool) -> Result<Vec<Entry>> {
    let file = File::open(input)?;
    let mut entries = Vec::new();
    let mut total = 0;
    let mut add = |name: &str, directory: bool, size: u64| -> Result<()> {
        ensure!(!cancel.load(Ordering::Relaxed), "読み込みを中止しました");
        ensure!(
            entries.len() < MAX_ITEMS && size <= MAX_BYTES - total,
            "圧縮ファイルが上限を超えています"
        );
        total += size;
        let path = normalized(name)?;
        if !path.is_empty() {
            entries.push(Entry {
                path,
                size,
                directory,
            });
        }
        Ok(())
    };
    let input_reader = BufReader::with_capacity(BUFFER, file);
    match Format::detect(input)? {
        Format::Zip => {
            let archive = zip::ZipArchive::new(input_reader)?;
            ensure!(archive.len() <= MAX_ITEMS, "10万件を超える圧縮ファイルです");
            for i in 0..archive.len() {
                let f = archive.by_index_data(i)?;
                let path = zip_name(f.name_raw(), || Ok(f.name()?.into_owned()))?;
                add(&path, f.is_dir(), f.size())?;
            }
        }
        Format::Seven => {
            let r =
                ArchiveReader::new_with_memory_limit(input_reader, Password::empty(), 512 * 1024)?;
            for f in &r.archive().files {
                add(&f.name, f.is_directory, f.size)?;
            }
        }
        Format::TarGz => {
            let mut r = tar::Archive::new(
                Cancellable(MultiGzDecoder::new(input_reader), cancel)
                    .take(MAX_BYTES + 512 * 1024 * 1024),
            );
            for file in r.entries()? {
                let file = file?;
                add(
                    std::str::from_utf8(&file.path_bytes())?,
                    file.header().entry_type().is_dir(),
                    file.size(),
                )?;
            }
        }
    }
    Ok(entries)
}

// Read only the chosen member into memory. Never create a file, launch a
// handler, or interpret markup. A prefix is sufficient for a text preview.
pub fn preview(input: &Path, member: Option<&str>, cancel: &AtomicBool) -> Result<Vec<u8>> {
    let name = member
        .or_else(|| input.to_str())
        .context("名前が読み取れません")?;
    let ext = Path::new(name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let image = matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp"
    );
    let limit = if image { 12 * 1024 * 1024 } else { 256 * 1024 };
    let read = |r: &mut dyn Read, size: u64| -> Result<Vec<u8>> {
        ensure!(size <= MAX_BYTES, "サイズの上限を超えています");
        ensure!(!image || size <= limit, "画像は12 MiBまで表示できます");
        let mut data = Vec::with_capacity(size.min(limit) as usize + 1);
        Cancellable(r, cancel)
            .take(limit + 1)
            .read_to_end(&mut data)?;
        ensure!(
            data.len() as u64 == size.min(limit + 1),
            "サイズが一致しません"
        );
        Ok(data)
    };
    let file = File::open(input)?;
    let Some(name) = member else {
        let meta = file.metadata()?;
        ensure!(meta.is_file(), "通常のファイルのみ表示できます");
        return read(&mut BufReader::new(file), meta.len());
    };
    ensure!(
        !name.is_empty() && normalized(name)? == name,
        "ファイル名が不正です"
    );
    let source = BufReader::with_capacity(BUFFER, file);
    match Format::detect(input)? {
        Format::Zip => {
            let mut zip = zip::ZipArchive::new(source)?;
            ensure!(zip.len() <= MAX_ITEMS, "項目数が上限を超えています");
            // UTF-8 members normally match the central directory key exactly.
            // Fall back to normalized matching for legacy encodings and separators.
            let exact = zip.index_for_name_raw(name.as_bytes());
            for i in exact.into_iter().chain(0..zip.len()) {
                ensure!(!cancel.load(Ordering::Relaxed), "中止しました");
                let f = zip.by_index_data(i)?;
                let path = zip_name(f.name_raw(), || Ok(f.name()?.into_owned()))?;
                if normalized(&path)? != name {
                    continue;
                }
                ensure!(
                    !f.is_dir() && !f.is_symlink() && !f.encrypted(),
                    "非対応の形式です"
                );
                let len = f.size();
                return read(&mut zip.by_index(i)?, len);
            }
        }
        Format::TarGz => {
            let mut tar = tar::Archive::new(
                Cancellable(MultiGzDecoder::new(source), cancel)
                    .take(MAX_BYTES + 512 * 1024 * 1024),
            );
            for item in tar.entries()?.take(MAX_ITEMS) {
                let mut entry = item?;
                if normalized(std::str::from_utf8(&entry.path_bytes())?)? == name {
                    ensure!(
                        entry.header().entry_type().is_file(),
                        "通常のファイルのみ表示できます"
                    );
                    let len = entry.size();
                    return read(&mut entry, len);
                }
            }
        }
        Format::Seven => {
            let mut reader =
                ArchiveReader::new_with_memory_limit(source, Password::empty(), 512 * 1024)?;
            let archive = reader.archive();
            ensure!(
                archive.files.len() <= MAX_ITEMS,
                "項目数が上限を超えています"
            );
            let mut target = None;
            let mut total = 0;
            for (i, f) in archive.files.iter().enumerate() {
                ensure!(!cancel.load(Ordering::Relaxed), "中止しました");
                ensure!(f.size <= MAX_BYTES - total, "サイズの上限を超えています");
                total += f.size;
                if normalized(&f.name)? == name && target.is_none() {
                    ensure!(
                        !f.is_directory
                            && !f.is_anti_item
                            && (!f.has_windows_attributes || f.windows_attributes & 0x400 == 0),
                        "通常のファイルのみ表示できます"
                    );
                    target = Some((f.name.clone(), archive.stream_map.file_block_index[i]));
                }
            }
            let (raw, block) = target.context("項目が見つかりません")?;
            let needed = archive
                .files
                .iter()
                .zip(&archive.stream_map.file_block_index)
                .filter(|(_, b)| **b == block)
                .map(|(f, _)| f.name.clone())
                .collect::<HashSet<_>>();
            let mut result = None;
            reader.for_each_entries_with_decision(|f, r| {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(EntryDecision::Stop);
                }
                if f.name == raw {
                    result = Some(read(r, f.size));
                    return Ok(EntryDecision::Stop);
                }
                if !needed.contains(&f.name) {
                    return Ok(EntryDecision::SkipBlock);
                }
                io::copy(&mut Cancellable(r, cancel), &mut io::sink())?;
                Ok(EntryDecision::Continue)
            })?;
            if let Some(result) = result {
                return result;
            }
        }
    }
    bail!("圧縮ファイル内に項目が見つかりません")
}
// COPY needs no dictionary. LZMA2 property 24 represents a 16 MiB dictionary. Keep solid blocks,
// filter chains and larger dictionaries on the original serial path.
fn independent_blocks(archive: &Archive) -> bool {
    if archive.is_solid || archive.blocks.len() < 2 {
        return false;
    }
    let simple = archive.blocks.iter().all(|block| {
        let [coder] = block.coders.as_slice() else {
            return false;
        };
        (coder.encoder_method_id() == [0x21] && matches!(coder.properties(), [0..=24]))
            || (coder.encoder_method_id() == [0] && coder.properties().is_empty())
    });
    simple
        && archive.files.iter().enumerate().all(|(i, f)| {
            match archive.stream_map.file_block_index[i] {
                Some(b) => {
                    f.has_stream
                        && !f.is_directory
                        && archive.stream_map.block_first_file_index.get(b) == Some(&i)
                }
                None => !f.has_stream && f.size == 0,
            }
        })
}

enum Payload {
    Bytes(Vec<u8>),
    BufferedZip(Box<zip::read::OwnedZipFileEntry>, Arc<Vec<u8>>),
    Seven(Arc<Archive>, usize),
    Zip(Box<zip::read::OwnedZipFileEntry>),
}

struct Pending {
    path: PathBuf,
    data: Payload,
    modified: Option<SystemTime>,
}

fn create(path: &Path) -> Result<File> {
    File::create_new(path).with_context(|| {
        format!(
            "ファイル名が重複しているか、作成できません（{}）",
            path.display()
        )
    })
}

// Keep the archive read-only until all workers with independent cursors finish.
fn open_archive(path: &Path) -> io::Result<File> {
    let mut opts = File::options();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(1);
    }
    opts.read(true).open(path)
}

fn decode_member(
    src: &mut dyn Read,
    size: u64,
    file: &mut File,
    buf: &mut Vec<u8>,
    cancel: &AtomicBool,
    written: &AtomicU64,
) -> io::Result<()> {
    let mut src = Cancellable(src, cancel);
    let mut remaining = size;
    let capacity = size.clamp(16 << 10, 512 << 10) as usize;
    if buf.len() < capacity {
        buf.resize(capacity, 0);
    }
    while remaining > 0 {
        let n = remaining.min(buf.len() as u64) as usize;
        src.read_exact(&mut buf[..n])?;
        file.write_all(&buf[..n])?;
        remaining -= n as u64;
        written.fetch_add(n as u64, Ordering::Relaxed);
    }
    if src.read(&mut [0])? != 0 {
        return Err(io::Error::other("サイズが一致しません"));
    }
    Ok(())
}

fn write_files(
    rx: Receiver<Pending>,
    cancel: &AtomicBool,
    input: &Path,
    written: &AtomicU64,
) -> Result<()> {
    let mut source = None;
    let mut buf = Vec::new();
    for item in rx {
        ensure!(!cancel.load(Ordering::Relaxed), "処理をキャンセルしました");
        let mut file = create(&item.path)?;
        if let Payload::Bytes(data) = item.data {
            file.write_all(&data)?;
        } else if let Payload::BufferedZip(entry, bytes) = item.data {
            let mut cursor = io::Cursor::new(bytes.as_slice());
            let mut src = entry
                .as_ref()
                .as_ref()
                .with_reader(&mut cursor, Default::default())?;
            decode_member(&mut src, entry.size(), &mut file, &mut buf, cancel, written)?;
        } else {
            let reader = match &mut source {
                Some(r) => r,
                None => source.insert(BufReader::with_capacity(BUFFER, open_archive(input)?)),
            };
            match item.data {
                Payload::Bytes(_) | Payload::BufferedZip(..) => unreachable!(),
                Payload::Zip(entry) => {
                    let mut src = entry
                        .as_ref()
                        .as_ref()
                        .with_reader(reader, Default::default())?;
                    decode_member(&mut src, entry.size(), &mut file, &mut buf, cancel, written)?;
                }
                Payload::Seven(archive, i) => {
                    let index = archive.stream_map.file_block_index[i]
                        .context("7z のブロックがありません")?;
                    let password = Password::empty();
                    let decoder = BlockDecoder::new_with_memory_limit(
                        1,
                        32 * 1024,
                        index,
                        &archive,
                        &password,
                        reader,
                    );
                    ensure!(
                        decoder.entry_count() == 1
                            && std::ptr::eq(&decoder.entries()[0], &archive.files[i]),
                        "7z の項目が一致しません"
                    );
                    let mut decoded = false;
                    decoder.for_each_entries(&mut |f, r| {
                        decode_member(r, f.size, &mut file, &mut buf, cancel, written)?;
                        decoded = true;
                        Ok(true)
                    })?;
                    ensure!(decoded, "7z のブロックが空です");
                }
            }
        }
        if let Some(t) = item.modified {
            let _ = file.set_modified(t);
        }
    }
    Ok(())
}

// Overlap one sequential decoder with disk writes. At most three buffers
// can be in flight. A read or write error disconnects the other endpoint.
fn stream_large(input: &mut impl Read, out: &mut File) -> Result<()> {
    std::thread::scope(|scope| -> Result<()> {
        let (recycle, free) = bounded(3);
        let (send, ready) = bounded::<(Vec<u8>, usize)>(3);
        for _ in 0..3 {
            recycle.send(vec![0; 512 << 10])?;
        }
        let writer =
            std::thread::Builder::new().spawn_scoped(scope, move || -> io::Result<()> {
                for (buf, n) in ready {
                    out.write_all(&buf[..n])?;
                    let _ = recycle.send(buf);
                }
                Ok(())
            })?;
        let result = (|| -> Result<()> {
            loop {
                let mut buf = free.recv().context("書き込みが中断されました")?;
                // Some decoders yield only a few KiB at a time. Batch short reads
                // before crossing the channel and issuing a filesystem write.
                let mut n = 0;
                while n < buf.len() {
                    let read = input.read(&mut buf[n..])?;
                    if read == 0 {
                        break;
                    }
                    n += read;
                }
                if n == 0 {
                    return Ok(());
                }
                send.send((buf, n))
                    .map_err(|_| anyhow::anyhow!("書き込みが中断されました"))?;
            }
        })();
        drop(send);
        writer
            .join()
            .map_err(|_| anyhow::anyhow!("書き込みに失敗しました"))??;
        result
    })
}

struct Target<'a, 'b> {
    root: &'a Path,
    tracker: &'a mut Tracker<'b>,
    enqueue: &'a mut dyn FnMut(Pending) -> Result<()>,
    folders: HashSet<PathBuf>,
    selected: Option<HashSet<&'a str>>,
    written: &'a AtomicU64,
    visited: usize,
    declared: u64,
}

impl Target<'_, '_> {
    fn destination(&mut self, name: &str, dir: bool, size: u64) -> Result<Option<PathBuf>> {
        self.tracker.check()?;
        ensure!(
            self.visited < MAX_ITEMS && size <= MAX_BYTES - self.declared,
            "圧縮ファイルが上限を超えています"
        );
        self.visited += 1;
        self.declared += size;
        let child = relative(name)?;
        if let Some(ref mut selected) = self.selected
            && !selected.remove(child.to_string_lossy().replace('\\', "/").as_str())
        {
            return Ok(None);
        }
        self.tracker.begin(name, size)?;
        let path = self.root.join(&child);
        let folder = if dir {
            path.as_path()
        } else {
            path.parent().context("親フォルダーがありません")?
        };
        if !self.folders.contains(folder) {
            fs::create_dir_all(folder)?;
            self.folders.insert(folder.to_owned());
        }
        if dir {
            ensure!(size == 0, "ディレクトリのサイズが不正です");
            return Ok(None);
        }
        ensure!(!child.as_os_str().is_empty(), "空のファイル名です");
        Ok(Some(path))
    }
    fn entry(
        &mut self,
        name: &str,
        dir: bool,
        size: u64,
        modified: Option<SystemTime>,
        src: &mut dyn Read,
    ) -> Result<()> {
        let Some(path) = self.destination(name, dir, size)? else {
            return Ok(());
        };
        let mut input = Meter {
            source: src,
            tracker: self.tracker,
            name,
            remaining: size,
        };
        if size <= 2 * 1024 * 1024 {
            let mut data = Vec::with_capacity(size as usize + 1);
            input.read_to_end(&mut data)?;
            (self.enqueue)(Pending {
                path,
                data: Payload::Bytes(data),
                modified,
            })?;
            return Ok(());
        }
        let mut out = create(&path)?;
        if size >= 8 << 20 && parallel::workers(2) > 1 {
            stream_large(&mut input, &mut out)?;
        } else {
            let mut buf = vec![0; 512 << 10];
            loop {
                let n = input.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                out.write_all(&buf[..n])?;
            }
        }
        if let Some(t) = modified {
            let _ = out.set_modified(t);
        }
        Ok(())
    }

    fn zip(&mut self, file: &File) -> Result<()> {
        let mut archive = zip::ZipArchive::new(BufReader::with_capacity(BUFFER, file))?;
        let mut files = 0;
        ensure!(archive.len() <= MAX_ITEMS, "10万件を超える圧縮ファイルです");
        let mut matches = Vec::new();
        for i in 0..archive.len() {
            self.tracker.check()?;
            let f = archive.by_index_data(i)?;
            ensure!(!f.encrypted(), "パスワード付きZIPには対応していません");
            ensure!(!f.is_symlink(), "シンボリックリンクは展開できません");
            self.declared = self.declared.saturating_add(f.size());
            if let Some(set) = &self.selected {
                let name = zip_name(f.name_raw(), || Ok(f.name()?.into_owned()))?;
                let canonical = if !name.contains('\\')
                    && !name.starts_with('/')
                    && name.split('/').all(|part| !part.is_empty() && part != ".")
                {
                    for part in name.split('/') {
                        check_name(part)?;
                    }
                    name
                } else {
                    Cow::Owned(normalized(&name)?)
                };
                if !set.contains(canonical.as_ref()) {
                    continue;
                }
                matches.push(i);
            }
            files += u64::from(!f.is_dir());
            self.tracker.total = self.tracker.total.saturating_add(f.size());
        }
        ensure!(
            self.declared <= MAX_BYTES,
            "展開サイズが64 GiBを超えています"
        );
        self.declared = 0;
        // Many independent seeks can repeatedly read the same ranges. Share
        // one bounded, read-only buffer only for full extraction of small ZIPs.
        let packed = file.metadata()?.len();
        let cached = if (64..=4096).contains(&files)
            && self.selected.is_none()
            && packed <= 20 << 20
            && self.tracker.total < files * (256 << 10)
        {
            use std::io::Seek;
            let mut input = file;
            input.rewind()?;
            let mut bytes = vec![0; usize::try_from(packed)?];
            for chunk in bytes.chunks_mut(512 << 10) {
                self.tracker.check()?;
                input.read_exact(chunk)?;
            }
            Some(Arc::new(bytes))
        } else {
            None
        };
        let mut groups = std::collections::HashMap::<PathBuf, usize>::new();
        let mut staged = Vec::new();
        // The first pass already validated names and recorded selected indices.
        let full_count = if self.selected.is_none() {
            archive.len()
        } else {
            0
        };
        for i in (0..full_count).chain(matches) {
            self.tracker.check()?;
            let entry = archive.by_index_data(i)?;
            let name = zip_name(entry.name_raw(), || Ok(entry.name()?.into_owned()))?;
            let time = entry
                .last_modified()
                .and_then(|dt| time::PrimitiveDateTime::try_from(dt).ok())
                .map(|t| t.assume_utc().into());
            // Small members already use the in-memory write queue in entry().
            if cached.is_some() || (files > 1 && self.tracker.total >= files * (64 << 10)) {
                self.tracker.bytes = self.written.load(Ordering::Relaxed);
                if let Some(path) = self.destination(&name, entry.is_dir(), entry.size())? {
                    let item = Pending {
                        path,
                        data: match &cached {
                            Some(bytes) => {
                                Payload::BufferedZip(Box::new(entry.into()), bytes.clone())
                            }
                            None => Payload::Zip(Box::new(entry.into())),
                        },
                        modified: time,
                    };
                    if cached.is_some() {
                        // Interleave writes across directories to reduce contention.
                        let rank = groups
                            .entry(item.path.parent().unwrap().to_owned())
                            .or_default();
                        staged.push((*rank, item));
                        *rank += 1;
                    } else {
                        (self.enqueue)(item)?;
                    }
                }
            } else {
                let name = name.into_owned();
                let mut f = archive.by_index(i)?;
                self.entry(&name, f.is_dir(), f.size(), time, &mut f)?;
            }
        }
        staged.sort_by_key(|(rank, _)| *rank);
        for (_, item) in staged {
            self.tracker.check()?;
            self.tracker.bytes = self.written.load(Ordering::Relaxed);
            self.tracker.report("ZIP を展開中");
            (self.enqueue)(item)?;
        }
        Ok(())
    }

    fn seven(&mut self, file: &File) -> Result<()> {
        let mut source = BufReader::with_capacity(BUFFER, file);
        let archive = Archive::read_with_memory_limit(&mut source, &Password::empty(), 512 * 1024)?;
        ensure!(
            archive.files.len() <= MAX_ITEMS,
            "10万件を超える圧縮ファイルです"
        );
        let mut wanted_blocks = HashSet::new();
        for (i, f) in archive.files.iter().enumerate() {
            ensure!(
                !f.is_anti_item && (!f.has_windows_attributes || f.windows_attributes & 0x400 == 0),
                "削除指定やリンクのある圧縮ファイルは展開できません"
            );
            self.declared = self.declared.saturating_add(f.size);
            if let Some(set) = &self.selected {
                if !set.contains(normalized(&f.name)?.as_str()) {
                    continue;
                }
                wanted_blocks.insert(archive.stream_map.file_block_index[i]);
            }
            self.tracker.total = self.tracker.total.saturating_add(f.size);
        }
        ensure!(
            self.declared <= MAX_BYTES,
            "展開サイズが64 GiBを超えています"
        );
        self.declared = 0;
        if self.tracker.total >= 512 << 10 && independent_blocks(&archive) {
            let archive = Arc::new(archive);
            for (i, f) in archive.files.iter().enumerate() {
                self.tracker.bytes = self.written.load(Ordering::Relaxed);
                let Some(path) = self.destination(&f.name, f.is_directory, f.size)? else {
                    continue;
                };
                let modified = f
                    .has_last_modified_date
                    .then(|| SystemTime::from(f.last_modified_date));
                let data = if f.has_stream {
                    Payload::Seven(archive.clone(), i)
                } else {
                    Payload::Bytes(Vec::new())
                };
                (self.enqueue)(Pending {
                    path,
                    data,
                    modified,
                })?;
            }
            return Ok(());
        }
        // A solid block must be decoded from the beginning to reach any
        // selected member. Leave standalone empty entries (None) to entry().
        let needed = self.selected.as_ref().map(|_| {
            archive
                .files
                .iter()
                .zip(&archive.stream_map.file_block_index)
                .filter(|(_, block)| block.is_none() || wanted_blocks.contains(*block))
                .map(|(f, _)| f.name.clone())
                .collect::<HashSet<_>>()
        });
        let mut reader = ArchiveReader::from_archive(archive, source, Password::empty());
        reader.for_each_entries_with_decision(|f, r| {
            if self.tracker.cancel.load(Ordering::Relaxed) {
                return Err(sevenz_rust2::Error::Other(
                    "処理をキャンセルしました".into(),
                ));
            }
            if needed
                .as_ref()
                .is_some_and(|names| !names.contains(&f.name))
            {
                return Ok(EntryDecision::SkipBlock);
            }
            let time = if f.has_last_modified_date {
                Some(SystemTime::from(f.last_modified_date))
            } else {
                None
            };
            self.entry(&f.name, f.is_directory, f.size, time, r)
                .map_err(|e| sevenz_rust2::Error::Other(format!("{e:#}").into()))?;
            Ok(EntryDecision::Continue)
        })?;
        Ok(())
    }

    fn tar(&mut self, file: File) -> Result<()> {
        let decoder = MultiGzDecoder::new(BufReader::with_capacity(BUFFER, file));
        let mut archive = tar::Archive::new(
            Cancellable(decoder, self.tracker.cancel).take(MAX_BYTES + 512 * 1024 * 1024),
        );
        for item in archive.entries()? {
            let mut entry = item?;
            let kind = entry.header().entry_type();
            ensure!(
                kind.is_dir() || kind.is_file(),
                "リンクや特殊ファイルは展開できません"
            );
            let name = String::from_utf8(entry.path_bytes().into_owned())
                .context("ファイル名がUTF-8ではありません")?;
            let time = entry
                .header()
                .mtime()
                .ok()
                .and_then(|s| SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(s)));
            self.entry(&name, kind.is_dir(), entry.size(), time, &mut entry)?;
        }
        // TAR ends before the gzip checksum. Read through the trailer to verify it.
        let mut rest = archive.into_inner();
        let mut padding = [0; 8192];
        loop {
            self.tracker.check()?;
            let n = rest.read(&mut padding)?;
            if n == 0 {
                break;
            }
            ensure!(
                padding[..n].iter().all(|b| *b == 0),
                "tar末尾に余分なデータがあります"
            );
        }
        ensure!(rest.limit() > 0, "tar.gz のサイズ上限を超えています");
        Ok(())
    }
}

pub(super) fn unpack(
    job: &Job,
    tracker: &mut Tracker,
    selected: Option<&[String]>,
) -> Result<(PathBuf, u64)> {
    let input = &job.inputs[0];
    let format = Format::detect(input)?;
    let file = if format != Format::TarGz {
        open_archive(input)?
    } else {
        File::open(input)?
    };
    let written = &AtomicU64::new(0);
    let packed = file.metadata()?.len();
    let tmp = tempfile::Builder::new()
        .prefix(".fastzip-")
        .tempdir_in(&job.directory)?;
    let selection = selected.map(|s| s.iter().map(String::as_str).collect::<HashSet<_>>());
    ensure!(
        selection.as_ref().is_none_or(|s| !s.is_empty()),
        "展開する項目を選んでください"
    );
    let cancel = tracker.cancel;
    std::thread::scope(|scope| -> Result<()> {
        let workers = parallel::workers(10);
        let (tx, rx) = bounded(workers);
        let (done, waiting) = bounded::<()>(0);
        let mut handles = Vec::new();
        let mut enqueue = |mut item| {
            if handles.len() < workers {
                let receiver = rx.clone();
                let alive = done.clone();
                handles.push(std::thread::Builder::new().spawn_scoped(scope, move || {
                    let _alive = alive;
                    write_files(receiver, cancel, input, written)
                })?);
            }
            loop {
                if handles.iter().any(|h| h.is_finished()) {
                    bail!("ファイルの書き込みに失敗しました");
                }
                match tx.send_timeout(item, Duration::from_millis(100)) {
                    Ok(()) => return Ok(()),
                    Err(e) => item = e.into_inner(),
                }
                ensure!(!cancel.load(Ordering::Relaxed), "処理をキャンセルしました");
            }
        };
        let mut target = Target {
            root: tmp.path(),
            tracker,
            enqueue: &mut enqueue,
            folders: HashSet::new(),
            selected: selection,
            written,
            visited: 0,
            declared: 0,
        };
        let result = match format {
            Format::Zip => target.zip(&file),
            Format::Seven => target.seven(&file),
            Format::TarGz => target.tar(file),
        };
        let missing = target.selected.as_ref().is_some_and(|s| !s.is_empty());
        drop(target);
        drop(tx);
        drop(rx);
        drop(done);
        if format != Format::TarGz {
            while let Err(crossbeam_channel::RecvTimeoutError::Timeout) =
                waiting.recv_timeout(Duration::from_millis(80))
            {
                tracker.bytes = tracker.bytes.max(written.load(Ordering::Relaxed));
                tracker.report("展開中");
            }
            tracker.bytes = tracker.bytes.max(written.load(Ordering::Relaxed));
        }
        for handle in handles {
            handle
                .join()
                .map_err(|_| anyhow::anyhow!("書き込みに失敗しました"))??;
        }
        result?;
        ensure!(
            !missing,
            "圧縮ファイルが変更されました。もう一度開いてください"
        );
        Ok(())
    })?;
    tracker.check()?;
    let path = job.destination()?;
    // Windows can briefly hold a file handle after the last write. Retry
    // only sharing/access conflicts while the intended name remains free.
    let mut attempts = 0;
    loop {
        tracker.check()?;
        ensure!(!path.try_exists()?, "展開先がすでに存在します");
        match fs::rename(tmp.path(), &path) {
            Ok(()) => break,
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) && attempts < 6 => {
                std::thread::sleep(Duration::from_millis(8 << attempts));
                attempts += 1;
            }
            Err(e) => return Err(e).context("展開先のフォルダーを確定できません"),
        }
    }
    let _ = tmp.keep();
    Ok((path, packed))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn large_stream_stops_on_either_error() -> Result<()> {
        let tmp = tempfile::NamedTempFile::new()?;
        let mut readonly = File::open(tmp.path())?;
        assert!(stream_large(&mut io::repeat(42).take(10 << 20), &mut readonly).is_err());
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("read failure"))
            }
        }
        let mut out = tempfile::tempfile()?;
        let mut src = io::repeat(42).take(3 << 20).chain(Broken);
        assert!(stream_large(&mut src, &mut out).is_err());
        Ok(())
    }

    #[test]
    fn short_reads_keep_the_last_partial_buffer() -> Result<()> {
        struct Short<R>(R);
        impl<R: Read> Read for Short<R> {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                let n = buf.len().min(4093);
                self.0.read(&mut buf[..n])
            }
        }
        let data = (0..(1 << 20) + 33)
            .map(|i| (i % 251) as u8)
            .collect::<Vec<_>>();
        let mut file = tempfile::tempfile()?;
        stream_large(&mut Short(data.as_slice()), &mut file)?;
        std::io::Seek::rewind(&mut file)?;
        let mut actual = Vec::new();
        file.read_to_end(&mut actual)?;
        assert_eq!(actual, data);
        Ok(())
    }

    #[test]
    fn windows_names() {
        for bad in [
            "../a",
            "..\\a",
            "/test",
            "x/../bad",
            "C:foo",
            r"\\server\share",
            "bad:name",
            "x/CON.txt",
            "aux .txt",
            "COM¹.exe",
            "lpt².txt",
            "coNouT$.txt",
            "com0",
            "foo. ",
            "x\0txt",
        ] {
            assert!(relative(bad).is_err(), "{bad}");
        }
        assert_eq!(relative("./春/桜.txt").unwrap(), Path::new("春/桜.txt"));
        assert_eq!(normalized(r".\春//./桜.txt").unwrap(), "春/桜.txt");
    }
}
