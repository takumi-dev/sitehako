//! Shared local job manager. The webview never supplies a program path or CLI flags.
#![forbid(unsafe_code)]
mod audit;
use std::{
    collections::HashSet,
    env, fs, io,
    io::Write,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};
type Reply = Result<Vec<String>, String>;
fn io_err(_: io::Error) -> String {
    "io".into()
}
fn program(p: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut c = Command::new(p);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    c
}
fn engine() -> Option<PathBuf> {
    let name = format!("siteone-crawler{}", env::consts::EXE_SUFFIX);
    let mut paths = vec![];
    if let Some(p) = env::var_os("SITEHAKO_ENGINE") {
        paths.push(PathBuf::from(p));
    }
    if let Some(p) = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_owned))
    {
        paths.push(p.join(&name));
    }
    #[cfg(target_os = "macos")]
    for dir in ["/opt/homebrew/bin", "/usr/local/bin"] {
        paths.push(Path::new(dir).join(&name));
    }
    if let Some(s) = env::var_os("PATH") {
        paths.extend(env::split_paths(&s).map(|p| p.join(&name)));
    }
    paths.into_iter().find(|p| p.is_absolute() && p.is_file())
}
fn pick() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let mut c = {
        let mut c = program("/usr/bin/osascript");
        c.args(["-e", "POSIX path of (choose folder)"]);
        c
    };
    #[cfg(windows)]
    let mut c = {
        let mut c = program("powershell.exe");
        c.args(["-NoProfile","-STA","-Command","[Console]::OutputEncoding=[Text.Encoding]::UTF8; Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.FolderBrowserDialog; if($d.ShowDialog() -eq 'OK'){$d.SelectedPath}"]);
        c
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut c = {
        let mut c = program("zenity");
        c.args(["--file-selection", "--directory"]);
        c
    };
    let output = c.stdout(Stdio::piped()).output().ok()?;
    let p = PathBuf::from(
        String::from_utf8(output.stdout)
            .ok()?
            .trim_end_matches(['\r', '\n']),
    );
    (output.status.success()
        && p.is_absolute()
        && p.is_dir()
        && !p.to_string_lossy().contains(char::is_control))
    .then_some(p)
}
fn show(path: &Path) -> Reply {
    #[cfg(target_os = "macos")]
    let mut c = program("/usr/bin/open");
    #[cfg(windows)]
    let mut c = program("explorer.exe");
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut c = program("xdg-open");
    c.arg(path).spawn().map_err(io_err)?;
    Ok(vec![])
}
fn zip(root: &Path, files: u64) -> Reply {
    if files == 0 {
        return Err("empty".into());
    }
    let output = root.join("site.zip");
    if output.symlink_metadata().is_ok() {
        return Err("exists".into());
    }
    let temp = root.join(".exporting.zip");
    if temp.symlink_metadata().is_ok() {
        return Err("exists".into());
    }
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = program("/usr/bin/ditto");
        c.args(["-c", "-k", "--norsrc"])
            .arg(root.join("site"))
            .arg(&temp);
        c
    };
    #[cfg(windows)]
    let mut cmd = {
        // Keep paths out of PowerShell source and preserve Unicode on Windows.
        let mut c = program("powershell.exe");
        #[cfg(debug_assertions)]
        if env::var_os("SITEHAKO_TEST_DIAGNOSTICS").is_some() {
            c.stderr(Stdio::inherit());
        }
        c.env("SITEHAKO_ZIP_SOURCE", root.join("site"))
            .env("SITEHAKO_ZIP_OUTPUT", &temp)
            .env("SITEHAKO_ZIP_COUNT", files.to_string())
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                include_str!("zip-windows.ps1"),
            ]);
        c
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut cmd = {
        let mut c = program("zip");
        c.current_dir(root.join("site"))
            .args(["-q", "-r"])
            .arg(&temp)
            .arg(".");
        c
    };
    if !cmd.status().is_ok_and(|status| status.success()) {
        let _ = fs::remove_file(temp);
        return Err("zip".into());
    }
    #[cfg(not(windows))]
    if !zip_integrity(&temp) {
        let _ = fs::remove_file(temp);
        return Err("zip".into());
    }
    // Publish without overwriting a ZIP concurrently created by another process.
    let publish = publish_zip(&temp, &output);
    let _ = fs::remove_file(temp);
    publish.map_err(|err| {
        if err.kind() == io::ErrorKind::AlreadyExists {
            "exists"
        } else {
            "zip"
        }
    })?;
    Ok(vec![])
}
// Only test a newly created archive. No files are extracted by this command.
#[cfg(not(windows))]
fn zip_integrity(path: &Path) -> bool {
    program(if cfg!(target_os = "macos") {
        "/usr/bin/unzip"
    } else {
        "unzip"
    })
    .env_remove("UNZIP")
    .env_remove("UNZIPOPT")
    .arg("-tqq")
    .arg(path)
    .status()
    .is_ok_and(|status| status.success())
}

