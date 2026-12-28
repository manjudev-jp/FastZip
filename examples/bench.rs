use fastzip::{Format, Job};
use std::{fs, sync::atomic::AtomicBool, time::Instant};

fn main() -> anyhow::Result<()> {
    let flag = AtomicBool::new(false);
    let temp = tempfile::tempdir_in("target")?;
    println!(
        "workers available: {}",
        std::thread::available_parallelism()?
    );
    let mut seed = 42u64;
    let block = (0..1024 * 1024)
        .map(|i| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            if i % 4096 < 1024 {
                seed as u8
            } else {
                b"FastZip archive benchmark, sample row 2026-12-26\n"[i % 49]
            }
        })
        .collect::<Vec<u8>>();
    let random = (0..1024 * 1024)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as u8
        })
        .collect::<Vec<_>>();
    for (name, files, bytes, format) in [
        ("media", 64, 1024usize * 1024, Format::Zip),
        ("docs", 128, 512 * 1024, Format::Zip),
        ("tree", 320, 192 * 1024, Format::Zip),
        ("media-7z", 12, 1024 * 1024, Format::Seven),
        ("logs", 64, 512 * 1024, Format::TarGz),
        ("mixed", 128, 512usize * 1024, Format::Zip),
        ("small", 1300, 24 * 1024, Format::Zip),
        ("single", 1, 32 * 1024 * 1024, Format::Zip),
        ("large", 8, 8 * 1024 * 1024, Format::Zip),
        ("seven", 48, 128 * 1024, Format::Seven),
        ("seven-big", 1, 16 * 1024 * 1024, Format::Seven),
        ("noise-zip", 1, 16 * 1024 * 1024, Format::Zip),
        ("noise-7z", 1, 16 * 1024 * 1024, Format::Seven),
        ("tar", 128, 128 * 1024, Format::TarGz),
    ] {
        if std::env::args().len() > 1 && !std::env::args().skip(1).any(|a| a == name) {
            continue;
        }
        let root = temp.path().join(name);
        let mut data = if name.starts_with("noise") || name.starts_with("media") {
            let mut data = random.repeat(bytes.div_ceil(random.len()));
            for v in &mut data {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                *v ^= seed as u8;
            }
            data
        } else {
            block.repeat(bytes.div_ceil(block.len()))
        };
        fs::create_dir(&root)?;
        let vary = |data: &mut [u8], seed: &mut u64| {
            if matches!(name, "media" | "media-7z" | "tree" | "docs" | "logs") {
                for chunk in data.chunks_mut(4096) {
                    let n = if name.starts_with("media") {
                        4096
                    } else {
                        1024
                    };
                    for b in &mut chunk[..n] {
                        *seed ^= *seed << 13;
                        *seed ^= *seed >> 7;
                        *seed ^= *seed << 17;
                        *b = *seed as u8;
                    }
                }
            }
        };
        let initial = seed;
        for i in 0..files {
            vary(&mut data, &mut seed);
            let dir = root.join(format!("dir{}", i % 20));
            fs::create_dir_all(&dir)?;
            fs::write(dir.join(format!("item{i}.bin")), &data[..bytes])?;
        }
        let mut times = vec![];
        let mut packed = 0;
        for _ in 0..3 {
            let job = Job {
                directory: temp.path().into(),
                name: name.into(),
                inputs: vec![root.clone()],
                format: Some(format),
                level: 6,
            };
            let t = Instant::now();
            let out = job.run(&flag, |_| {})?;
            let pack = t.elapsed();
            packed = out.packed;
            let unpack = Job {
                inputs: vec![out.path.clone()],
                format: None,
                ..job
            };
            let t = Instant::now();
            let result = unpack.run(&flag, |_| {})?;
            times.push((
                pack.as_secs_f64() * 1000.,
                t.elapsed().as_secs_f64() * 1000.,
            ));
            assert_eq!(out.bytes, result.bytes);
            assert_eq!(out.items, result.items);
            let mut verification_seed = initial;
            for i in 0..files {
                vary(&mut data, &mut verification_seed);
                let p = result
                    .path
                    .join(name)
                    .join(format!("dir{}/item{i}.bin", i % 20));
                anyhow::ensure!(fs::read(p)? == data[..bytes], "data mismatch in {name}/{i}");
            }
            fs::remove_dir_all(result.path)?;
            fs::remove_file(out.path)?;
        }
        println!("{name} pack/extract ms {times:.1?} packed {packed}");
    }
    Ok(())
}
