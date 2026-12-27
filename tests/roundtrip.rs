use fastzip::{Format, Job};
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

fn extract(path: &Path) -> Job {
    Job {
        inputs: vec![path.into()],
        directory: path.parent().unwrap().into(),
        name: "展開".into(),
        format: None,
        level: 6,
    }
}

#[test]
fn buffered_zip_keeps_distinct_tails_and_checks_crc() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("資料");
    fs::create_dir(&root)?;
    let flag = AtomicBool::new(false);
    for i in 0..82 {
        let mut data = vec![27u8; 24576];
        if i >= 40 {
            data.push(i);
        } else {
            data.push(0);
        }
        fs::write(root.join(format!("項目{i}.dat")), data)?;
    }
    let mut job = extract(&root);
    job.format = Some(Format::Zip);
    let archive = job.run(&flag, |_| {})?;
    let mut unpack = extract(&archive.path);
    let result = unpack.run(&flag, |_| {})?;
    assert_eq!(result.bytes, archive.bytes);
    for i in 0..82 {
        let name = format!("項目{i}.dat");
        assert!(fs::read(root.join(&name))? == fs::read(result.path.join("資料").join(&name))?);
    }
    let mut bytes = fs::read(&archive.path)?;
    let offset = {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&bytes))?;
        let entry = zip.by_name("資料/項目1.dat")?;
        entry.data_start().unwrap() as usize
    };
    bytes[offset] ^= 0xff;
    fs::write(&archive.path, bytes)?;
    unpack.name = "invalid".into();
    assert!(unpack.run(&flag, |_| {}).is_err());
    assert!(!dir.path().join("invalid").exists());
    Ok(())
}

#[test]
fn independent_members_selection_and_corruption() -> anyhow::Result<()> {
    let flag = AtomicBool::new(false);
    for format in [Format::Seven, Format::Zip] {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("資料");
        fs::create_dir(&root)?;
        for n in 1..=4 {
            fs::write(
                root.join(format!("{n}.bin")),
                vec![n; (512 << 10) + n as usize],
            )?;
        }
        fs::write(root.join("空.txt"), [])?;
        let mut job = extract(&root);
        job.format = Some(format);
        let archive = job.run(&flag, |_| {})?;
        let unpack = extract(&archive.path);
        let selected = [
            "資料/2.bin".into(),
            "資料/4.bin".into(),
            "資料/空.txt".into(),
        ];
        let out = unpack.run_selected(&flag, |_| {}, Some(&selected))?;
        assert_eq!((out.items, out.bytes), (3, (1 << 20) + 6));
        for name in &selected {
            assert!(fs::read(out.path.join(name))? == fs::read(dir.path().join(name))?);
        }
        assert!(!out.path.join("資料/1.bin").exists());
        if format == Format::Seven {
            let mut bytes = fs::read(&archive.path)?;
            bytes[42] ^= 0x55;
            fs::write(&archive.path, bytes)?;
            assert!(unpack.run(&flag, |_| {}).is_err());
            assert_eq!(fs::read_dir(dir.path())?.count(), 3);
        }
    }
    Ok(())
}

#[test]
fn reused_workers_preserve_member_boundaries() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let flag = AtomicBool::new(false);
    let mut job = extract(&dir.path().join("a.bin"));
    job.format = Some(Format::Zip);
    job.inputs.push(dir.path().join("b.bin"));
    job.inputs.push(dir.path().join("c.bin"));
    for (i, input) in job.inputs.iter().enumerate() {
        fs::write(input, vec![i as u8; (6 << 20) + i * 37])?;
    }
    for level in [1, 6, 9] {
        job.level = level;
        let archive = job.run(&flag, |_| {})?;
        let out = extract(&archive.path).run(&flag, |_| {})?;
        for input in &job.inputs {
            assert!(fs::read(input)? == fs::read(out.path.join(input.file_name().unwrap()))?);
        }
    }
    Ok(())
}

