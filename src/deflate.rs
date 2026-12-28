//! Parallel raw DEFLATE with a bounded batch and a single stream trailer.
//! Each lane ends on a byte boundary (sync flush) without BFINAL. Match
//! distances never cross lanes. Decoders need no support for parallelism.
use crate::{extract::Cancellable, parallel};
use anyhow::{Context, Result};
use crossbeam_channel::{Receiver, Sender, bounded};
use flate2::{Compression, Crc, write::DeflateEncoder};
use std::{
    cell::{OnceCell, RefCell},
    collections::VecDeque,
    io::{self, Read, Seek, Write},
    path::Path,
    sync::Arc,
    sync::atomic::{AtomicBool, Ordering},
    thread::{self, JoinHandle},
};

const CHUNK: usize = 1 << 20;
const END: [u8; 2] = [3, 0];

#[derive(Default)]
struct Piece {
    input: Vec<u8>,
    encoded: Arc<Encoded>,
}

#[derive(Default)]
struct Encoded {
    compressed: Vec<u8>,
    crc: Crc,
}

type Reply = io::Result<Piece>;
struct Task(Piece, Sender<Reply>);
struct Pool {
    recycled: RefCell<Vec<Piece>>,
    tx: Option<Sender<Task>>,
    workers: Vec<JoinHandle<()>>,
}
impl Pool {
    fn start(level: u32) -> io::Result<Self> {
        let width = parallel::workers(8);
        let (tx, rx) = bounded::<Task>(width * 2);
        let mut pool = Self {
            recycled: RefCell::default(),
            tx: Some(tx),
            workers: Vec::with_capacity(width),
        };
        for _ in 0..width {
            let rx = rx.clone();
            pool.workers.push(thread::Builder::new().spawn(move || {
                let mut encoder = DeflateEncoder::new(Vec::new(), Compression::new(level));
                let mut previous = Piece::default();
                while let Ok(Task(mut piece, reply)) = rx.recv() {
                    let result = (|| {
                        // Blocks are byte-aligned and never depend on the preceding dictionary.
                        // Retain just the most recent block in each worker.
                        if previous.input == piece.input {
                            piece.encoded = previous.encoded.clone();
                            piece.input.clear();
                            return Ok(piece);
                        }
                        let mut encoded = Arc::try_unwrap(piece.encoded).unwrap_or_default();
                        encoded.crc = Crc::new();
                        encoded.crc.update(&piece.input);
                        encoded.compressed.clear();
                        // reset finishes the previous stream in its discarded scratch buffer.
                        encoder.reset(encoded.compressed)?;
                        encoder.write_all(&piece.input)?;
                        encoder.flush()?;
                        encoded.compressed = std::mem::take(encoder.get_mut());
                        piece.encoded = Arc::new(encoded);
                        previous.encoded = piece.encoded.clone();
                        std::mem::swap(&mut previous.input, &mut piece.input);
                        piece.input.clear();
                        Ok(piece)
                    })();
                    let _ = reply.send(result);
                }
            })?);
        }
        Ok(pool)
    }
}
impl Drop for Pool {
    fn drop(&mut self) {
        self.tx.take();
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

// Lazily shared by all large members in one archive. Stored files start no workers.
pub(crate) struct Engine<'a> {
    pool: OnceCell<Pool>,
    level: u32,
    cancel: &'a AtomicBool,
}
impl<'a> Engine<'a> {
    pub(crate) fn new(level: u32, cancel: &'a AtomicBool) -> Self {
        Self {
            pool: OnceCell::new(),
            level,
            cancel,
        }
    }
    fn workers(&self) -> io::Result<&Pool> {
        if self.pool.get().is_none() {
            self.pool.set(Pool::start(self.level)?).ok();
        }
        Ok(self.pool.get().unwrap())
    }
}
pub(crate) struct Blocks<'a, W: Write> {
    out: W,
    pool: &'a Pool,
    pending: VecDeque<Receiver<Reply>>,
    current: Piece,
    crc: Crc,
    cancel: &'a AtomicBool,
}
impl<'a, W: Write> Blocks<'a, W> {
    fn new(out: W, engine: &'a Engine) -> io::Result<Self> {
        let pool = engine.workers()?;
        Ok(Self {
            out,
            pool,
            pending: VecDeque::new(),
            current: pool.recycled.borrow_mut().pop().unwrap_or_default(),
            crc: Crc::new(),
            cancel: engine.cancel,
        })
    }
    fn collect(&mut self) -> io::Result<Piece> {
        let piece = self
            .pending
            .pop_front()
            .unwrap()
            .recv()
            .map_err(io::Error::other)??;
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::other("圧縮を中止しました"));
        }
        self.out.write_all(&piece.encoded.compressed)?;
        self.crc.combine(&piece.encoded.crc);
        Ok(piece)
    }
    fn submit(&mut self) -> io::Result<()> {
        if self.current.input.is_empty() {
            return Ok(());
        }
        let (tx, rx) = bounded(1);
        self.pool
            .tx
            .as_ref()
            .unwrap()
            .send(Task(std::mem::take(&mut self.current), tx))
            .map_err(|_| io::Error::other("並列圧縮を中断しました"))?;
        self.pending.push_back(rx);
        if self.pending.len() > self.pool.workers.len() {
            self.current = self.collect()?;
        } else if let Some(piece) = self.pool.recycled.borrow_mut().pop() {
            self.current = piece;
        }
        Ok(())
    }
    fn finish(mut self) -> Result<(W, Crc)> {
        self.flush()?;
        if self.current.input.capacity() > 0 {
            self.pool.recycled.borrow_mut().push(self.current);
        }
        self.out.write_all(&END)?;
        Ok((self.out, self.crc))
    }
    pub(crate) fn gzip(mut out: W, engine: &'a Engine) -> Result<Self> {
        out.write_all(&[0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 255])?;
        Ok(Self::new(out, engine)?)
    }
    pub(crate) fn finish_gzip(self) -> Result<W> {
        let (mut out, crc) = self.finish()?;
        out.write_all(&crc.sum().to_le_bytes())?;
        out.write_all(&crc.amount().to_le_bytes())?;
        Ok(out)
    }
}
impl<W: Write> Write for Blocks<'_, W> {
    fn write(&mut self, mut bytes: &[u8]) -> io::Result<usize> {
        let n = bytes.len();
        while !bytes.is_empty() {
            let input = &mut self.current.input;
            if input.is_empty() {
                input.reserve(CHUNK);
            }
            let take = (CHUNK - input.len()).min(bytes.len());
            input.extend_from_slice(&bytes[..take]);
            bytes = &bytes[take..];
            if input.len() == CHUNK {
                self.submit()?;
            }
        }
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.submit()?;
        while !self.pending.is_empty() {
            let piece = self.collect()?;
            self.pool.recycled.borrow_mut().push(piece);
        }
        self.out.flush()
    }
}

