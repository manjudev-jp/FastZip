//! Link this harness against release builds of the three library versions.
//! Alternate execution order on identical inputs. Verification is outside the timer.
use std::{fs, sync::atomic::AtomicBool, time::Instant};

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let rounds = std::env::var("ROUNDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(6);
    let flag = AtomicBool::new(false);
    let mut seed = 42u64;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed as u8
    };
    let block = (0..1 << 20)
        .map(|i| {
            let byte = random();
            if i % 4096 < 1024 {
                byte
            } else {
                b"FastZip archive benchmark, sample row 2026-12-26\n"[i % 49]
            }
        })
        .collect::<Vec<_>>();
    let noise = (0..1 << 20).map(|_| random()).collect::<Vec<_>>();
    for (name, files, kib, format) in [
        ("mixed", 128, 512, 0),
        ("small", 1300, 24, 0),
        ("single", 1, 32768, 0),
        ("large", 8, 8192, 0),
        ("seven", 48, 128, 1),
        ("seven-big", 1, 16384, 1),
        ("noise-zip", 1, 16384, 0),
        ("noise-7z", 1, 16384, 1),
        ("tar", 128, 128, 2),
        ("distinct", 128, 512, 0),
        ("distinct-small", 1300, 24, 0),
        ("distinct-tar", 128, 128, 2),
        ("distinct-large", 8, 8192, 0),
    ] {
        let size: usize = kib * 1024;
        let mut data = block.repeat(size.div_ceil(block.len()));
        data.truncate(size);
        if name.starts_with("noise") {
            for (i, b) in data.iter_mut().enumerate() {
                *b = noise[i % noise.len()] ^ random();
            }
        }
        if !args.is_empty() && !args.iter().any(|a| a == name) {
            continue;
        }
        let temp = tempfile::tempdir_in("target").unwrap();
        let root = temp.path().join(name);
        let mut expected = Vec::new();
        for i in 0..files {
            let file = format!("dir{}/item{i}.bin", i % 20);
            if name.starts_with("distinct") {
                for chunk in data.chunks_mut(4096) {
                    for b in &mut chunk[..1024] {
                        *b = random();
                    }
                }
            }
            let input = root.join(&file);
            fs::create_dir_all(input.parent().unwrap()).unwrap();
            fs::write(input, &data).unwrap();
            expected.push((file, data.clone()));
        }
        macro_rules! measure {
            ($lib:ident) => {{
                use $lib::{Format, Job};
                let job = Job {
                    directory: temp.path().into(),
                    name: name.into(),
                    inputs: vec![root.clone()],
                    format: Some([Format::Zip, Format::Seven, Format::TarGz][format]),
                    level: 6,
                };
                let start = Instant::now();
                let out = job.run(&flag, |_| {}).unwrap();
                let pack = start.elapsed();
                let unpack = Job {
                    inputs: vec![out.path.clone()],
                    format: None,
                    ..job
                };
                let start = Instant::now();
                let result = unpack.run(&flag, |_| {}).unwrap();
                let elapsed = start.elapsed();
                assert_eq!(out.items, result.items);
                assert_eq!(out.bytes, result.bytes);
                for (file, bytes) in &expected {
                    assert!(fs::read(result.path.join(name).join(file)).unwrap() == *bytes);
                }
                fs::remove_dir_all(&result.path).unwrap();
                fs::remove_file(&out.path).unwrap();
                (
                    pack.as_secs_f64() * 1000.,
                    elapsed.as_secs_f64() * 1000.,
                    out.packed,
                )
            }};
        }
        for round in 0..rounds {
            for version in [
                [6, 7, 8],
                [8, 7, 6],
                [7, 8, 6],
                [6, 8, 7],
                [8, 6, 7],
                [7, 6, 8],
            ][round % 6]
            {
                let (p, e, size) = match version {
                    6 => measure!(old),
                    7 => measure!(prev),
                    8 => measure!(new),
                    _ => unreachable!(),
                };
                println!("{name},{round},0.{version}.0,{p:.3},{e:.3},{size}");
            }
        }
    }
}
