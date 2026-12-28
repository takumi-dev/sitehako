//! Shared local job manager. The webview never supplies a program path or CLI flags.
#![forbid(unsafe_code)]
mod audit;
mod crawl;
use crawl::flags;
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
    engine_candidates(
        env::var_os("SITEHAKO_ENGINE").map(PathBuf::from),
        env::current_exe().ok().as_deref(),
        env::var_os("PATH").as_deref(),
    )
    .into_iter()
    .find(|p| p.is_absolute() && p.is_file())
}

// Keep discovery independent of the test process's global PATH and executable.
fn engine_candidates(
    configured: Option<PathBuf>,
    current: Option<&Path>,
    search: Option<&std::ffi::OsStr>,
) -> Vec<PathBuf> {
    let name = format!("siteone-crawler{}", env::consts::EXE_SUFFIX);
    let mut paths: Vec<_> = configured.into_iter().collect();
    if let Some(parent) = current.and_then(Path::parent) {
        paths.push(parent.join(&name));
    }
    #[cfg(target_os = "macos")]
    for dir in ["/opt/homebrew/bin", "/usr/local/bin"] {
        paths.push(Path::new(dir).join(&name));
    }
    if let Some(s) = search {
        paths.extend(env::split_paths(s).map(|p| p.join(&name)));
    }
    paths
}
fn pick(run: impl FnOnce(&mut Command) -> io::Result<std::process::Output>) -> Option<PathBuf> {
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
    let output = run(c.stdout(Stdio::piped())).ok()?;
    let p = PathBuf::from(
        String::from_utf8(output.stdout)
            .ok()?
            .trim_end_matches(['\r', '\n']),
    );
    (output.status.success()
        && p.is_absolute()
        && audit::metadata(&p).is_ok_and(|m| m.is_dir())
        && !p.to_string_lossy().contains(char::is_control))
    .then_some(p)
}
fn show(path: &Path, launch: impl FnOnce(&mut Command) -> io::Result<()>) -> Reply {
    #[cfg(target_os = "macos")]
    let mut c = program("/usr/bin/open");
    #[cfg(windows)]
    let mut c = program("explorer.exe");
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut c = program("xdg-open");
    launch(c.arg(path)).map_err(io_err)?;
    Ok(vec![])
}
fn reveal_zip(dir: &Path, launch: impl FnOnce(&mut Command) -> io::Result<()>) -> Reply {
    let path = dir.join("site.zip");
    if !audit::metadata(&path).is_ok_and(|m| m.is_file() && m.len() > 0) {
        return Err("io".into());
    }
    #[cfg(target_os = "macos")]
    launch(program("/usr/bin/open").arg("-R").arg(path)).map_err(io_err)?;
    #[cfg(windows)]
    launch(program("explorer.exe").arg("/select,").arg(path)).map_err(io_err)?;
    #[cfg(not(any(windows, target_os = "macos")))]
    return show(dir, launch);
    #[cfg(any(windows, target_os = "macos"))]
    Ok(vec![])
}
fn zip(root: &Path, files: u64) -> Reply {
    if files == 0 {
        return Err("empty".into());
    }
    create_zip(root, |temp| {
        #[cfg(target_os = "macos")]
        let mut cmd = {
            let mut c = program("/usr/bin/ditto");
            c.args(["-c", "-k", "--norsrc"])
                .arg(root.join("site"))
                .arg(temp);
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
                .env("SITEHAKO_ZIP_OUTPUT", temp)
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
                .arg(temp)
                .arg(".");
            c
        };
        cmd.status().is_ok_and(|status| status.success())
    })
}

fn zip_error(err: io::Error) -> String {
    if err.kind() == io::ErrorKind::AlreadyExists {
        "exists".into()
    } else {
        "zip".into()
    }
}

