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
    if path.ends_with("/zero") || path.ends_with("/blank") || path.ends_with("/shell") {
        let body = if path.ends_with("/blank") {
            "\u{feff}  \n\t"
        } else if path.ends_with("/shell") {
            "<html><head><title>Loading</title></head><body><script>void 0</script></body></html>"
        } else {
            ""
        };
        fs::write(
            if path.ends_with("/blank") {
                "site/index.md"
            } else {
                "site/index.html"
            },
            body,
        )
        .unwrap();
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
    if path.ends_with("/broken") {
        fs::write(
            "site/index.html",
            "<h1>Docs</h1><img src='saved.PNG'><img src='lost.png'><img src='https://cdn.example.org/image.png'><a href='missing.html'>link</a>",
        )
        .unwrap();
        fs::write("site/saved.PNG", [0, 255, 128]).unwrap();
        fs::write("site/zero.css", "").unwrap();
        fs::write(
            "report.json",
            r#"{"results":[{"status":404},{"status":"500"},{"status":"200"}]}"#,
        )
        .unwrap();
        return;
    }
    fs::write("report.json", r#"{"results":[{"status":"200"}]}"#).unwrap();
}
