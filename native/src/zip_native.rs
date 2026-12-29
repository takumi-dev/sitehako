use crate::audit;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;
use time::{OffsetDateTime, UtcOffset};
use zip::{write::SimpleFileOptions, CompressionMethod, DateTime, ZipArchive, ZipWriter};

#[derive(PartialEq)]
struct Entry {
    name: String,
    path: PathBuf,
    dir: bool,
    len: u64,
    modified: SystemTime,
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

// 旧 .NET 版と同じく現地時刻を DOS 形式で記録し、範囲外は 1980 年初にする。
fn timestamp(modified: SystemTime) -> io::Result<DateTime> {
    let seconds = match modified.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => d.as_secs(),
        Err(_) => return Ok(DateTime::default()),
    };
    let Ok(utc) = OffsetDateTime::from_unix_timestamp(seconds.try_into().map_err(|_| invalid())?)
    else {
        return Ok(DateTime::default());
    };
    if !(1979..=2108).contains(&utc.year()) {
        return Ok(DateTime::default());
    }
    let offset = UtcOffset::local_offset_at(utc).map_err(io::Error::other)?;
    let local = utc.to_offset(offset);
    // ZIP stores local calendar fields, with seconds rounded down to an even value.
    Ok(DateTime::from_date_and_time(
        local.year() as u16,
        local.month() as u8,
        local.day(),
        local.hour(),
        local.minute(),
        local.second(),
    )
    .unwrap_or_default())
}

fn archive_name(relative: &Path) -> io::Result<String> {
    let parts = relative
        .components()
        .map(|c| match c {
            Component::Normal(s) => s.to_str().ok_or_else(invalid),
            _ => Err(invalid()),
        })
        .collect::<io::Result<Vec<_>>>()?;
    Ok(parts.join("/"))
}

fn entries(root: &Path) -> io::Result<Vec<Entry>> {
    let mut pending = vec![root.to_path_buf()];
    let mut result = Vec::new();
    while let Some(dir) = pending.pop() {
        if !audit::metadata(&dir)?.is_dir() {
            return Err(invalid());
        }
        for item in fs::read_dir(dir)? {
            let path = item?.path();
            let meta = audit::metadata(&path)?;
            let relative = path.strip_prefix(root).map_err(|_| invalid())?;
            let mut name = archive_name(relative)?;
            if meta.is_dir() {
                name.push('/');
                pending.push(path.clone());
            }
            if name.is_empty() || name.len() > u16::MAX as usize || name.contains(['\\', ':']) {
                return Err(invalid());
            }
            result.push(Entry {
                name,
                path,
                dir: meta.is_dir(),
                len: meta.len(),
                modified: meta.modified()?,
            });
        }
    }
    result.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(result)
}

impl Entry {
    fn open(&self, root: &Path) -> io::Result<File> {
        // 列挙後にリンクやジャンクションへ差し替えられていないか再確認する。
        for dir in self.path.ancestors().skip(1) {
            if !audit::metadata(dir)?.is_dir() {
                return Err(invalid());
            }
            if dir == root {
                break;
            }
        }
        if !audit::metadata(&self.path)?.is_file() {
            return Err(invalid());
        }
        let mut options = File::options();
        options.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // FILE_FLAG_OPEN_REPARSE_POINT と FILE_SHARE_READ
            options.custom_flags(0x0020_0000).share_mode(1);
        }
        let file = options.open(&self.path)?;
        let meta = file.metadata()?;
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                return Err(invalid());
            }
        }
        if !meta.is_file() || meta.len() != self.len || meta.modified()? != self.modified {
            return Err(invalid());
        }
        Ok(file)
    }
}

pub(super) fn create(root: &Path, output: &Path, expected_files: u64) -> io::Result<()> {
    let before = entries(root)?;
    if expected_files == 0 || before.iter().filter(|e| !e.dir).count() as u64 != expected_files {
        return Err(invalid());
    }
    let mut options = File::options();
    options.read(true).write(true).create_new(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0);
    }
    let file = options.open(output)?;
    let mut writer = ZipWriter::new(file);
    for item in &before {
        let options = SimpleFileOptions::default().last_modified_time(timestamp(item.modified)?);
        if item.dir {
            writer
                .add_directory(&item.name, options)
                .map_err(io::Error::other)?;
        } else {
            let mut source = item.open(root)?;
            // 圧縮後にサイズが増える場合も 32 ビット上限に達する前に ZIP64 を予約する。
            let options = options
                .compression_method(CompressionMethod::Deflated)
                .large_file(item.len >= 4_000_000_000);
            writer
                .start_file(&item.name, options)
                .map_err(io::Error::other)?;
            if io::copy(&mut source, &mut writer)? != item.len {
                return Err(invalid());
            }
        }
    }
    let file = writer.finish().map_err(io::Error::other)?;
    file.sync_all()?;
    verify(root, file, &before)
}