// Supply the zip crate with one complete streamed entry. It owns output
// offsets, directory records, duplicate detection and archive finalization.
// Only used below the ZIP32 size threshold. Spool compressed bytes only.
pub(crate) fn zip_member<W: Write + Seek>(
    writer: &mut zip::ZipWriter<W>,
    src: &mut impl Read,
    name: &str,
    time: zip::DateTime,
    engine: &Engine,
    dir: &Path,
) -> Result<()> {
    let spool = tempfile::spooled_tempfile_in(32 << 20, dir);
    let mut blocks = Blocks::new(spool, engine)?;
    // Read straight into the worker's buffer, including a final EOF check.
    let mut size = 0u32;
    loop {
        let input = &mut blocks.current.input;
        input.reserve(CHUNK + 1);
        let n = src.by_ref().take(CHUNK as u64).read_to_end(input)?;
        size = size
            .checked_add(n as u32)
            .context("ZIP のサイズが上限を超えています")?;
        if n < CHUNK {
            break;
        }
        blocks.submit()?;
    }
    let (mut data, crc) = blocks.finish()?;
    anyhow::ensure!(size == crc.amount(), "圧縮データの長さが一致しません");
    let compressed = u32::try_from(data.stream_position()?)?;
    data.rewind()?;
    append_encoded(
        writer,
        name,
        time,
        &crc,
        false,
        compressed,
        Cancellable(data, engine.cancel),
    )
}

pub(crate) fn append_encoded<W: Write + Seek>(
    writer: &mut zip::ZipWriter<W>,
    name: &str,
    time: zip::DateTime,
    crc: &Crc,
    stored: bool,
    compressed: u32,
    data: impl Read,
) -> Result<()> {
    let size = crc.amount();
    // APPNOTE 4.3.7, UTF-8 name, method 0 or 8, no descriptor or extra field.
    let mut header = Vec::with_capacity(30 + name.len());
    header.extend_from_slice(b"PK\x03\x04");
    let method = if stored { 0 } else { 8 };
    for field in [20u16, 0x800, method, time.timepart(), time.datepart()] {
        header.extend_from_slice(&field.to_le_bytes());
    }
    for field in [crc.sum(), compressed, size] {
        header.extend_from_slice(&field.to_le_bytes());
    }
    header.extend_from_slice(&u16::try_from(name.len())?.to_le_bytes());
    header.extend_from_slice(&0u16.to_le_bytes());
    header.extend_from_slice(name.as_bytes());
    let mut stream = header.as_slice().chain(data);
    let entry =
        zip::read::read_zipfile_from_stream(&mut stream)?.context("ZIP の作成に失敗しました")?;
    writer.raw_copy_file(entry)?;
    Ok(())
}