#[test]
fn roundtrip() {
    for format in [Format::Zip, Format::Seven, Format::TarGz] {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path();
        let source = base.join("写真");
        fs::create_dir_all(source.join("春/空フォルダー")).unwrap();
        let data = (0..500_000u32)
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>();
        fs::write(source.join("春/桜🌸.bin"), &data).unwrap();
        fs::write(source.join("空.txt"), []).unwrap();
        fs::write(base.join("a.txt"), "hello").unwrap();
        let pack = Job {
            inputs: vec![source, base.join("a.txt")],
            directory: base.into(),
            name: "テスト".into(),
            format: Some(format),
            level: 1,
        };
        let flag = AtomicBool::new(false);
        let out = pack.run(&flag, |_| {}).unwrap();
        assert_eq!(out.bytes, data.len() as u64 + 5);
        let unpack = extract(&out.path);
        fs::create_dir(base.join("展開")).unwrap();
        let result = unpack.run(&flag, |_| {}).unwrap();
        assert_eq!(result.path, base.join("展開 (2)"));
        assert_eq!(result.items, out.items);
        assert_eq!(result.bytes, out.bytes);
        assert_eq!(
            fs::read(result.path.join("写真/春/桜🌸.bin")).unwrap(),
            data
        );
        assert!(result.path.join("写真/春/空フォルダー").is_dir());
        assert!(result.path.join("写真/空.txt").is_file());
        assert_eq!(fs::read(result.path.join("a.txt")).unwrap(), b"hello");
        let again = pack.run(&flag, |_| {}).unwrap();
        assert_ne!(out.path, again.path);
        let mut bytes = fs::read(&out.path).unwrap();
        bytes.truncate(bytes.len() / 2);
        fs::write(&out.path, bytes).unwrap();
        assert!(unpack.run(&flag, |_| {}).is_err(), "{format:?}");
        assert!(!base.join("展開 (3)").exists());
        assert_eq!(fs::read_dir(base).unwrap().count(), 6);
    }
}

#[test]
fn browse_and_extract_selected_paths() {
    for format in [Format::Zip, Format::Seven, Format::TarGz] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("資料");
        fs::create_dir_all(root.join("春/空")).unwrap();
        fs::create_dir_all(root.join("春休み")).unwrap();
        fs::write(root.join("春/桜.txt"), "sakura").unwrap();
        fs::write(root.join("春休み/桜.txt"), "other").unwrap();
        let flag = AtomicBool::new(false);
        let mut pack = extract(&root);
        pack.format = Some(format);
        let archive = pack.run(&flag, |_| {}).unwrap();
        let entries = fastzip::contents(&archive.path, &flag).unwrap();
        assert_eq!(entries.len(), archive.items);
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 2);
        let selected: Vec<_> = entries
            .into_iter()
            .filter(|f| f.path.starts_with("資料/春/"))
            .map(|f| f.path)
            .collect();
        assert_eq!(selected.len(), 2);
        let job = extract(&archive.path);
        let out = job.run_selected(&flag, |_| {}, Some(&selected)).unwrap();
        assert_eq!((out.items, out.bytes), (2, 6));
        assert!(out.path.join("資料/春/空").is_dir());
        assert_eq!(
            fs::read(out.path.join("資料/春/桜.txt")).unwrap(),
            b"sakura"
        );
        assert!(!out.path.join("資料/春休み").exists());
        let stale = [selected[0].clone(), "missing".into()];
        for invalid in [&stale[..], &[], &["../a".into()]] {
            assert!(job.run_selected(&flag, |_| {}, Some(invalid)).is_err());
            assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 3);
        }
    }
}

