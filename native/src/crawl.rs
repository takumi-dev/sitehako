//! SiteOne 2.5.1 counts every queued URL, including assets. Discover HTML
//! first, then seed only those pages and allow their dependent resources.
use super::{audit, host, write_new};
use serde_json::Value;
use std::{
    collections::HashSet,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
    process::{Child, Command},
};
use url::Url;

#[derive(Debug, PartialEq)]
pub(super) struct Plan {
    start: String,
    pub discovery: Vec<String>,
    pub export: Vec<String>,
    pub limit: usize,
}

// SiteOne applies ignore rules both when queuing URLs and when rewriting HTML.
// Otherwise an external iframe src can become a non-existent local JPEG.
const PLAYER: &str = r"(?:(?:www\.)?youtube(?:-nocookie)?\.com/embed/|player\.vimeo\.com/video/)";

pub(super) fn flags(input: &[String]) -> Result<Plan, String> {
    let [url, mode, limit, depth, assets, remove, images] = input else {
        return Err("args".into());
    };
    host(url)?;
    let limit = limit.parse::<usize>().map_err(|_| "args")?;
    let levels = depth.parse::<usize>().map_err(|_| "args")?;
    if !(1..=10000).contains(&limit)
        || levels > 10
        || [assets, remove, images]
            .iter()
            .any(|s| !matches!(s.as_str(), "0" | "1"))
    {
        return Err("args".into());
    }
    let mut export = vec![
        "--workers=2".into(),
        "--max-reqs-per-sec=3".into(),
        "--config-file=config.txt".into(),
        "--no-color".into(),
        "--no-cache".into(),
        "--output=text".into(),
        "--output-html-report=".into(),
    ];
    let mut discovery = vec![];
    if levels > 0 && limit > 1 {
        discovery.push(format!("--url={url}"));
        discovery.extend(export.clone());
        discovery.extend([
            "--disable-all-assets".into(),
            format!("--max-visited-urls={limit}"),
            format!("--max-queue-length={limit}"),
            "--output-text-file=".into(),
            "--output-json-file=discovery.json".into(),
        ]);
        if levels < 10 {
            discovery.push(format!("--max-depth={levels}"));
        }
    } else {
        export.push(format!("--url={url}"));
    }
    // SiteOne treats zero as an empty queue. Lift its default 10k URL
    // and 9k pending limits independently of the user's page count.
    export.extend([
        "--single-page".into(),
        "--max-visited-urls=2147483647".into(),
        "--max-queue-length=2147483647".into(),
        "--output-text-file=run.txt".into(),
        "--output-json-file=report.json".into(),
    ]);
    if assets == "1" {
        export.push("--allowed-domain-for-external-files=*".into())
    }
    if images == "0" {
        export.push("--disable-images".into())
    }
    match mode.as_str() {
        "offline" | "migrate" => {
            export.push("--offline-export-dir=site".into());
            export.push(format!("--ignore-regex=(?i)^(?:https?:)?//{PLAYER}"));
            // A protocol-relative source would inherit file: in a local preview.
            export.push(format!(r#"--replace-content=~(\b(?:data-)?src\s*=\s*["']?)(?://|http://)({PLAYER})~i -> ${{1}}https://$2"#));
            export.push(format!("--offline-export-remove-unwanted-code={remove}"));
            if mode == "migrate" {
                export.push("--offline-export-preserve-url-structure".into())
            }
        }
        "md" => export.push("--markdown-export-dir=site".into()),
        _ => return Err("args".into()),
    }
    Ok(Plan {
        start: url.clone(),
        discovery,
        export,
        limit,
    })
}

fn site(host: &str) -> &str {
    host.strip_prefix("www.").unwrap_or(host)
}

// URL-list seeds bypass normal discovery filters in SiteOne. Only replay
// successful HTML responses from this job, never arbitrary report URLs.
fn pages(start: &str, data: &Value, limit: usize) -> io::Result<Vec<String>> {
    let invalid = io::ErrorKind::InvalidData;
    let base = Url::parse(start).map_err(|_| invalid)?;
    let domain = site(base.host_str().ok_or(invalid)?);
    let mut seen = HashSet::new();
    let mut pages = vec![];
    for row in data["results"].as_array().ok_or(invalid)? {
        let code = row["status"]
            .as_u64()
            .or_else(|| row["status"].as_str()?.parse().ok());
        if row["type"] != 1 || !matches!(code, Some(200..=299)) {
            continue;
        }
        let raw = row["url"].as_str().ok_or(invalid)?;
        if raw.contains(|c: char| c.is_control() || c == '\\') {
            return Err(invalid.into());
        }
        let mut url = Url::parse(raw).map_err(|_| invalid)?;
        if !matches!(url.scheme(), "http" | "https")
            || site(url.host_str().unwrap_or("")) != domain
            || url.port() != base.port()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            continue;
        }
        url.set_fragment(None);
        if seen.insert(url.clone()) {
            pages.push(url.to_string());
            if pages.len() == limit {
                break;
            }
        }
    }
    Ok(pages)
}

pub(super) fn seed(dir: &Path, plan: &mut Plan) -> io::Result<usize> {
    let raw = audit::bounded(&dir.join("discovery.json"), 64 * 1024 * 1024)?;
    let data = serde_json::from_str(&raw)?;
    let selected = pages(&plan.start, &data, plan.limit)?;
    if let Some((first, rest)) = selected.split_first() {
        plan.export.push(format!("--url={first}"));
        if !rest.is_empty() {
            write_new(&dir.join("pages.txt"), &rest.join("\n"))?;
            plan.export.push("--url-list=pages.txt".into());
        }
    }
    Ok(selected.len())
}

pub(super) fn launch(
    mut cmd: Command,
    dir: &Path,
    args: &[String],
    name: &str,
) -> io::Result<(Child, File)> {
    let path = dir.join(name);
    let log = File::create_new(&path)?;
    let reader = File::open(path)?;
    let child = cmd
        .current_dir(dir)
        .args(args)
        .stderr(log.try_clone()?)
        .stdout(log)
        .spawn()?;
    Ok((child, reader))
}

// Read independently of the writer. Never forward the raw CLI stream to a webview.
fn tail(log: &mut File, limit: u64) -> io::Result<String> {
    let end = log.metadata()?.len();
    log.seek(SeekFrom::Start(end.saturating_sub(limit)))?;
    let mut bytes = Vec::new();
    log.take(limit).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn counters(prefix: &str) -> Option<(usize, usize)> {
    let (done, total) = prefix.trim().split_once('/')?;
    let done = done.parse::<usize>().ok()?;
    let total = total.parse::<usize>().ok()?;
    (done > 0 && done <= total).then_some((done, total))
}

pub(super) fn progress(log: &mut File) -> io::Result<Option<(usize, usize)>> {
    Ok(tail(log, 64 * 1024)?
        .rsplit(['\r', '\n'])
        .find_map(|line| counters(line.split_once('|')?.0)))
}

fn measurement<'a>(field: Option<&'a str>, units: &[&str]) -> &'a str {
    let Some(value) = field else { return "" };
    let Some((number, unit)) = value.split_once(' ') else {
        return "";
    };
    if number.len() <= 12
        && number.parse::<f64>().is_ok_and(f64::is_finite)
        && units.contains(&unit)
    {
        value
    } else {
        ""
    }
}

