use super::*;
use flate2::{Compression, write::GzEncoder};
use sevenz_rust2::{ArchiveEntry, ArchiveWriter, encoder_options::Lzma2Options};
use std::{
    collections::HashSet,
    fs::File,
    io::{BufReader, BufWriter, Seek, SeekFrom, Write},
};
use zip::{ZipWriter, write::SimpleFileOptions};

struct Source {
    path: PathBuf,
    name: String,
    meta: fs::Metadata,
    size: u64,
}

impl Source {
    #[cfg(windows)]
    fn seven_entry(&self) -> ArchiveEntry {
        use sevenz_rust2::NtTime;
        let date = |value: io::Result<std::time::SystemTime>| {
            value
                .ok()
                .and_then(|t| NtTime::try_from(t).ok())
                .unwrap_or_default()
        };
        let mut entry = ArchiveEntry {
            name: self.name.clone(),
            has_stream: self.meta.is_file(),
            is_directory: self.meta.is_dir(),
            creation_date: date(self.meta.created()),
            last_modified_date: date(self.meta.modified()),
            access_date: date(self.meta.accessed()),
            ..Default::default()
        };
        entry.has_creation_date = entry.creation_date != NtTime::default();
        entry.has_last_modified_date = entry.last_modified_date != NtTime::default();
        entry.has_access_date = entry.access_date != NtTime::default();
        entry
    }
    #[cfg(not(windows))]
    fn seven_entry(&self) -> ArchiveEntry {
        ArchiveEntry::from_path(&self.path, self.name.clone())
    }
}

fn collect(job: &Job, tracker: &mut Tracker) -> Result<Vec<Source>> {
    let mut all = Vec::new();
    let mut roots = HashSet::new();
    for input in &job.inputs {
        let parent = input.parent().context("ドライブ全体は圧縮できません")?;
        let root = input
            .file_name()
            .and_then(|n| n.to_str())
            .context("名前が読み取れません")?;
        ensure!(
            roots.insert(root.to_lowercase()),
            "同じ名前が選択されています（{root}）"
        );
        for result in walkdir::WalkDir::new(input)
            .follow_root_links(false)
            .follow_links(false)
        {
            tracker.check()?;
            if all.len() % 128 == 0 && tracker.last.elapsed() >= Duration::from_millis(250) {
                tracker.report(&format!("ファイルを確認中　{} 項目", all.len()));
            }
            let entry = result?;
            // WalkDir already retrieved the metadata during Windows enumeration.
            let meta = entry.metadata()?;
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                ensure!(
                    meta.file_attributes() & 0x400 == 0,
                    "再解析ポイントは圧縮できません（{}）",
                    entry.path().display()
                );
            }
            ensure!(
                meta.is_file() || meta.is_dir(),
                "リンクや特殊ファイルには対応していません"
            );
            check_name(entry.file_name().to_str().context("名前が読み取れません")?)?;
            let path = entry.into_path();
            let name = path
                .strip_prefix(parent)?
                .to_str()
                .context("名前が読み取れません")?
                .replace('\\', "/");
            let size = if meta.is_dir() { 0 } else { meta.len() };
            ensure!(
                all.len() < MAX_ITEMS && size <= MAX_BYTES - tracker.total,
                "合計サイズ（64 GiB）または項目数（10万件）が上限を超えています"
            );
            tracker.total += size;
            all.push(Source {
                path,
                name,
                size,
                meta,
            });
        }
    }
    Ok(all)
}

fn deflate_level(level: u32) -> u32 {
    if level == 6 { 3 } else { level }
}

fn options(src: &Source, level: u32) -> SimpleFileOptions {
    let opts = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        // Keep the requested search depth for the ZIP64 streaming path.
        .compression_level(Some(level.into()))
        .large_file(src.size >= 0xff00_0000);
    opts.last_modified_time(zip_time(src))
}

fn zip_time(src: &Source) -> zip::DateTime {
    if let Ok(modified) = src.meta.modified() {
        let t = time::OffsetDateTime::from(modified);
        if let Ok(dt) = zip::DateTime::try_from(time::PrimitiveDateTime::new(t.date(), t.time())) {
            return dt;
        }
    }
    zip::DateTime::default()
}

