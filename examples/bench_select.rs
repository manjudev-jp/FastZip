//! Time listing, preview and extraction of the final member in a large ZIP.
use fastzip::{Job, contents, preview};
use std::{fs, io::Write, sync::atomic::AtomicBool, time::Instant};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

fn main() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir_in("target")?;
    let input = tmp.path().join("many.zip");
    let mut zip = ZipWriter::new(fs::File::create(&input)?);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for i in 0..20000 {
        zip.start_file(format!("docs/資料/part-{i}.txt"), options)?;
        zip.write_all(b"FastZip")?;
    }
    zip.finish()?;
    let cancel = AtomicBool::new(false);
    println!("list_ms,preview_ms,extract_ms");
    for _ in 0..7 {
        let dest = tempfile::tempdir_in(tmp.path())?;
        let job = Job {
            inputs: vec![input.clone()],
            directory: dest.path().into(),
            name: "selected".into(),
            format: None,
            level: 6,
        };
        let start = Instant::now();
        let entries = contents(&input, &cancel)?;
        let list = start.elapsed();
        let name = &entries.last().unwrap().path;
        let start = Instant::now();
        let data = preview(&input, Some(name), &cancel)?;
        let preview_time = start.elapsed();
        let start = Instant::now();
        let out = job.run_selected(&cancel, |_| {}, Some(std::slice::from_ref(name)))?;
        let extract = start.elapsed();
        assert_eq!(data, b"FastZip");
        assert_eq!(fs::read(out.path.join(name))?, data);
        println!(
            "{:.3},{:.3},{:.3}",
            list.as_secs_f64() * 1e3,
            preview_time.as_secs_f64() * 1e3,
            extract.as_secs_f64() * 1e3
        );
    }
    Ok(())
}