fn create_zip(root: &Path, compress: impl FnOnce(&Path) -> bool) -> Reply {
    let output = root.join("site.zip");
    if output.symlink_metadata().is_ok() {
        return Err("exists".into());
    }
    // Reserve the staging name atomically. Two instances must never share a
    // temporary archive or remove the other instance's in-progress output.
    let stage = root.join(".exporting.zip");
    fs::create_dir(&stage).map_err(zip_error)?;
    let temp = stage.join("site.zip");
    let result = (|| {
        if !compress(&temp) {
            return Err("zip".into());
        }
        #[cfg(not(windows))]
        if !zip_integrity(&temp) {
            return Err("zip".into());
        }
        publish_zip(&temp, &output).map_err(zip_error)?;
        Ok(vec![])
    })();
    let _ = fs::remove_file(temp);
    let _ = fs::remove_dir(stage);
    result
}
// Only test a newly created archive. No files are extracted by this command.
#[cfg(not(windows))]
fn zip_integrity(path: &Path) -> bool {
    archive_check_command(env::consts::OS, path)
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(not(windows))]
fn archive_check_command(os: &str, path: &Path) -> Command {
    let tool = if os == "macos" {
        "/usr/bin/unzip"
    } else {
        "unzip"
    };
    let mut check = program(tool);
    check
        .env_remove("UNZIP")
        .env_remove("UNZIPOPT")
        .arg("-tqq")
        .arg(path);
    check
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
    copy_exclusive(fs::File::open(temp)?, output, meta.len())
}

fn copy_exclusive(mut source: impl io::Read, output: &Path, expected: u64) -> io::Result<()> {
    let mut dest = fs::File::create_new(output)?;
    let result = io::copy(&mut source, &mut dest).and_then(|written| {
        if written != expected {
            return Err(io::ErrorKind::InvalidData.into());
        }
        dest.sync_all()
    });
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
#[derive(Default)]
struct Stats {
    files: u64,
    images: u64,
    bytes: u64,
    pages: u64,
    paths: HashSet<PathBuf>,
}
fn image_extension(ext: &str) -> bool {
    matches!(
        ext,
        "png"
            | "apng"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "svg"
            | "avif"
            | "bmp"
            | "ico"
            | "tif"
            | "tiff"
            | "jxl"
    )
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
            if t.len() > 0 && image_extension(&ext) {
                s.images += 1;
            }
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

fn job_identity(domain: &str, now: SystemTime) -> Result<(String, u128), &'static str> {
    let label = domain.chars().take(65).collect::<String>();
    let stamp = now
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "clock")?
        .as_millis();
    Ok((format!("sh-{stamp}-{label}"), stamp))
}

