// Deterministic CLI test double. No socket access or external requests.
use std::{env, fs, thread, time::Duration};
fn main() {
    let args = env::args().skip(1).collect::<Vec<_>>();
    assert!(args.contains(&"--config-file=config.txt".to_string()));
    let path = &args[0];
    if path.ends_with("/slow") {
        thread::sleep(Duration::from_secs(20));
        return;
    }
    if path.ends_with("/fail") {
        std::process::exit(4)
    }
    if path.ends_with("/empty") {
        return;
    }
    let md = args.contains(&"--markdown-export-dir=site".to_string());
    fs::create_dir_all("site/記事").unwrap();
    let ext = if md { "md" } else { "html" };
    fs::write(format!("site/index.{ext}"), "test").unwrap();
    fs::write(format!("site/記事/1.{ext}"), "fixture").unwrap();
    fs::write("site/test.css", "body{}").unwrap();
    fs::write("report.json", "{}").unwrap();
}
