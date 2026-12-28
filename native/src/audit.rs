//! Verify exports without following links on disk or making network requests.
use dom_query::Document;
use percent_encoding::percent_decode_str;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};
use url::Url;

const PAGE_LIMIT: u64 = 4 * 1024 * 1024;
const REPORT_LIMIT: u64 = 32 * 1024 * 1024;

fn online_player(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default();
    matches!(url.scheme(), "https" | "http")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && match host {
            "youtube.com"
            | "www.youtube.com"
            | "youtube-nocookie.com"
            | "www.youtube-nocookie.com" => url.path().starts_with("/embed/"),
            "player.vimeo.com" => url.path().starts_with("/video/"),
            _ => false,
        }
}

pub(super) fn metadata(path: &Path) -> io::Result<fs::Metadata> {
    let meta = path.symlink_metadata()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    if meta.is_symlink() || !(meta.is_file() || meta.is_dir()) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(meta)
}

pub(super) fn bounded(path: &Path, limit: u64) -> io::Result<String> {
    let m = metadata(path)?;
    if !m.is_file() || m.len() > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    read_limited(fs::File::open(path)?, limit)
}

pub(super) fn read_limited(reader: impl Read, limit: u64) -> io::Result<String> {
    let mut text = String::new();
    reader
        .take(limit.saturating_add(1))
        .read_to_string(&mut text)?;
    if text.len() as u64 > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(text)
}

#[derive(Default)]
pub(super) struct Audit {
    pub pages: u64,
    pub visited: usize,
    pub remote_images: bool,
    pub entry: Option<PathBuf>,
    empty: u64,
    missing: u64,
    http: u64,
    unchecked: u64,
    examples: Vec<String>,
    image_aliases: HashSet<(PathBuf, PathBuf)>,
}
impl Audit {
    fn example(&mut self, path: &Path) {
        if self.examples.len() < 12 && !self.examples.iter().any(|s| Path::new(s) == path) {
            self.examples
                .push(path.to_string_lossy().chars().take(240).collect());
        }
    }
    pub fn state(&self) -> &'static str {
        if self.pages == 0 {
            "empty"
        } else if self.empty + self.missing + self.http + self.unchecked > 0 {
            "partial"
        } else {
            "done"
        }
    }
    pub fn summary(&self) -> Value {
        json!({"pages":self.pages, "empty":self.empty, "missing":self.missing, "http":self.http,
            "unchecked":self.unchecked, "examples":self.examples})
    }
    // SiteOne 2.5.1 docs/JSON-OUTPUT.md. Never save remote URLs in this summary.
    fn report(&mut self, dir: &Path) {
        let Ok(raw) = bounded(&dir.join("report.json"), REPORT_LIMIT) else {
            self.unchecked += 1;
            return;
        };
        let Ok(data) = serde_json::from_str::<Value>(&raw) else {
            self.unchecked += 1;
            return;
        };
        let Some(rows) = data["results"].as_array().filter(|a| !a.is_empty()) else {
            self.unchecked += 1;
            return;
        };
        self.visited = rows.len();
        for row in rows {
            let code = row["status"]
                .as_u64()
                .or_else(|| row["status"].as_str()?.parse().ok());
            match code {
                Some(200..=399) => (),
                Some(_) => self.http += 1,
                None => self.unchecked += 1,
            }
        }
    }
    // SiteOne 2.5.1 gives an empty query a filename suffix for absolute
    // URLs, but omits it on relative image references. Preserve both spellings
    // only when a missing img points at a known sibling in the new export.
    fn image_alias(&mut self, path: &Path, files: &HashSet<PathBuf>) {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if !super::image_extension(&ext.to_ascii_lowercase()) {
            return;
        }
        let stem = path.file_stem().unwrap().to_string_lossy();
        let other = match stem.strip_suffix(".d41d8cd98f") {
            Some(base) => format!("{base}.{ext}"),
            None => format!("{stem}.d41d8cd98f.{ext}"),
        };
        if let Some(source) = files.get(&path.with_file_name(other)) {
            self.image_aliases.insert((source.clone(), path.to_owned()));
        }
    }

    pub fn restore_images(&self, site: &Path) -> bool {
        let mut changed = false;
        for (src, dest) in &self.image_aliases {
            let path = site.join(src);
            if let Ok(meta) = metadata(&path) {
                if meta.is_file() && meta.len() > 0 {
                    changed |= fs::File::open(path)
                        .and_then(|file| super::copy_exclusive(file, &site.join(dest), meta.len()))
                        .is_ok();
                }
            }
        }
        changed
    }

    fn references(
        &mut self,
        doc: &Document,
        relative: &Path,
        files: &HashSet<PathBuf>,
        migration: bool,
    ) {
        // Resolve against a synthetic origin, then look up in the scanned set only.
        let mut base = Url::parse("https://local.invalid/").unwrap();
        for part in relative {
            base.path_segments_mut()
                .unwrap()
                .push(&part.to_string_lossy());
        }
        if let Some(href) = doc.select("base[href]").attr("href") {
            match base.join(&href) {
                Ok(url) if url.origin() == base.origin() => base = url,
                _ => {
                    self.unchecked += 1;
                    self.example(relative);
                    return;
                }
            }
        }
        for (selector, key, asset) in [
            ("a[href],area[href]", "href", false),
            ("link[rel~='stylesheet'][href]", "href", true),
            (
                "img[src],script[src],iframe[src],audio[src],video[src],source[src]",
                "src",
                true,
            ),
        ] {
            for node in &doc.select(selector) {
                let value = node.attr(key).unwrap_or_default();
                let v = value.trim();
                if v.is_empty() || v.starts_with('#') {
                    continue;
                }
                let Ok(target) = base.join(v) else {
                    self.unchecked += 1;
                    continue;
                };
                if target.origin() != base.origin() {
                    if node.is("iframe") && online_player(&target) {
                        continue;
                    }
                    if node.is("img") && matches!(target.scheme(), "https" | "http") {
                        self.remote_images = true;
                    }
                    if target.scheme() == "file"
                        || (!migration && matches!(target.scheme(), "https" | "http") && asset)
                    {
                        self.unchecked += 1;
                        self.example(relative);
                    }
                    continue;
                }
                let Ok(decoded) = percent_decode_str(target.path()).decode_utf8() else {
                    self.unchecked += 1;
                    continue;
                };
                let path = Path::new(decoded.trim_start_matches('/'));
                let found = files.contains(path)
                    || files.contains(&path.join("index.html"))
                    || files.contains(&path.join("index.htm"));
                if !found
                    && node.is("img")
                    && target.query().is_none_or(str::is_empty)
                    && (migration || !v.starts_with('/'))
                {
                    self.image_alias(path, files);
                }
                if !found || (!migration && v.starts_with('/')) {
                    self.missing += 1;
                    self.example(relative);
                }
            }
        }
    }
}