struct Job {
    child: Child,
    log: fs::File,
    pending: Option<(PathBuf, crawl::Plan)>,
    progress: (usize, usize),
    selected: usize,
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
        if !audit::metadata(&dir).map_err(io_err)?.is_dir()
            || !audit::metadata(&dir.join("site")).map_err(io_err)?.is_dir()
            || !audit::metadata(&dir.join("info.txt"))
                .map_err(io_err)?
                .is_file()
        {
            return Err("io".into());
        }
        Ok(dir)
    }
    fn start(&mut self, params: &[String]) -> Reply {
        if self.job.is_some() {
            return Err("busy".into());
        }
        let plan = flags(params)?;
        let exe = engine().ok_or("missing")?;
        let domain = host(&params[0])?;
        let (id, stamp) = job_identity(domain, SystemTime::now())?;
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
        let discover = !plan.discovery.is_empty();
        let (args, name) = if discover {
            (&plan.discovery, "discovery.log")
        } else {
            (&plan.export, "engine.log")
        };
        let (child, log) = crawl::launch(program(&exe), &dir, args, name).map_err(|_| {
            let _ = write_new(&dir.join("result.txt"), "failed");
            "launch"
        })?;
        self.job = Some(Job {
            child,
            log,
            pending: discover.then_some((exe, plan)),
            progress: (0, 0),
            selected: usize::from(!discover),
            dir,
            mode: params[1].clone(),
        });
        Ok(vec![id])
    }
    fn poll(&mut self, stop: bool) -> Reply {
        let j = self.job.as_mut().ok_or("idle")?;
        let mut exit = j.child.try_wait().map_err(io_err)?;
        // A stop received between phases must never launch the export.
        let cancelled = stop && (exit.is_none() || j.pending.is_some());
        if stop && exit.is_none() {
            j.child.kill().map_err(io_err)?;
            exit = Some(j.child.wait().map_err(io_err)?);
        }
        let mut preparation_failed = false;
        if !stop && exit.is_some_and(|status| status.success()) {
            if let Some((exe, mut plan)) = j.pending.take() {
                let next = crawl::seed(&j.dir, &mut plan).and_then(|count| {
                    j.selected = count;
                    if count == 0 {
                        return Ok(None);
                    }
                    crawl::launch(program(exe), &j.dir, &plan.export, "engine.log").map(Some)
                });
                match next {
                    Ok(Some((child, log))) => {
                        j.child = child;
                        j.log = log;
                        j.progress = (0, 0);
                        exit = None;
                    }
                    Ok(None) => (),
                    Err(_) => preparation_failed = true,
                }
            }
        }
        let mut stats = Stats::default();
        let scanned = scan(&j.dir.join("site"), j.mode == "md", &mut stats);
        let mut remote_images = false;
        if let Ok(Some(current)) = crawl::progress(&mut j.log) {
            j.progress = j.progress.max(current);
        }
        let (mut visited, total) = j.progress;
        let selected = j.selected;
        let phase = if j.pending.is_some() {
            "discover"
        } else if stats.files > 0 {
            "write"
        } else {
            "fetch"
        };
        let state = if let Some(status) = exit {
            let finished = self.job.take().unwrap();
            let state = if cancelled {
                "cancelled"
            } else if preparation_failed || !status.success() || scanned.is_err() {
                "failed"
            } else {
                let mut check =
                    audit::verify(&finished.dir, &finished.mode, &stats.paths).map_err(io_err)?;
                if check.restore_images(&finished.dir.join("site")) {
                    stats = Stats::default();
                    scan(&finished.dir.join("site"), false, &mut stats).map_err(io_err)?;
                    check = audit::verify(&finished.dir, &finished.mode, &stats.paths)
                        .map_err(io_err)?;
                }
                visited = check.visited;
                remote_images = check.remote_images;
                stats.pages = check.pages;
                let mut summary = check.summary();
                summary["files"] = stats.files.into();
                summary["bytes"] = stats.bytes.into();
                // A failed diagnostics write must not prevent using the saved files.
                let _ = write_new(&finished.dir.join("audit.json"), &summary.to_string());
                check.state()
            };
            write_new(&finished.dir.join("result.txt"), state).map_err(io_err)?;
            state
        } else {
            "running"
        };
        let mut row = vec![
            state.into(),
            stats.pages.to_string(),
            stats.files.to_string(),
            stats.bytes.to_string(),
            stats.images.to_string(),
            visited.to_string(),
            remote_images.to_string(),
        ];
        if state == "running" {
            row.extend([phase.to_owned(), total.to_string(), selected.to_string()]);
        }
        Ok(row)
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
                    let pages = saved["pages"].as_u64().unwrap_or(0);
                    if pages == 0
                        || pages > stats.pages
                        || saved["bytes"].as_u64() != Some(stats.bytes)
                        || saved["files"].as_u64() != Some(stats.files)
                    {
                        status = "partial".into()
                    } else {
                        stats.pages = pages;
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
        self.dispatch(action, args, Command::output, |cmd| cmd.spawn().map(|_| ()))
    }

    // Only the two interactive OS operations need substitution in headless tests.
    // Command construction and file selection always stay inside the manager.
    fn dispatch(
        &mut self,
        action: &str,
        args: &[String],
        dialog: impl FnOnce(&mut Command) -> io::Result<std::process::Output>,
        launch: impl FnOnce(&mut Command) -> io::Result<()>,
    ) -> Reply {
        match (action, args) {
            ("config", []) => Ok(vec![
                self.root.to_string_lossy().into_owned(),
                engine().is_some().to_string(),
            ]),
            ("pick", []) if self.job.is_none() => {
                if let Some(p) = pick(dialog) {
                    self.root = p
                }
                self.request("config", &[])
            }
            ("start", params) => self.start(params),
            ("poll", []) => self.poll(false),
            ("stop", []) => self.poll(true),
            ("list", []) => self.list(),
            ("logs", [id]) => {
                let dir = self.checked(id)?;
                info(&dir).ok_or("args")?;
                Ok(vec![crawl::logs(&dir).map_err(io_err)?.to_string()])
            }
            ("folder" | "preview" | "zip" | "reveal-zip" | "audit", [id])
                if self.job.is_none() && (action != "audit" || cfg!(debug_assertions)) =>
            {
                let dir = self.checked(id)?;
                if action == "folder" {
                    return show(&dir.join("site"), launch);
                }
                if action == "reveal-zip" {
                    return reveal_zip(&dir, launch);
                }
                let (_, mode, _) = info(&dir).ok_or("args")?;
                let mut stats = Stats::default();
                scan(&dir.join("site"), mode == "md", &mut stats).map_err(io_err)?;
                // ZIP packages the current snapshot, including partial and legacy saves.
                // Only the job state and safe file tree matter, never the report or HTML.
                if action != "audit" && !matches!(result(&dir).as_str(), "done" | "partial") {
                    return Err("incomplete".into());
                }
                if action == "zip" {
                    if stats.bytes == 0 {
                        return Err("empty".into());
                    }
                    return zip(&dir, stats.files);
                }
                let check = audit::verify(&dir, &mode, &stats.paths).map_err(io_err)?;
                if action == "audit" {
                    return Ok(vec![check.state().into(), check.summary().to_string()]);
                }
                if check.pages == 0 {
                    return Err("empty".into());
                }
                if mode == "md" {
                    return Err("args".into());
                }
                show(&check.entry.ok_or("empty")?, launch)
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
                    let plan = flags(&r).unwrap();
                    let args = &plan.export;
                    let has = |s: &str| args.iter().any(|f| f == s);
                    assert!(has("--workers=2") && has("--max-reqs-per-sec=3"));
                    assert!(!has("--upload") && !has("--ignore-robots-txt"));
                    assert_eq!(has("--offline-export-dir=site"), mode != "md");
                    assert_eq!(has("--markdown-export-dir=site"), mode == "md");
                    assert_eq!(
                        has("--offline-export-preserve-url-structure"),
                        mode == "migrate"
                    );
                    assert!(has("--single-page"));
                    assert!(!has("--max-visited-urls=1000"));
                    assert_eq!(plan.discovery.is_empty(), depth == 0);
                    for flag in ["--disable-all-assets", "--max-visited-urls=1000"] {
                        assert_eq!(plan.discovery.iter().any(|s| s == flag), depth != 0);
                    }
                    assert_eq!(
                        plan.discovery.contains(&format!("--max-depth={depth}")),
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
    fn empty_query_image_aliases_are_exact_and_never_overwrite() {
        let tmp = Temp::new();
        let site = tmp.0.join("site");
        let images = site.join("img");
        fs::create_dir_all(&images).unwrap();
        for name in [
            "one.d41d8cd98f.jpg",
            "two.PNG",
            "three.d41d8cd98f.png",
            "app.d41d8cd98f.js",
            "other.abcd.png",
        ] {
            fs::write(images.join(name), [1, 2, 3]).unwrap();
        }
        fs::write(
            site.join("index.html"),
            r#"<img src="img/one.jpg"><img src="img/two.d41d8cd98f.PNG">
            <img src="img/three.png?variant=3"><img src="img/app.js">
            <img src="img/other.png"><img src="img/one.jpg">"#,
        )
        .unwrap();
        let mut stats = Stats::default();
        scan(&site, false, &mut stats).unwrap();
        let check = audit::verify(&tmp.0, "offline", &stats.paths).unwrap();
        assert!(!images.join("one.jpg").exists());
        assert!(check.restore_images(&site));
        assert_eq!(fs::read(images.join("one.jpg")).unwrap(), [1, 2, 3]);
        assert_eq!(
            fs::read(images.join("two.d41d8cd98f.PNG")).unwrap(),
            [1, 2, 3]
        );
        for name in ["three.png", "app.js", "other.png"] {
            assert!(!images.join(name).exists());
        }
        fs::write(images.join("one.jpg"), "user data").unwrap();
        assert!(!check.restore_images(&site));
        assert_eq!(fs::read(images.join("one.jpg")).unwrap(), b"user data");
        // An asset may disappear or become empty after the directory scan.
        fs::remove_file(images.join("one.jpg")).unwrap();
        fs::remove_file(images.join("two.d41d8cd98f.PNG")).unwrap();
        fs::remove_file(images.join("one.d41d8cd98f.jpg")).unwrap();
        fs::write(images.join("two.PNG"), []).unwrap();
        assert!(!check.restore_images(&site));
        assert!(!images.join("one.jpg").exists());
        assert!(!images.join("two.d41d8cd98f.PNG").exists());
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
            (
                "<a href='https://example.org/' rel='noopener noreferrer'>guide</a>",
                0,
                0,
            ),
            (
                "<link rel='stylesheet' href='https://example.org/theme.css'><p>docs</p>",
                0,
                1,
            ),
            ("<a href='file:///outside.html'>unsafe</a>", 0, 1),
            ("<a href='http://['>malformed</a>", 0, 1),
            ("<a href='%FF'>encoding</a>", 0, 1),
            ("<base href='./'><a href='index.html#part'>local</a>", 0, 0),
            (
                "<iframe src='https://www.youtube.com/embed/test?start=10'></iframe>",
                0,
                0,
            ),
            (
                "<iframe src='https://youtube-nocookie.com/embed/test'></iframe>",
                0,
                0,
            ),
            (
                "<iframe src='https://player.vimeo.com/video/123'></iframe>",
                0,
                0,
            ),
            (
                "<iframe src='https://www.youtube.com.example.org/embed/test'></iframe>",
                0,
                1,
            ),
            (
                "<iframe src='https://www.youtube.com/watch'></iframe>",
                0,
                1,
            ),
            ("<img src='https://www.youtube.com/embed/test'>", 0, 1),
            (
                "<iframe src='_www.youtube.com/embed/test.jpg'></iframe>",
                1,
                0,
            ),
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
    #[test]
    fn copy_fallback_removes_partial_data_and_never_replaces_another_file() {
        let temp = Temp::new();
        let dst = temp.0.join("site.zip");
        for length in [7, 9] {
            assert_eq!(
                copy_exclusive(&b"contents"[..], &dst, length)
                    .unwrap_err()
                    .kind(),
                io::ErrorKind::InvalidData
            );
            assert!(!dst.exists());
        }
        struct FailedRead;
        impl io::Read for FailedRead {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::ErrorKind::UnexpectedEof.into())
            }
        }
        use io::Read;
        assert!(copy_exclusive((&b"partial"[..]).chain(FailedRead), &dst, 14).is_err());
        assert!(!dst.exists());
        copy_exclusive(&b"contents"[..], &dst, 8).unwrap();
        assert_eq!(
            copy_exclusive(&b"new"[..], &dst, 3).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(dst).unwrap(), b"contents");
    }

    #[test]
    fn picker_changes_root_only_for_successful_absolute_directories() {
        #[cfg(unix)]
        use std::os::unix::process::ExitStatusExt;
        #[cfg(windows)]
        use std::os::windows::process::ExitStatusExt;
        let tmp = Temp::new();
        let target = tmp.0.join("保存用 notes");
        fs::create_dir(&target).unwrap();
        let file = tmp.0.join("not-a-folder");
        fs::write(&file, "file").unwrap();
        let valid = format!("{}\r\n", target.display()).into_bytes();
        let mut m = Manager {
            root: tmp.0.clone(),
            job: None,
        };
        for (bytes, status) in [
            (Vec::new(), 0),
            (b"relative".to_vec(), 0),
            (vec![0xff], 0),
            (file.to_string_lossy().as_bytes().to_vec(), 0),
            (valid.clone(), 1),
            (valid.clone(), 0),
        ] {
            let selected = status == 0 && bytes == valid;
            let res = m
                .dispatch(
                    "pick",
                    &[],
                    |cmd| {
                        #[cfg(target_os = "macos")]
                        assert_eq!(cmd.get_program(), "/usr/bin/osascript");
                        #[cfg(windows)]
                        assert_eq!(cmd.get_program(), "powershell.exe");
                        assert!(cmd.get_args().count() > 0);
                        Ok(std::process::Output {
                            status: std::process::ExitStatus::from_raw(status),
                            stdout: bytes,
                            stderr: vec![],
                        })
                    },
                    |_| panic!("picker must not open files"),
                )
                .unwrap();
            assert_eq!(res[0], m.root.to_string_lossy());
            assert_eq!(&m.root, if selected { &target } else { &tmp.0 });
        }
        assert_eq!(m.root, target);
        m.dispatch(
            "pick",
            &[],
            |_| Err(io::ErrorKind::NotFound.into()),
            |_| unreachable!(),
        )
        .unwrap();
        assert_eq!(m.root, target);
    }

    #[test]
    fn desktop_open_targets_the_export_or_selects_the_archive() {
        let temp = Temp::new();
        let id = String::from("sh-1-example.org");
        let dir = temp.0.join(&id);
        let site = dir.join("site");
        fs::create_dir_all(site.join("nested")).unwrap();
        fs::write(dir.join("info.txt"), "example.org\noffline\n1").unwrap();
        fs::write(dir.join("result.txt"), "done").unwrap();
        fs::write(dir.join("report.json"), r#"{"results":[{"status":200}]}"#).unwrap();
        for name in ["nested/index.html", "b.htm", "index.html"] {
            fs::write(site.join(name), "<h1>OK</h1>").unwrap();
        }
        let mut m = Manager {
            root: temp.0.clone(),
            job: None,
        };
        let ids = [id];
        let archive = dir.join("site.zip");
        for bytes in [None, Some(""), Some("archive")] {
            if let Some(data) = bytes {
                fs::write(&archive, data).unwrap();
            }
            let result = m.dispatch(
                "reveal-zip",
                &ids,
                |_| unreachable!(),
                |cmd| {
                    let args: Vec<_> = cmd.get_args().collect();
                    #[cfg(target_os = "macos")]
                    assert_eq!(args, [std::ffi::OsStr::new("-R"), archive.as_os_str()]);
                    #[cfg(windows)]
                    assert_eq!(
                        args,
                        [std::ffi::OsStr::new("/select,"), archive.as_os_str()]
                    );
                    #[cfg(not(any(windows, target_os = "macos")))]
                    assert_eq!(args, [dir.as_os_str()]);
                    Ok(())
                },
            );
            assert_eq!(result.is_ok(), bytes == Some("archive"));
        }
        for (action, expected) in [
            ("folder", site.clone()),
            ("preview", site.join("index.html")),
        ] {
            let mut launched = false;
            m.dispatch(
                action,
                &ids,
                |_| unreachable!(),
                |cmd| {
                    let args: Vec<_> = cmd.get_args().collect();
                    assert_eq!(args, [expected.as_os_str()]);
                    launched = true;
                    Ok(())
                },
            )
            .unwrap();
            assert!(launched);
        }
        assert_eq!(
            m.dispatch(
                "preview",
                &ids,
                |_| unreachable!(),
                |_| Err(io::ErrorKind::PermissionDenied.into())
            ),
            Err("io".into())
        );
        fs::write(dir.join("result.txt"), "cancelled").unwrap();
        assert_eq!(
            m.dispatch(
                "preview",
                &ids,
                |_| unreachable!(),
                |_| panic!("cancelled preview")
            ),
            Err("incomplete".into())
        );
        fs::remove_dir_all(&site).unwrap();
        fs::write(&site, "not a directory").unwrap();
        assert!(scan(&site, false, &mut Stats::default()).is_err());
        assert_eq!(
            m.dispatch("folder", &ids, |_| unreachable!(), |_| unreachable!()),
            Err("io".into())
        );
    }

    #[test]
    fn competing_exporters_cannot_erase_a_zip_or_share_staging() {
        let tmp = Temp::new();
        let root = &tmp.0;
        let stage = root.join(".exporting.zip");
        let output = root.join("site.zip");
        assert_eq!(
            create_zip(root, |temp| {
                fs::write(temp, "partial").unwrap();
                assert_eq!(
                    create_zip(root, |_| panic!("concurrent write")),
                    Err("exists".into())
                );
                assert_eq!(fs::read(temp).unwrap(), b"partial");
                false
            }),
            Err("zip".into())
        );
        assert!(!stage.exists());
        assert!(!output.exists());
        assert_eq!(
            create_zip(root, |temp| {
                fs::write(temp, b"invalid").unwrap();
                true
            }),
            Err("zip".into())
        );
        assert!(!stage.exists());
        assert!(!output.exists());
        assert_eq!(
            create_zip(&root.join("missing"), |_| unreachable!()),
            Err("zip".into())
        );

        fs::create_dir(root.join("site")).unwrap();
        fs::write(root.join("site/index.html"), "ok").unwrap();
        zip(root, 1).unwrap();
        let archive = fs::read(&output).unwrap();
        fs::remove_file(&output).unwrap();
        assert_eq!(
            create_zip(root, |temp| {
                fs::write(temp, &archive).unwrap();
                fs::write(&output, "another archive").unwrap();
                true
            }),
            Err("exists".into())
        );
        assert_eq!(fs::read(&output).unwrap(), b"another archive");
        assert!(!stage.exists());
    }
    #[test]
    fn bounded_reads_reject_growth_after_the_size_check() {
        assert_eq!(audit::read_limited(&b"data"[..], 4).unwrap(), "data");
        assert_eq!(
            audit::read_limited(&b"new data"[..], 4).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn discovery_handles_missing_process_information_and_preserves_priority() {
        let tmp = Temp::new();
        let configured = tmp.0.join("explicit");
        let app = tmp.0.join("App").join("SiteHako");
        let dirs = [tmp.0.join("first folder"), tmp.0.join("second")];
        let search = env::join_paths(&dirs).unwrap();
        let name = format!("siteone-crawler{}", env::consts::EXE_SUFFIX);
        let fallbacks = engine_candidates(None, None, None);
        let mut expected = vec![configured.clone(), tmp.0.join("App").join(&name)];
        expected.extend(fallbacks.clone());
        expected.extend(dirs.iter().map(|d| d.join(&name)));
        assert_eq!(
            engine_candidates(Some(configured.clone()), Some(&app), Some(&search)),
            expected
        );
        assert_eq!(
            engine_candidates(None, Some(&app), None),
            expected[1..2 + fallbacks.len()]
        );
        assert_eq!(engine_candidates(None, None, Some(&search)), expected[2..]);
        assert_eq!(
            engine_candidates(Some(configured), None, None),
            [&expected[..1], &fallbacks[..]].concat()
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn archive_checker_keeps_paths_literal_and_disables_environment_options() {
        let path = Path::new("/sample folder/日本語 [1].zip");
        for (os, expected) in [("macos", "/usr/bin/unzip"), ("linux", "unzip")] {
            let check = archive_check_command(os, path);
            assert_eq!(check.get_program(), expected);
            let args: Vec<_> = check.get_args().collect();
            assert_eq!(args, [std::ffi::OsStr::new("-tqq"), path.as_os_str()]);
            for key in ["UNZIP", "UNZIPOPT"] {
                assert!(check.get_envs().any(|(k, v)| k == key && v.is_none()));
            }
        }
    }

    #[test]
    fn job_identity_rejects_time_before_epoch_and_bounds_long_labels() {
        use std::time::Duration;
        assert_eq!(
            job_identity("example.org", UNIX_EPOCH - Duration::from_secs(1)),
            Err("clock")
        );
        assert_eq!(
            job_identity("example.org", UNIX_EPOCH).unwrap(),
            ("sh-0-example.org".into(), 0)
        );
        let domain = format!("{}.example.org", "a".repeat(63));
        let (id, stamp) =
            job_identity(&domain, UNIX_EPOCH + Duration::from_micros(1234567)).unwrap();
        assert_eq!(stamp, 1234);
        assert_eq!(id, format!("sh-1234-{}.e", "a".repeat(63)));
    }

    #[test]
    fn audit_propagates_disappearance_between_metadata_and_read() {
        let tmp = Temp::new();
        let site = tmp.0.join("site");
        fs::create_dir(&site).unwrap();
        let path = site.join("index.html");
        fs::write(&path, "<h1>Before</h1>").unwrap();
        let files = HashSet::from([PathBuf::from("index.html")]);
        let result = audit::verify_with_reader(&tmp.0, "offline", &files, |file, limit| {
            assert_eq!(file, path);
            fs::remove_file(file)?;
            audit::bounded(file, limit)
        });
        assert_eq!(result.err().unwrap().kind(), io::ErrorKind::NotFound);
        assert!(!site.join("site.zip").exists());
    }
}
