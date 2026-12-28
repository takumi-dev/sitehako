// Deterministic CLI test double. No socket access or external requests.
use std::{env, fs, thread, time::Duration};
fn main() {
    let args = env::args().skip(1).collect::<Vec<_>>();
    assert!(args.contains(&"--config-file=config.txt".to_string()));
    let has = |flag: &str| args.iter().any(|arg| arg == flag);
    let path = args.iter().find_map(|s| s.strip_prefix("--url=")).unwrap();
    if has("--disable-all-assets") {
        assert!(!has("--single-page"));
        assert!(!has("--allowed-domain-for-external-files=*"));
        if path.ends_with("/one") {
            fs::write(
                "discovery.json",
                r#"{"results":[{"url":"https://example.org/one","type":1,"status":"200"}]}"#,
            )
            .unwrap();
            return;
        }
        if path.ends_with("/bad-report") {
            fs::write("discovery.json", "{").unwrap();
            return;
        }
        if path.ends_with("/no-pages") {
            fs::write("discovery.json", r#"{"results":[]}"#).unwrap();
            return;
        }
        if path.ends_with("/live") {
            assert!(has("--max-visited-urls=2"));
            println!("1/2     | /live | 200 | HTML");
            thread::sleep(Duration::from_millis(350));
        }
        let pages = format!(
            r#"{{"results":[
            {{"url":"{path}","type":1,"status":"200"}},
            {{"url":"https://example.org/picture","type":4,"status":"200"}},
            {{"url":"https://example.org/next","type":1,"status":200}},
            {{"url":"https://example.org/third","type":1,"status":"200"}}
        ]}}"#
        );
        fs::write("discovery.json", pages).unwrap();
        return;
    }
    assert!(has("--single-page"));
    assert!(!has("--max-visited-urls=1") && !has("--max-visited-urls=2"));
    if path.ends_with("/live") || path.ends_with("/one") {
        let one = path.ends_with("/one");
        assert_eq!(has("--url-list=pages.txt"), !one);
        if !one {
            assert_eq!(
                fs::read_to_string("pages.txt").unwrap(),
                "https://example.org/next"
            );
            println!("1/5     | /live | 200 | HTML");
            thread::sleep(Duration::from_millis(350));
            println!("4/7     | /picture | 200 | Image");
            thread::sleep(Duration::from_millis(350));
            fs::write("site/next.html", "next").unwrap();
        }
        fs::write("site/index.html", "<img src='x.jpg'><img src='y.png'>").unwrap();
        fs::write(
            if one {
                "site/x.jpg"
            } else {
                "site/x.d41d8cd98f.jpg"
            },
            "image1",
        )
        .unwrap();
        fs::write("site/y.png", "image2").unwrap();
        fs::write("site/style.css", "body{}").unwrap();
        fs::write("site/script.js", "void 0").unwrap();
        if !one {
            thread::sleep(Duration::from_millis(280));
        }
        fs::write("report.json", r#"{"results":[{"status":"200"}]}"#).unwrap();
        return;
    }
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