fn request_row(line: &str, phase: &str) -> Option<Value> {
    let mut fields = line.split('|').map(str::trim);
    let (done, total) = counters(fields.next()?)?;
    let path = fields.next()?.split(['?', '#']).next()?.trim_end();
    let status = fields.next()?.split(':').next()?.parse::<i16>().ok()?;
    if !(-99..=0).contains(&status) && !(100..=599).contains(&status) {
        return None;
    }
    let kind = match fields.next()? {
        k @ ("HTML" | "Image" | "CSS" | "JS" | "Font" | "Video" | "Audio" | "Document"
        | "Redirect" | "JSON" | "XML") => k,
        _ => "Other",
    };
    // Show only a short basename, never credentials, directory names or query strings.
    let name = match path.rsplit_once('/') {
        Some((_, "")) => "/",
        Some((_, file))
            if file.len() <= 80
                && file
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) =>
        {
            file
        }
        _ => "…",
    };
    let time = measurement(fields.next(), &["ms", "s", "min"]);
    let size = measurement(fields.next(), &["B", "kB", "KB", "MB", "GB"]);
    Some(
        serde_json::json!({ "phase":phase, "done":done, "total":total, "name":name,
        "status":status, "kind":kind, "time":time, "size":size }),
    )
}

pub(super) fn logs(dir: &Path) -> io::Result<Value> {
    let mut rows = Vec::new();
    for (file, phase) in [("engine.log", "fetch"), ("discovery.log", "discover")] {
        let path = dir.join(file);
        match audit::metadata(&path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
            Ok(m) if !m.is_file() => return Err(io::ErrorKind::InvalidData.into()),
            _ => (),
        }
        let text = tail(&mut File::open(path)?, 256 * 1024)?;
        rows.extend(
            text.rsplit(['\r', '\n'])
                .filter_map(|line| request_row(line, phase))
                .take(300 - rows.len()),
        );
    }
    Ok(Value::Array(rows))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn page_seeds_ignore_assets_duplicates_errors_and_unrelated_origins() {
        let mut rows = vec![];
        for kind in 2..=12 {
            rows.push(json!({"url":"https://example.org/asset", "type":kind, "status":"200"}));
        }
        rows.push(json!({"url":"https://example.org/not-found", "type":1, "status":"404"}));
        for url in [
            "https://example.org/#section",
            "https://example.org/",
            "file:///path",
            "https://example.org:8888/",
            "https://unrelated.example.org/",
            "https://user@example.org/",
            "https://:pass@example.org/",
            "https://www.example.org/post?p=2#title",
            "https://example.org/beyond-limit",
        ] {
            rows.push(json!({"url":url,"type":1,"status":200}));
        }
        let selected = pages("https://example.org/", &json!({"results":rows}), 2).unwrap();
        assert_eq!(
            selected,
            ["https://example.org/", "https://www.example.org/post?p=2"]
        );
        for url in ["https://example.org/\nhttps://example.com/", "relative"] {
            let bad = json!({"results":[{"url":url, "type":1,"status":200}]});
            assert!(pages("https://example.org/", &bad, 2).is_err());
        }
    }

    #[test]
    fn progress_only_reads_valid_numeric_counters_from_recent_output() {
        let path = std::env::temp_dir().join(format!("sitehako-log-{}", std::process::id()));
        let mut file = File::options()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        use std::io::Write;
        file.write_all(&[0xff; 70000]).unwrap();
        file.write_all(b"\r1/3  | /abc | 200\r\n2/5    | /b | 200\r\n3/2 | invalid\n4/7  ")
            .unwrap();
        assert_eq!(progress(&mut file).unwrap(), Some((2, 5)));
        file.write_all(b" | /asset | 200\n").unwrap();
        assert_eq!(progress(&mut file).unwrap(), Some((4, 7)));
        drop(file);
        std::fs::remove_file(path).unwrap();
    }
}