// Sample separated regions and check for periodic data before bypassing compression.
fn should_store(file: &mut (impl Read + Seek), size: u64) -> io::Result<bool> {
    const N: usize = 4096;
    let mut samples = [0; 5 * N];
    let offsets = [0, size / 4, size / 2, 3 * size / 4, size - N as u64];
    for (sample, offset) in samples.as_chunks_mut::<N>().0.iter_mut().zip(offsets) {
        file.seek(SeekFrom::Start(offset))?;
        file.read_exact(sample)?;
        // A strong byte bias already rules out incompressibility.
        let mut counts = [0u16; 256];
        for &byte in sample.iter() {
            counts[byte as usize] += 1;
        }
        if counts.iter().any(|&n| n > 64) {
            file.rewind()?;
            return Ok(false);
        }
    }
    file.rewind()?;
    // One dictionary also finds repetitions across sample boundaries.
    let mut encoder = flate2::write::DeflateEncoder::new(
        Vec::with_capacity(samples.len() + 64),
        Compression::fast(),
    );
    encoder.write_all(&samples)?;
    Ok(encoder.finish()?.len() >= samples.len())
}

fn append_tar<W: Write, R: Read>(
    w: &mut tar::Builder<W>,
    src: &Source,
    reader: &mut Option<R>,
) -> Result<()> {
    let mut header = tar::Header::new_gnu();
    header.set_metadata(&src.meta);
    header.set_size(src.size);
    if let Some(r) = reader {
        w.append_data(&mut header, &src.name, r)?;
    } else {
        w.append_data(&mut header, &src.name, io::empty())?;
    }
    Ok(())
}

// Archive writers query their position at every header. These queries don't
// require an OS seek or a flush as long as we count successful writes.
struct Output<'a> {
    inner: BufWriter<&'a mut File>,
    pos: u64,
}
impl Write for Output<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.pos += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}
impl Seek for Output<'_> {
    fn stream_position(&mut self) -> io::Result<u64> {
        Ok(self.pos)
    }
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        if from != SeekFrom::Current(0) && from != SeekFrom::Start(self.pos) {
            self.pos = self.inner.seek(from)?;
        }
        Ok(self.pos)
    }
}
enum Prepared {
    Stream,
    Tar(Vec<u8>),
    Zip(std::sync::Arc<Encoded>),
    Seven(sevenz_rust2::PreparedBlock),
}

struct Encoded {
    stored: bool,
    bytes: Vec<u8>,
    crc: flate2::Crc,
}

// Keep one small member per lane. Always compare every byte before reuse.
// Filenames and timestamps are written separately for each entry.
#[derive(Default)]
struct Lane {
    encoder: Option<flate2::write::DeflateEncoder<Vec<u8>>>,
    previous: Option<(Vec<u8>, std::sync::Arc<Encoded>)>,
}
impl Lane {
    fn zip(&mut self, data: Vec<u8>, level: u32) -> Result<Prepared> {
        if let Some((previous, encoded)) = &self.previous
            && previous == &data
        {
            return Ok(Prepared::Zip(encoded.clone()));
        }
        // Match the streaming ZIP path. Skip DEFLATE for already compressed
        // members, but still calculate the CRC over the complete source.
        let mut crc = flate2::Crc::new();
        crc.update(&data);
        if level != 9
            && data.len() >= 128 << 10
            && should_store(&mut io::Cursor::new(&data), data.len() as u64)?
        {
            return Ok(Prepared::Zip(std::sync::Arc::new(Encoded {
                bytes: data,
                crc,
                stored: true,
            })));
        }
        let encoder = self.encoder.get_or_insert_with(|| {
            flate2::write::DeflateEncoder::new(Vec::new(), Compression::new(deflate_level(level)))
        });
        encoder.write_all(&data)?;
        let bytes = encoder.reset(Vec::new())?;
        let encoded = std::sync::Arc::new(Encoded {
            bytes,
            crc,
            stored: false,
        });
        if data.len() <= 1 << 20 {
            self.previous = Some((data, encoded.clone()));
        }
        Ok(Prepared::Zip(encoded))
    }
}