fn publish_zip(temp: &Path, output: &Path) -> io::Result<()> {
    let meta = audit::metadata(temp)?;
    if !meta.is_file() || meta.len() < 22 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // External drives may not support hard links. create_new still reserves
    // the final filename exclusively and never truncates another user's file.
    match fs::hard_link(temp, output) {
        Ok(()) => return Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Err(e),
        Err(_) => {}
    }
    let mut source = fs::File::open(temp)?;
    let mut dest = fs::File::create_new(output)?;
    let result = io::copy(&mut source, &mut dest).and_then(|_| dest.sync_all());
    drop(dest);
    if result.is_err() {
        let _ = fs::remove_file(output);
    }
    result
}
fn host(url: &str) -> Result<&str, String> {
    if url.len() > 2048
        || url.contains(|c: char| c.is_control() || c.is_whitespace())
        || url.contains(['\\', '?', '#'])
    {
        return Err("url".into());
    }
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .ok_or("url")?;
    let authority = rest.split('/').next().unwrap_or("");
    let domain = if let Some((d, port)) = authority.split_once(':') {
        if port.parse::<u16>().unwrap_or(0) == 0 {
            return Err("url".into());
        }
        d
    } else {
        authority
    };
    if domain.len() > 253
        || domain.split('.').any(|s| {
            s.is_empty()
                || s.len() > 63
                || s.starts_with('-')
                || s.ends_with('-')
                || !s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
    {
        return Err("url".into());
    }
    Ok(domain)
}
fn flags(input: &[String]) -> Result<Vec<String>, String> {
    let [url, mode, limit, depth, assets, remove, images] = input else {
        return Err("args".into());
    };
    host(url)?;
    let num = limit.parse::<usize>().map_err(|_| "args")?;
    let levels = depth.parse::<usize>().map_err(|_| "args")?;
    if !(1..=10000).contains(&num)
        || levels > 10
        || [assets, remove, images]
            .iter()
            .any(|s| !matches!(s.as_str(), "0" | "1"))
    {
        return Err("args".into());
    }
    let mut a = vec![
        format!("--url={url}"),
        format!("--max-visited-urls={num}"),
        "--workers=2".into(),
        "--max-reqs-per-sec=3".into(),
        "--config-file=config.txt".into(),
        "--no-color".into(),
        "--no-cache".into(),
        "--output-text-file=run.txt".into(),
        "--output-html-report=".into(),
        "--output-json-file=report.json".into(),
    ];
    if levels == 0 {
        a.push("--single-page".into())
    } else if levels < 10 {
        a.push(format!("--max-depth={levels}"))
    }
    if assets == "1" {
        a.push("--allowed-domain-for-external-files=*".into())
    }
    if images == "0" {
        a.push("--disable-images".into())
    }
    match mode.as_str() {
        "offline" | "migrate" => {
            a.push("--offline-export-dir=site".into());
            a.push(format!("--offline-export-remove-unwanted-code={remove}"));
            if mode == "migrate" {
                a.push("--offline-export-preserve-url-structure".into())
            }
        }
        "md" => a.push("--markdown-export-dir=site".into()),
        _ => return Err("args".into()),
    }
    Ok(a)
}

#[derive(Default)]
struct Stats {
    files: u64,
    bytes: u64,
    pages: u64,
    paths: HashSet<PathBuf>,
}
fn scan(dir: &Path, md: bool, s: &mut Stats) -> io::Result<()> {
    let mut dirs = vec![dir.to_owned()];
    while let Some(p) = dirs.pop() {
        if !audit::metadata(&p)?.is_dir() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        for e in fs::read_dir(p)? {
            let e = e?;
            let file = e.path();
            let t = audit::metadata(&file)?;
            if t.is_dir() {
                dirs.push(file);
                continue;
            }
            s.files += 1;
            s.bytes += t.len();
            s.paths.insert(file.strip_prefix(dir).unwrap().to_owned());
            let ext = file
                .extension()
                .and_then(|v| v.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if t.len() > 0
                && ((md && ext == "md") || (!md && matches!(ext.as_str(), "html" | "htm")))
            {
                s.pages += 1;
            }
        }
    }
    Ok(())
}
fn write_new(path: &Path, text: &str) -> io::Result<()> {
    let mut out = fs::File::create_new(path)?;
    out.write_all(text.as_bytes())?;
    out.sync_all()
}

fn info(dir: &Path) -> Option<(String, String, String)> {
    let text = audit::bounded(&dir.join("info.txt"), 1024).ok()?;
    let fields: Vec<_> = text.lines().collect();
    let [domain, mode, stamp] = fields.as_slice() else {
        return None;
    };
    if stamp.parse::<u64>().is_err()
        || !matches!(*mode, "md" | "offline" | "migrate")
        || host(&format!("https://{domain}")).ok()? != *domain
    {
        return None;
    }
    Some((domain.to_string(), mode.to_string(), stamp.to_string()))
}
fn result(dir: &Path) -> String {
    audit::bounded(&dir.join("result.txt"), 32)
        .ok()
        .filter(|s| {
            matches!(
                s.as_str(),
                "done" | "empty" | "partial" | "failed" | "cancelled"
            )
        })
        .unwrap_or_else(|| "interrupted".into())
}

struct Job {
    child: Child,
    dir: PathBuf,
    mode: String,
}
impl Drop for Job {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
pub struct Manager {
    root: PathBuf,
    job: Option<Job>,
}
impl Manager {
    pub fn new() -> Self {
        let home = env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(PathBuf::from)
            .unwrap_or_default();
        let root = env::var_os("SITEHAKO_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("Downloads").join("SiteHako"));
        Self { root, job: None }
    }
    fn checked(&self, id: &str) -> Result<PathBuf, String> {
        if id.is_empty()
            || id.len() > 128
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
            || !id.starts_with("sh-")
        {
            return Err("args".into());
        }
        audit::metadata(&self.root).map_err(io_err)?;
        let dir = self.root.join(id);
        for p in [&dir, &dir.join("site"), &dir.join("info.txt")] {
            if audit::metadata(p).is_err() {
                return Err("io".into());
            }
        }
        Ok(dir)
    }
    fn start(&mut self, params: &[String]) -> Reply {
        if self.job.is_some() {
            return Err("busy".into());
        }
        let args = flags(params)?;
        let exe = engine().ok_or("missing")?;
        let domain = host(&params[0])?;
        let label = domain.chars().take(65).collect::<String>();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| "clock")?
            .as_millis();
        let id = format!("sh-{stamp}-{label}");
        let dir = self.root.join(&id);
        if !self.root.is_absolute() || self.root.to_string_lossy().contains(char::is_control) {
            return Err("io".into());
        }
        fs::create_dir_all(&self.root).map_err(io_err)?;
        audit::metadata(&self.root).map_err(io_err)?;
        fs::create_dir(&dir).map_err(io_err)?;
        fs::create_dir(dir.join("site")).map_err(io_err)?;
        fs::write(dir.join("config.txt"), "").map_err(io_err)?;
        fs::write(
            dir.join("info.txt"),
            format!("{domain}\n{}\n{stamp}", params[1]),
        )
        .map_err(io_err)?;
        let log = fs::File::create(dir.join("engine.log")).map_err(io_err)?;
        let child = program(exe)
            .current_dir(&dir)
            .args(args)
            .stderr(log.try_clone().map_err(io_err)?)
            .stdout(log)
            .spawn()
            .map_err(|_| {
                let _ = write_new(&dir.join("result.txt"), "failed");
                "launch"
            })?;
        self.job = Some(Job {
            child,
            dir,
            mode: params[1].clone(),
        });
        Ok(vec![id])
    }
    fn poll(&mut self, stop: bool) -> Reply {
        let j = self.job.as_mut().ok_or("idle")?;
        let mut exit = j.child.try_wait().map_err(io_err)?;
        let cancelled = stop && exit.is_none();
        if cancelled {
            j.child.kill().map_err(io_err)?;
            exit = Some(j.child.wait().map_err(io_err)?);
        }
        let mut stats = Stats::default();
        let scanned = scan(&j.dir.join("site"), j.mode == "md", &mut stats);
        let state = if let Some(status) = exit {
            let finished = self.job.take().unwrap();
            let state = if cancelled {
                "cancelled"
            } else if !status.success() || scanned.is_err() {
                "failed"
            } else {
                let check =
                    audit::verify(&finished.dir, &finished.mode, &stats.paths).map_err(io_err)?;
                stats.pages = check.pages;
                let mut summary = check.summary();
                summary["files"] = stats.files.into();
                summary["bytes"] = stats.bytes.into();
                write_new(&finished.dir.join("audit.json"), &summary.to_string())
                    .map_err(io_err)?;
                check.state()
            };
            write_new(&finished.dir.join("result.txt"), state).map_err(io_err)?;
            state
        } else {
            "running"
        };
        Ok(vec![
            state.into(),
            stats.pages.to_string(),
            stats.files.to_string(),
            stats.bytes.to_string(),
        ])
    }
    fn list(&self) -> Reply {
        let mut rows = vec![];
        if !self.root.exists() {
            return Ok(rows);
        }
        for item in fs::read_dir(&self.root).map_err(io_err)?.flatten() {
            let id = item.file_name().to_string_lossy().to_string();
            let Ok(dir) = self.checked(&id) else { continue };
            let Some((domain, mode, stamp)) = info(&dir) else {
                continue;
            };
            let mut status = result(&dir);
            let mut stats = Stats::default();
            if scan(&dir.join("site"), mode == "md", &mut stats).is_err() {
                continue;
            }
            if matches!(status.as_str(), "done" | "partial") && stats.pages == 0 {
                status = "empty".into()
            }
            if matches!(status.as_str(), "done" | "partial") {
                if let Some(saved) = audit::bounded(&dir.join("audit.json"), 65536)
                    .ok()
                    .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                {
                    stats.pages = stats
                        .pages
                        .min(saved["pages"].as_u64().unwrap_or(stats.pages));
                    if saved["bytes"].as_u64() != Some(stats.bytes)
                        || saved["files"].as_u64() != Some(stats.files)
                    {
                        status = "partial".into()
                    }
                } else {
                    status = "partial".into()
                }
            }
            rows.extend([
                id,
                domain.to_string(),
                mode.to_string(),
                stamp.to_string(),
                status,
                stats.pages.to_string(),
                stats.files.to_string(),
                stats.bytes.to_string(),
                audit::metadata(&dir.join("site.zip"))
                    .is_ok_and(|m| m.is_file() && m.len() > 0)
                    .to_string(),
            ]);
        }
        Ok(rows)
    }
    pub fn request(&mut self, action: &str, args: &[String]) -> Reply {
        match (action, args) {
            ("config", []) => Ok(vec![
                self.root.to_string_lossy().into_owned(),
                engine().is_some().to_string(),
            ]),
            ("pick", []) if self.job.is_none() => {
                if let Some(p) = pick() {
                    self.root = p
                }
                self.request("config", &[])
            }
            ("start", params) => self.start(params),
            ("poll", []) => self.poll(false),
            ("stop", []) => self.poll(true),
            ("list", []) => self.list(),
            ("folder" | "preview" | "zip" | "audit", [id]) if self.job.is_none() => {
                let dir = self.checked(id)?;
                if action == "folder" {
                    return show(&dir);
                }
                let (_, mode, _) = info(&dir).ok_or("args")?;
                let mut stats = Stats::default();
                scan(&dir.join("site"), mode == "md", &mut stats).map_err(io_err)?;
                let check = audit::verify(&dir, &mode, &stats.paths).map_err(io_err)?;
                if action == "audit" {
                    return Ok(vec![check.state().into(), check.summary().to_string()]);
                }
                if !matches!(result(&dir).as_str(), "done" | "partial") {
                    return Err("incomplete".into());
                }
                if check.pages == 0 {
                    return Err("empty".into());
                }
                if action == "zip" {
                    if check.state() != "done" {
                        return Err("incomplete".into());
                    }
                    return zip(&dir, stats.files);
                }
                if mode == "md" {
                    return Err("args".into());
                }
                show(&check.entry.ok_or("empty")?)
            }
            _ => Err("args".into()),
        }
    }
}
impl Default for Manager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(mode: &str) -> Vec<String> {
        [
            "https://example.org/notes/",
            mode,
            "1000",
            "10",
            "0",
            "1",
            "1",
        ]
        .map(String::from)
        .into()
    }

    #[test]
    fn invalid_input_is_not_a_command_line() {
        for url in [
            "--upload",
            "https://a:user@host",
            "http://",
            "https://bad host.org",
            "file:///tmp",
            "https://a/?key=x",
            "http://a:0",
            "http://a:65536",
            "https://a/#test",
            "https://bad\\host",
            "https://bad\nhost",
        ] {
            assert!(host(url).is_err(), "{url}");
        }
        assert_eq!(host("http://127.0.0.1:3000/").unwrap(), "127.0.0.1");
        assert_eq!(
            host("https://example.org/%E8%A8%98%E4%BA%8B").unwrap(),
            "example.org"
        );
        for (i, value) in [
            (1, "unknown"),
            (2, "0"),
            (2, "10001"),
            (2, "-1"),
            (3, "11"),
            (4, "--upload"),
            (5, "no"),
            (6, "x"),
        ] {
            let mut r = request("offline");
            r[i] = value.into();
            assert_eq!(flags(&r), Err("args".into()));
        }
    }

    #[test]
    fn all_mode_and_option_combinations_are_explicit() {
        for mode in ["offline", "migrate", "md"] {
            for depth in 0..=10 {
                for bits in 0..8 {
                    let mut r = request(mode);
                    r[3] = depth.to_string();
                    for i in 0..3 {
                        r[4 + i] = ((bits >> i) & 1).to_string();
                    }
                    let args = flags(&r).unwrap();
                    let has = |s: &str| args.iter().any(|f| f == s);
                    assert!(has("--workers=2") && has("--max-reqs-per-sec=3"));
                    assert!(!has("--upload") && !has("--ignore-robots-txt"));
                    assert_eq!(has("--offline-export-dir=site"), mode != "md");
                    assert_eq!(has("--markdown-export-dir=site"), mode == "md");
                    assert_eq!(
                        has("--offline-export-preserve-url-structure"),
                        mode == "migrate"
                    );
                    assert_eq!(has("--single-page"), depth == 0);
                    assert_eq!(
                        has(&format!("--max-depth={depth}")),
                        (1..10).contains(&depth)
                    );
                    assert_eq!(has("--allowed-domain-for-external-files=*"), bits & 1 != 0);
                    assert_eq!(has("--disable-images"), bits & 4 == 0);
                    assert_eq!(
                        has(&format!("--offline-export-remove-unwanted-code={}", r[5])),
                        mode != "md"
                    );
                }
            }
        }
    }
    #[test]
    fn history_cannot_select_an_arbitrary_path() {
        let m = Manager::new();
        for id in [
            "../x",
            "sh-../x",
            "/",
            "sh-..\\x",
            "sh-1:stream",
            "sh-1\0",
            "sh-1\n",
            "a",
            "",
        ] {
            assert!(m.checked(id).is_err());
        }
    }
}

#[cfg(test)]
mod export_tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    static SEQUENCE: AtomicU32 = AtomicU32::new(0);
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let n = SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let dir = env::temp_dir().join(format!("sitehako-{}-{n}", std::process::id()));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn zip_publish_requires_complete_input_and_preserves_a_concurrent_file() {
        let tmp = Temp::new();
        let src = tmp.0.join("creating.zip");
        let output = tmp.0.join("existing.zip");
        fs::write(&src, b"incomplete").unwrap();
        assert!(publish_zip(&src, &output).is_err());
        assert!(!output.exists());
        fs::write(&src, [0; 128]).unwrap();
        fs::write(&output, "already here").unwrap();
        assert_eq!(
            publish_zip(&src, &output).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(&output).unwrap(), b"already here");
        assert!(publish_zip(&src, &tmp.0.join("absent/other.zip")).is_err());
    }
    #[test]
    #[cfg(not(windows))]
    fn zip_integrity_rejects_truncated_archives_and_damaged_entries() {
        let tmp = Temp::new();
        let site = tmp.0.join("site");
        fs::create_dir(&site).unwrap();
        fs::write(site.join("data.bin"), [0x55; 32768]).unwrap();
        assert_eq!(zip(&tmp.0, 0), Err("empty".into()));
        zip(&tmp.0, 1).unwrap();
        let path = tmp.0.join("site.zip");
        assert!(zip_integrity(&path));
        let mut bytes = fs::read(&path).unwrap();
        assert_eq!(&bytes[..4], b"PK\x03\x04");
        let field = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]) as usize;
        let data = 30 + field(26) + field(28);
        bytes[data + 3] ^= 0xff;
        fs::write(&path, &bytes).unwrap();
        assert!(!zip_integrity(&path));
        fs::write(&path, &bytes[..32]).unwrap();
        assert!(!zip_integrity(&path));
    }
    #[test]
    fn relative_roots_and_malformed_arguments_are_rejected() {
        let mut m = Manager {
            root: PathBuf::from("relative/path"),
            job: None,
        };
        for name in ["start", "zip", "folder", "preview", "audit", "pick-other"] {
            assert_eq!(m.request(name, &[]), Err("args".into()))
        }
        assert!(Manager::default().request("config", &[]).is_ok());
    }
    #[test]
    fn info_and_results_never_overwrite_existing_files() {
        let tmp = Temp::new();
        let path = tmp.0.join("result.txt");
        write_new(&path, "cancelled").unwrap();
        assert!(write_new(&path, "done").is_err());
        assert_eq!(result(&tmp.0), "cancelled");
        assert!(audit::bounded(&path, 2).is_err());
        assert!(audit::bounded(&tmp.0, 1024).is_err());
    }
    #[test]
    fn entry_selection_prefers_the_root_and_never_launches_markdown() {
        let tmp = Temp::new();
        let id = String::from("sh-1-example.org");
        let dir = tmp.0.join(&id);
        let site = dir.join("site");
        fs::create_dir_all(site.join("guide")).unwrap();
        for file in ["index.html", "z.htm", "guide/index.html", "article.md"] {
            fs::write(site.join(file), "content").unwrap()
        }
        fs::write(dir.join("report.json"), r#"{"results":[{"status":200}]}"#).unwrap();
        fs::write(dir.join("info.txt"), "example.org\nmd\n1").unwrap();
        write_new(&dir.join("result.txt"), "done").unwrap();
        let mut stats = Stats::default();
        scan(&site, false, &mut stats).unwrap();
        let review = audit::verify(&dir, "offline", &stats.paths).unwrap();
        assert_eq!(review.pages, 3);
        assert_eq!(review.entry, Some(site.join("index.html")));
        let mut m = Manager {
            root: tmp.0.clone(),
            job: None,
        };
        assert_eq!(m.request("preview", &[id]), Err("args".into()));
    }
    #[test]
    fn missing_and_remote_assets_are_distinct_from_external_navigation() {
        let tmp = Temp::new();
        let site = tmp.0.join("site");
        fs::create_dir(&site).unwrap();
        let path = site.join("index.html");
        let files = HashSet::from([PathBuf::from("index.html")]);
        fs::write(
            tmp.0.join("report.json"),
            r#"{"results":[{"status":"200"}]}"#,
        )
        .unwrap();
        for (body, missing, unchecked) in [
            ("<a href=''>home</a>", 0, 0),
            ("<a href='https://example.org/external'>external</a>", 0, 0),
            ("<a href='file:///outside.html'>unsafe</a>", 0, 1),
            ("<a href='http://['>malformed</a>", 0, 1),
            ("<a href='%FF'>encoding</a>", 0, 1),
            ("<base href='./'><a href='index.html#part'>local</a>", 0, 0),
            ("<video src='film.webm'></video>", 1, 0),
            ("<link rel='stylesheet' href='lost.css'><p>body</p>", 1, 0),
            ("<img src='https://example.org/picture.png'>", 0, 1),
        ] {
            fs::write(&path, body).unwrap();
            let a = audit::verify(&tmp.0, "offline", &files).unwrap().summary();
            assert_eq!(a["missing"], missing, "{body}");
            assert_eq!(a["unchecked"], unchecked, "{body}");
        }
    }
}