// SiteOne creates a sibling .html shortcut for directories containing index.html.
// Recognize only this bounded, downward-only shape. Each target is independently
// inspected by verify, so a shortcut cannot make a broken or empty export pass.
fn shortcut(relative: &Path, html: &str) -> Option<PathBuf> {
    let stem = relative.file_stem()?.to_str()?;
    if stem.is_empty()
        || matches!(stem, "." | "..")
        || stem.contains(['?', '#', '%', '&', '"', '\\', ':'])
    {
        return None;
    }
    let expected =
        format!(r#"<!DOCTYPE html><meta http-equiv="refresh" content="0;url={stem}/index.html">"#);
    (html.trim() == expected).then(|| relative.with_file_name(stem).join("index.html"))
}

pub(super) fn verify(dir: &Path, mode: &str, files: &HashSet<PathBuf>) -> io::Result<Audit> {
    verify_with_reader(dir, mode, files, bounded)
}

pub(super) fn verify_with_reader(
    dir: &Path,
    mode: &str,
    files: &HashSet<PathBuf>,
    read_page: impl Fn(&Path, u64) -> io::Result<String>,
) -> io::Result<Audit> {
    let mut out = Audit::default();
    let root = dir.join("site");
    let md = mode == "md";
    for relative in files {
        let path = root.join(relative);
        let ext = relative
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let page = if md {
            ext == "md"
        } else {
            matches!(ext.as_str(), "html" | "htm")
        };
        let len = metadata(&path)?.len();
        if len == 0 {
            out.empty += 1;
            out.example(relative);
            continue;
        }
        if !page {
            continue;
        }
        if len > PAGE_LIMIT {
            out.unchecked += 1;
            out.example(relative);
            continue;
        }
        let text = match read_page(&path, PAGE_LIMIT) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::InvalidData => {
                out.unchecked += 1;
                out.example(relative);
                continue;
            }
            Err(e) => return Err(e),
        };
        if text.trim_start_matches('\u{feff}').trim().is_empty() || text.contains('\0') {
            out.empty += 1;
            out.example(relative);
            continue;
        }
        if !md {
            if let Some(target) = shortcut(relative, &text) {
                if !files.contains(&target) {
                    out.missing += 1;
                    out.example(relative);
                }
                continue;
            }
            let doc = Document::from(text.as_str());
            if doc.select("meta[http-equiv]").iter().any(|m| {
                m.attr("http-equiv")
                    .is_some_and(|s| s.trim().eq_ignore_ascii_case("refresh"))
            }) {
                out.unchecked += 1;
                out.example(relative);
            }
            out.references(&doc, relative, files, mode == "migrate");
            doc.select("script,style,template").remove();
            let body = doc.select("body");
            if body.text().trim().is_empty()
                && doc
                    .select("img,svg,video,audio,iframe,canvas,object,embed,picture")
                    .is_empty()
            {
                out.empty += 1;
                out.example(relative);
                continue;
            }
        }
        out.pages += 1;
        let rank = |p: &Path| {
            (
                p != root.join("index.html"),
                p.components().count(),
                p.to_path_buf(),
            )
        };
        if out.entry.as_ref().is_none_or(|old| rank(&path) < rank(old)) {
            out.entry = Some(path)
        }
    }
    out.report(dir);
    Ok(out)
}
