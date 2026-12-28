#![cfg(windows)]
use fastzip::{Format, Job};
use std::{fs, process::Command, sync::atomic::AtomicBool};

#[test]
fn large_entries_and_store_are_interoperable() -> anyhow::Result<()> {
    let flag = AtomicBool::new(false);
    let mut seed = 42u64;
    let noise: Vec<u8> = (0..(5 << 20) + 23)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as u8
        })
        .collect();
    let mut text = b"FastZip\n".repeat(4 << 20);
    text.push(42);
    for format in [Format::Zip, Format::Seven, Format::TarGz] {
        let dir = tempfile::tempdir()?;
        let a = dir.path().join("large.txt");
        let b = dir.path().join("noise.bin");
        fs::write(&a, &text)?;
        fs::write(&b, &noise)?;
        let c = dir.path().join("medium.bin");
        fs::write(&c, &noise[..512 << 10])?;
        let mut job = Job {
            inputs: vec![a, b, c],
            directory: dir.path().into(),
            name: "large".into(),
            format: Some(format),
            level: 6,
        };
        let out = job.run(&flag, |_| {})?;
        if format == Format::Zip {
            let archive = zip::ZipArchive::new(fs::File::open(&out.path)?)?;
            assert_eq!(
                archive.by_index_data(0)?.compression(),
                zip::CompressionMethod::Deflated
            );
            assert_eq!(
                archive.by_index_data(2)?.compression(),
                zip::CompressionMethod::Stored
            );
            assert_eq!(
                archive.by_index_data(1)?.compression(),
                zip::CompressionMethod::Stored
            );
        }
        job.format = None;
        job.inputs = vec![out.path.clone()];
        let result = job.run(&flag, |_| {})?;
        assert_eq!(result.bytes, out.bytes);
        for (name, data) in [
            ("large.txt", text.as_slice()),
            ("noise.bin", noise.as_slice()),
            ("medium.bin", &noise[..512 << 10]),
        ] {
            assert!(fs::read(result.path.join(name))? == *data);
            let check = Command::new("tar.exe")
                .arg("-xOf")
                .arg(&out.path)
                .arg(name)
                .output()?;
            assert!(
                check.status.success() && check.stdout == *data,
                "{format:?} {name} {}",
                String::from_utf8_lossy(&check.stderr)
            );
        }
        if format == Format::Zip {
            let mut bytes = fs::read(&out.path)?;
            let index = bytes.windows(32).position(|w| w == &noise[..32]).unwrap();
            bytes[index] ^= 1;
            fs::write(&out.path, bytes)?;
            job.name = "corrupt".into();
            assert!(job.run(&flag, |_| {}).is_err());
            assert!(!dir.path().join("corrupt").exists());
        }
    }
    Ok(())
}

#[test]
fn windows_tar_interoperability() {
    let flag = AtomicBool::new(false);
    for (format, ext) in [
        (Format::Zip, "zip"),
        (Format::Seven, "7z"),
        (Format::TarGz, "tar.gz"),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path();
        let input = base.join("docs");
        fs::create_dir(&input).unwrap();
        fs::write(input.join("first.txt"), b"alpha").unwrap();
        fs::write(input.join("second.txt"), b"beta").unwrap();
        let job = Job {
            inputs: vec![input],
            directory: base.into(),
            name: "fastzip".into(),
            format: Some(format),
            level: 6,
        };
        let path = job.run(&flag, |_| {}).unwrap().path;
        let check = Command::new("tar.exe")
            .current_dir(base)
            .args(["-xOf"])
            .arg(path)
            .arg("docs/second.txt")
            .output()
            .unwrap();
        assert!(
            check.status.success(),
            "{ext} {}",
            String::from_utf8_lossy(&check.stderr)
        );
        assert_eq!(check.stdout, b"beta", "{ext}");

        let other = format!("other.{ext}");
        let pack = Command::new("tar.exe")
            .current_dir(base)
            .args(["-acf", &other, "docs"])
            .output()
            .unwrap();
        assert!(
            pack.status.success(),
            "{ext} {}",
            String::from_utf8_lossy(&pack.stderr)
        );
        let result = Job {
            inputs: vec![base.join(other)],
            directory: base.into(),
            name: "extracted".into(),
            format: None,
            level: 6,
        }
        .run(&flag, |_| {})
        .unwrap();
        assert_eq!(
            fs::read(result.path.join("docs/first.txt")).unwrap(),
            b"alpha",
            "{ext}"
        );
        assert_eq!(
            fs::read(result.path.join("docs/second.txt")).unwrap(),
            b"beta",
            "{ext}"
        );
    }
}