fn verify(root: &Path, file: File, before: &[Entry]) -> io::Result<()> {
    let mut archive = ZipArchive::new(file).map_err(io::Error::other)?;
    if archive.len() != before.len() {
        return Err(invalid());
    }
    let mut a = [0u8; 65536];
    let mut b = [0u8; 65536];
    for item in before {
        let mut entry = archive.by_name(&item.name).map_err(io::Error::other)?;
        if entry.is_symlink()
            || entry.is_dir() != item.dir
            || entry.last_modified() != Some(timestamp(item.modified)?)
        {
            return Err(invalid());
        }
        if item.dir {
            if entry.size() != 0 {
                return Err(invalid());
            }
            continue;
        }
        if entry.size() != item.len {
            return Err(invalid());
        }
        let mut source = item.open(root)?;
        let mut remaining = item.len;
        while remaining > 0 {
            let n = remaining.min(a.len() as u64) as usize;
            source.read_exact(&mut a[..n])?;
            entry.read_exact(&mut b[..n])?;
            if a[..n] != b[..n] {
                return Err(invalid());
            }
            remaining -= n as u64;
        }
        // EOF まで読み CRC エラーと余分なデータも検出する。
        if entry.read(&mut b)? != 0 || source.read(&mut a)? != 0 {
            return Err(invalid());
        }
    }
    if entries(root)? != before {
        return Err(invalid());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{create_zip, export_tests::Temp};

    #[test]
    #[ignore = "4 GiB 超のファイルを全量圧縮・再読込する"]
    fn zip64_roundtrip() {
        let tmp = Temp::new();
        let site = tmp.0.join("site");
        fs::create_dir(&site).unwrap();
        let size = (1u64 << 32) + 17;
        File::create_new(site.join("large"))
            .unwrap()
            .set_len(size)
            .unwrap();
        let out = tmp.0.join("large.zip");
        create(&site, &out, 1).unwrap();
        let mut archive = ZipArchive::new(File::open(out).unwrap()).unwrap();
        assert_eq!(archive.by_name("large").unwrap().size(), size);
    }

    #[test]
    fn unicode_empty_directory_times_and_exclusive_publish() {
        use std::time::Duration;
        let tmp = Temp::new();
        let site = tmp.0.join("site");
        let empty = site.join("記事/空");
        fs::create_dir_all(&empty).unwrap();
        let data = vec![0xab; 131073];
        let path = site.join("記事/🌞 [1].bin");
        fs::write(&path, &data).unwrap();
        fs::write(site.join("zero"), []).unwrap();
        let modified = SystemTime::UNIX_EPOCH + Duration::from_secs(1704067205);
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        let expected = timestamp(modified).unwrap();
        assert_eq!(expected.second(), 4);
        assert!((2023..=2024).contains(&expected.year()));
        assert_eq!(
            timestamp(SystemTime::UNIX_EPOCH).unwrap(),
            DateTime::default()
        );
        let export = || create_zip(&tmp.0, |out| create(&site, out, 2).is_ok());
        export().unwrap();
        let out = tmp.0.join("site.zip");
        let saved = fs::read(&out).unwrap();
        assert_eq!(export(), Err("exists".into()));
        assert_eq!(fs::read(&out).unwrap(), saved);
        assert!(!tmp.0.join(".exporting.zip").exists());
        let mut zip = ZipArchive::new(File::open(out).unwrap()).unwrap();
        assert_eq!(zip.len(), 4);
        assert!(zip.by_name("記事/空/").unwrap().is_dir());
        assert_eq!(zip.by_name("zero").unwrap().size(), 0);
        let mut entry = zip.by_name("記事/🌞 [1].bin").unwrap();
        assert_eq!(entry.last_modified(), Some(expected));
        let mut actual = Vec::new();
        entry.read_to_end(&mut actual).unwrap();
        assert_eq!(actual, data);
    }

    #[test]
    fn rejects_changed_last_file_corruption_and_tree_changes() {
        let tmp = Temp::new();
        let site = tmp.0.join("site");
        fs::create_dir(&site).unwrap();
        fs::write(site.join("a"), "first").unwrap();
        let last = site.join("z");
        fs::write(&last, "second").unwrap();
        let out = tmp.0.join("archive");
        create(&site, &out, 2).unwrap();
        let before = entries(&site).unwrap();
        let check = || verify(&site, File::open(&out).unwrap(), &before);
        fs::write(&last, "SECOND").unwrap();
        File::options()
            .write(true)
            .open(&last)
            .unwrap()
            .set_modified(before[1].modified)
            .unwrap();
        assert!(check().is_err());
        fs::write(&last, "second").unwrap();
        File::options()
            .write(true)
            .open(&last)
            .unwrap()
            .set_modified(before[1].modified)
            .unwrap();
        check().unwrap();
        fs::create_dir(site.join("added")).unwrap();
        assert!(check().is_err());
        fs::remove_dir(site.join("added")).unwrap();
        let mut bytes = fs::read(&out).unwrap();
        let start = ZipArchive::new(io::Cursor::new(&bytes))
            .unwrap()
            .by_name("z")
            .unwrap()
            .data_start()
            .expect("file data offset");
        bytes[start as usize] ^= 0xff;
        fs::write(&out, &bytes).unwrap();
        assert!(check().is_err());
        fs::write(&out, &bytes[..20]).unwrap();
        assert!(check().is_err());
    }

    #[test]
    fn rejects_replaced_archive_with_the_same_file_count() {
        let tmp = Temp::new();
        let site = tmp.0.join("site");
        let other = tmp.0.join("other");
        let out = tmp.0.join("site.zip");
        let replaced = tmp.0.join("other.zip");
        fs::create_dir(&site).unwrap();
        fs::create_dir(&other).unwrap();
        fs::write(site.join("index.html"), "page").unwrap();
        fs::write(other.join("other.html"), "page").unwrap();
        let before = entries(&site).unwrap();
        create(&site, &out, 1).unwrap();
        create(&other, &replaced, 1).unwrap();
        verify(&site, File::open(&out).unwrap(), &before).unwrap();
        assert!(verify(&site, File::open(&replaced).unwrap(), &before).is_err());
        assert_eq!(fs::read(site.join("index.html")).unwrap(), b"page");
        assert!(!site.join("other.html").exists());
    }

    #[test]
    fn failed_export_cleans_stage_without_overwriting() {
        let tmp = Temp::new();
        let site = tmp.0.join("site");
        fs::create_dir(&site).unwrap();
        fs::write(site.join("a"), "data").unwrap();
        let out = tmp.0.join("site.zip");
        for count in [0, 2] {
            assert_eq!(
                create_zip(&tmp.0, |p| create(&site, p, count).is_ok()),
                Err("zip".into())
            );
            assert!(!tmp.0.join(".exporting.zip").exists());
            assert!(!out.exists());
        }
        fs::write(&out, "keep").unwrap();
        assert!(create(&site, &out, 1).is_err());
        assert_eq!(fs::read(out).unwrap(), b"keep");
    }

    #[cfg(unix)]
    #[test]
    fn refuses_links_and_non_utf8() {
        use std::os::unix::{ffi::OsStrExt, fs::symlink};
        let tmp = Temp::new();
        let site = tmp.0.join("site");
        fs::create_dir(&site).unwrap();
        fs::write(tmp.0.join("outside"), "private").unwrap();
        let out = tmp.0.join("archive");
        for target in [tmp.0.join("outside"), tmp.0.clone(), tmp.0.join("missing")] {
            symlink(target, site.join("link")).unwrap();
            assert!(create(&site, &out, 1).is_err());
            assert!(!out.exists());
            fs::remove_file(site.join("link")).unwrap();
        }
        let bad = std::ffi::OsStr::from_bytes(b"bad\xff");
        assert!(archive_name(Path::new(bad)).is_err());
        assert!(archive_name(Path::new("../outside")).is_err());
    }
}