fn lzma(size: u64, level: u32) -> Lzma2Options {
    let (preset, limit) = match level {
        1 => (1, 1 << 20),
        6 if size < 32 << 20 => (3, 2 << 20),
        6 => (3, 4 << 20),
        _ => (7, 16 << 20),
    };
    let mut opts = if size >= 32 << 20 && level != 9 && parallel::workers(4) > 1 {
        Lzma2Options::from_level_mt(preset, parallel::workers(4) as u32, 8 << 20)
    } else {
        Lzma2Options::from_level(preset)
    };
    opts.set_dictionary_size(size.clamp(4096, limit).next_power_of_two() as u32);
    opts
}

fn prepare(
    lane: &mut Lane,
    src: &Source,
    format: Format,
    level: u32,
    cancel: &AtomicBool,
) -> Result<Prepared> {
    ensure!(!cancel.load(Ordering::Relaxed), "処理をキャンセルしました");
    let limit = match format {
        Format::Zip => 4 << 20,
        Format::Seven => 2 << 20,
        Format::TarGz => 1 << 20,
    };
    if src.size == 0 || src.size > limit {
        return Ok(Prepared::Stream);
    }
    let mut data = Vec::with_capacity(src.size as usize + 1);
    File::open(&src.path)?
        .take(src.size + 1)
        .read_to_end(&mut data)?;
    ensure!(
        data.len() as u64 == src.size,
        "圧縮中に変更されました（{}）",
        src.name
    );
    match format {
        Format::Zip => lane.zip(data, level),
        Format::Seven => {
            let entry = src.seven_entry();
            let store = level != 9
                && src.size >= 128 << 10
                && should_store(&mut io::Cursor::new(&data), src.size)?;
            let methods = std::sync::Arc::new(vec![if store {
                sevenz_rust2::EncoderMethod::COPY.into()
            } else {
                lzma(src.size, level).into()
            }]);
            let reader = sevenz_rust2::SourceReader::new(data.as_slice());
            Ok(Prepared::Seven(sevenz_rust2::prepare_block(
                methods,
                vec![entry],
                vec![reader],
            )?))
        }
        Format::TarGz => Ok(Prepared::Tar(data)),
    }
}
enum Writer<'a> {
    Zip(Box<ZipWriter<Output<'a>>>),
    Seven(ArchiveWriter<Output<'a>>),
    ParallelTar(tar::Builder<deflate::Blocks<'a, Output<'a>>>),
    Tar(tar::Builder<GzEncoder<Output<'a>>>),
}

impl Writer<'_> {
    fn finish(self) -> Result<()> {
        match self {
            Writer::Zip(w) => w.finish()?.flush()?,
            Writer::Seven(w) => w.finish()?.flush()?,
            Writer::ParallelTar(w) => w.into_inner()?.finish_gzip()?.flush()?,
            Writer::Tar(w) => w.into_inner()?.finish()?.flush()?,
        }
        Ok(())
    }
}

pub(super) fn create(job: &Job, format: Format, tracker: &mut Tracker) -> Result<(PathBuf, u64)> {
    // Enumerate before opening the output, even when saving inside the source.
    let sources = collect(job, tracker)?;
    let mut tmp = tempfile::NamedTempFile::new_in(&job.directory)?;
    let output = Output {
        inner: BufWriter::with_capacity(512 << 10, tmp.as_file_mut()),
        pos: 0,
    };
    let use_blocks = job.level != 9 && parallel::workers(8) > 1;
    let engine = deflate::Engine::new(deflate_level(job.level), tracker.cancel);
    let mut writer = match format {
        Format::Zip => Writer::Zip(Box::new(ZipWriter::new(output))),
        Format::Seven => Writer::Seven(ArchiveWriter::new(output)?),
        Format::TarGz if use_blocks && tracker.total >= 2 << 20 => {
            Writer::ParallelTar(tar::Builder::new(deflate::Blocks::gzip(output, &engine)?))
        }
        Format::TarGz => Writer::Tar(tar::Builder::new(GzEncoder::new(
            output,
            Compression::new(deflate_level(job.level)),
        ))),
    };
    let (jobs, cap) = match format {
        Format::Zip => (10, 4 << 20),
        Format::Seven if sources.iter().all(|s| s.size <= 256 << 10) => (8, 2 << 20),
        Format::Seven => (6, 2 << 20),
        Format::TarGz => (3, 1 << 20),
    };
    let count = sources
        .iter()
        .filter(|f| f.size > 0 && f.size <= cap)
        .take(jobs)
        .count();
    let width = parallel::workers(count.max(1));
    let cancel = tracker.cancel;
    parallel::ordered(
        &sources,
        width,
        || {
            let mut lane = Lane::default();
            move |src| prepare(&mut lane, src, format, job.level, cancel)
        },
        |src, ready| {
            tracker.begin(&src.name, src.size)?;
            match (&mut writer, ready) {
                (Writer::Tar(w), Prepared::Tar(data)) => {
                    append_tar(w, src, &mut Some(data.as_slice()))?;
                    tracker.bytes += src.size;
                    return Ok(());
                }
                (Writer::ParallelTar(w), Prepared::Tar(data)) => {
                    append_tar(w, src, &mut Some(data.as_slice()))?;
                    tracker.bytes += src.size;
                    return Ok(());
                }
                (Writer::Zip(w), Prepared::Zip(file)) => {
                    deflate::append_encoded(
                        w,
                        &src.name,
                        zip_time(src),
                        &file.crc,
                        file.stored,
                        u32::try_from(file.bytes.len())?,
                        file.bytes.as_slice(),
                    )?;
                    tracker.bytes += src.size;
                    return Ok(());
                }
                (Writer::Seven(w), Prepared::Seven(block)) => {
                    w.push_prepared_block(block)?;
                    tracker.bytes += src.size;
                    return Ok(());
                }
                (_, Prepared::Stream) => {}
                _ => unreachable!(),
            }
            let dir = src.meta.is_dir();
            let mut store = false;
            let mut reader = if dir {
                None
            } else {
                let mut file = File::open(&src.path)
                    .with_context(|| format!("読み込めません（{}）", src.name))?;
                store = job.level != 9
                    && format != Format::TarGz
                    && (format == Format::Seven || src.size > 4 << 20)
                    && src.size >= 128 << 10
                    && should_store(&mut file, src.size)?;
                Some(Meter {
                    source: BufReader::with_capacity(BUFFER, file),
                    tracker,
                    name: &src.name,
                    remaining: src.size,
                })
            };
            match &mut writer {
                Writer::Zip(w) => {
                    if let Some(r) = &mut reader {
                        if !store && use_blocks && src.size > 4 << 20 && src.size < 0xff00_0000 {
                            deflate::zip_member(
                                w,
                                r,
                                &src.name,
                                zip_time(src),
                                &engine,
                                &job.directory,
                            )?;
                        } else {
                            let mut opts = options(src, job.level);
                            if store {
                                opts = opts
                                    .compression_method(zip::CompressionMethod::Stored)
                                    .compression_level(None);
                            }
                            w.start_file(&src.name, opts)?;
                            if store {
                                let mut buf = vec![0; 512 << 10];
                                loop {
                                    let n = r.read(&mut buf)?;
                                    if n == 0 {
                                        break;
                                    }
                                    w.write_all(&buf[..n])?;
                                }
                            } else {
                                io::copy(r, w)?;
                            }
                        }
                    } else {
                        w.add_directory(&src.name, SimpleFileOptions::default())?;
                    }
                }
                Writer::Seven(w) => {
                    w.set_content_methods(vec![if store {
                        sevenz_rust2::EncoderMethod::COPY.into()
                    } else {
                        lzma(src.size, job.level).into()
                    }]);
                    let entry = src.seven_entry();
                    w.push_archive_entry(entry, reader.as_mut().filter(|_| src.size > 0))?;
                }
                Writer::Tar(w) => append_tar(w, src, &mut reader)?,
                Writer::ParallelTar(w) => append_tar(w, src, &mut reader)?,
            }
            if let Some(r) = reader {
                ensure!(
                    r.remaining == 0,
                    "圧縮中にファイルが変更されました（{}）",
                    src.name
                );
            }
            Ok(())
        },
    )?;
    writer.finish()?;
    tracker.check()?;
    let packed = tmp.as_file().metadata()?.len();
    let path = job.destination()?;
    tmp.persist_noclobber(&path)?;
    Ok((path, packed))
}