#[test]
fn preview_is_bounded_and_does_not_extract() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("資料");
    fs::create_dir(&dir).unwrap();
    let flag = AtomicBool::new(false);
    let note = dir.join("案内.txt");
    let image = dir.join("ロゴ.png");
    fs::write(&note, "あ".repeat(100_000)).unwrap();
    fs::write(&image, include_bytes!("../ui/brand.png")).unwrap();
    let expected = fastzip::preview(&note, None, &flag).unwrap();
    assert_eq!(expected.len(), 256 * 1024 + 1);
    for format in [Format::Zip, Format::Seven, Format::TarGz] {
        let mut job = extract(&dir);
        job.format = Some(format);
        let archive = job.run(&flag, |_| {}).unwrap().path;
        let n = fs::read_dir(tmp.path()).unwrap().count();
        assert_eq!(
            fastzip::preview(&archive, Some("資料/案内.txt"), &flag).unwrap(),
            expected
        );
        assert_eq!(
            fastzip::preview(&archive, Some("資料/ロゴ.png"), &flag).unwrap(),
            include_bytes!("../ui/brand.png")
        );
        for invalid in ["../案内.txt", "/案内.txt", "資料", "missing.txt"] {
            assert!(fastzip::preview(&archive, Some(invalid), &flag).is_err());
        }
        assert!(fastzip::preview(&archive, Some("資料/案内.txt"), &AtomicBool::new(true)).is_err());
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), n);
    }
    fs::File::create(&image)
        .unwrap()
        .set_len(12 * 1024 * 1024 + 1)
        .unwrap();
    assert!(fastzip::preview(&image, None, &flag).is_err());
}

#[test]
fn select_later_file_from_solid_block() {
    use sevenz_rust2::{ArchiveEntry, ArchiveWriter, SourceReader};
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("solid.7z");
    let mut writer = ArchiveWriter::create(&path).unwrap();
    let mut entries = Vec::new();
    let mut readers = Vec::new();
    for name in ["first", "second", "last"] {
        let file = temp.path().join(name);
        fs::write(&file, name).unwrap();
        entries.push(ArchiveEntry::from_path(&file, name.to_string()));
        readers.push(SourceReader::new(name.as_bytes()));
    }
    writer.push_archive_entries(entries, readers).unwrap();
    writer.finish().unwrap();
    assert_eq!(
        fastzip::preview(&path, Some("second"), &AtomicBool::new(false)).unwrap(),
        b"second"
    );
    let out = extract(&path)
        .run_selected(&AtomicBool::new(false), |_| {}, Some(&["second".into()]))
        .unwrap();
    assert_eq!(fs::read(out.path.join("second")).unwrap(), b"second");
    assert_eq!(fs::read_dir(out.path).unwrap().count(), 1);
}

#[test]
fn parallel_write_conflict_leaves_no_output() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("duplicate.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    for name in ["one.txt", "two.txt", "./one.txt"] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
    }
    zip.finish().unwrap();
    assert!(extract(&path).run(&AtomicBool::new(false), |_| {}).is_err());
    assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
}

#[test]
fn cancel_removes_incomplete_output() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("data");
    fs::write(&path, [17; 1000]).unwrap();
    let flag = AtomicBool::new(false);
    let mut job = extract(&path);
    job.format = Some(Format::Zip);
    assert!(
        job.run(&flag, |_| flag.store(true, Ordering::Relaxed))
            .is_err()
    );
    assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
}

#[test]
fn zip_traversal_is_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("bad.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    zip.start_file("../outside", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.finish().unwrap();
    let err = extract(&path)
        .run(&AtomicBool::new(false), |_| {})
        .unwrap_err();
    assert!(format!("{err:#}").contains("Windows"), "{err:#}");
    assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
}

#[test]
fn legacy_japanese_zip() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("legacy.zip");
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("ab.txt", zip::write::SimpleFileOptions::default())
        .unwrap();
    let mut bytes = zip.finish().unwrap().into_inner();
    // Use the same two Shift_JIS bytes in the local and central headers.
    while let Some(i) = bytes.windows(6).position(|s| s == b"ab.txt") {
        bytes[i..i + 2].copy_from_slice(&[0x95, 0x5c]); // 表
    }
    fs::write(&path, bytes).unwrap();
    let result = extract(&path).run(&AtomicBool::new(false), |_| {}).unwrap();
    assert!(result.path.join("表.txt").is_file());
}

#[test]
fn tar_link_is_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("link.tgz");
    let encoder = flate2::write::GzEncoder::new(
        fs::File::create(&path).unwrap(),
        flate2::Compression::fast(),
    );
    let mut builder = tar::Builder::new(encoder);
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(tar::EntryType::Symlink);
    header.set_size(0);
    builder
        .append_link(&mut header, "link", "../outside")
        .unwrap();
    builder.into_inner().unwrap().finish().unwrap();
    assert!(extract(&path).run(&AtomicBool::new(false), |_| {}).is_err());
    assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
}
