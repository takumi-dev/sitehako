# SiteHako — Save entire websites for offline browsing and static migration

[日本語](README.ja.md) · [SiteOne Crawler](https://github.com/janreges/siteone-crawler) · [MIT](LICENSE)

A desktop front end for site owners, developers and archivists. Paste a starting URL, choose a format and save to a new folder. SiteOne Crawler follows links and exports the content. SiteHako manages the job, keeps the report separate and creates a ZIP of the exported files.

**[Get SiteHako for Windows on Microsoft Store](https://apps.microsoft.com/detail/9N0W0J99BQ7H)** · [Privacy](PRIVACY.md) · [Additional notices for 1.0.2.0](packaging/windows/store/notices-1.0.2.0.txt)

The Store build uses a native Windows folder picker, checks each ZIP entry against the original file and supports per-monitor DPI scaling. Store installations receive updates through Microsoft Store. Portable ZIP installations must be updated manually.

**[Latest Mac release](https://github.com/takumi-dev/sitehako/releases/latest)** · [Download the command demo](https://github.com/takumi-dev/sitehako/releases/download/v0.1.0/SiteHako-0.1.0-demo.html)

Both desktop ZIPs include SiteOne Crawler 2.5.1. Extract the entire ZIP before opening the app.

| Platform | File | Start here |
| --- | --- | --- |
| Windows x64 | [Windows ZIP v0.1.0](https://github.com/takumi-dev/sitehako/releases/download/v0.1.0/SiteHako-0.1.0-windows-x64.zip) | Open SiteHako.exe. Requires WebView2 and the Visual C++ v14 x64 runtime. The app is unsigned. |
| macOS on Apple silicon | [macOS ZIP](https://github.com/takumi-dev/sitehako/releases/latest) | Open SiteHako.app. This build is ad hoc signed and has not been notarized by Apple. |

Your OS may block these builds. Keep system protections enabled. If necessary, use the build instructions below. The release includes SHA256SUMS for checking downloads. The HTML demo generates a command locally and does not download a website.

| Task | Mode | Result |
| --- | --- | --- |
| Read a documentation site during travel | Offline browsing | Local HTML with rewritten links and downloaded assets |
| Move public pages to a static host | Site migration | Export preserving URL structure where possible, such as /guide/ → guide/index.html |
| Reuse the text of an article | Markdown | Markdown files instead of HTML |

## First save

1. If you downloaded a desktop ZIP above, open the extracted app. For a source build without a bundled engine, install [SiteOne Crawler](https://github.com/janreges/siteone-crawler/releases) for your OS and architecture. The CLI options target version 2.5.1. Use a trusted binary on PATH or set SITEHAKO_ENGINE to its absolute path.
2. Enter the URL of a public HTTP(S) site you control. Under Options, choose **This page only** for a quick check, then expand the depth.
3. Select the parent directory and start saving. A new sh-… folder contains the site/ export and separate local logs. The default parent is Downloads/SiteHako. Choose the same parent to view past jobs after a restart.
4. Choose **Show saved files** to open the exported pages and assets directly.
5. Choose **Export ZIP** to package the contents of site/. A confirmation shows the saved path on the same screen. Use **Show ZIP in folder** in the confirmation or in **Saved sites** to select site.zip in Finder or File Explorer. An existing archive is never overwritten.

**Detailed log** shows up to 300 recent requests, newest first. It refreshes during a save and remains available afterward. Select **Errors only** to find timeouts and HTTP errors. The viewer reads the last 256 KiB of each log and omits query strings. The original logs remain on disk.

Embedded YouTube (including privacy-enhanced mode) and Vimeo players stay online and require internet access. Opening a local HTML file may cause YouTube error 153 when the browser sends no referrer. Check playback on the target host after migration.

## Build and run

Use Node.js 24 or 26, npm, a current stable Rust toolchain and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform. On Windows use the MSVC toolchain, WebView2, and PowerShell 7 for packaging and testing. On macOS use Xcode and its command-line tools.

~~~sh
npm ci
npm test
npm run desktop
~~~

- **macOS local preview** — Run npm run mac to build build/mac/SiteHako.app with Swift, WebKit and the Rust process. A signed, verified engine can be included at build time. This local ad-hoc build is not a notarized release.
- **Browser demo** — Run npm run demo and open dist/standalone.html. The demo generates a POSIX shell command without running it. Use a fresh directory with SiteOne installed. Multi-page commands also require Node.js.
- **Local development** — Run npm run dev and open the private loopback URL printed by the server. Keep the URL private. The developer bridge can start a local process and access the selected directory. Stop it with Ctrl+C.
- **Integration** — npm test runs Rust tests and a separate process fixture. With SiteOne available, it also hosts a two-page loopback fixture for all three modes. Set REQUIRE_ENGINE=1 to treat a missing engine as a failure.

### Verify the macOS preview

To check the GitHub download on your Mac, put the macOS ZIP and [SHA256SUMS](https://github.com/takumi-dev/sitehako/releases/latest) in the same directory. From that directory, run the following before extracting the app. Stop if the check fails. This checks the file against the release digest. It does not verify the publisher or provide Apple notarization.

~~~sh
grep -E '  SiteHako-[0-9]+\.[0-9]+\.[0-9]+-macOS-arm64\.zip$' SHA256SUMS | shasum -a 256 -c -
~~~

On Apple silicon, after installing dependencies, run `bash scripts/verify-mac.sh` with SiteOne on PATH or its 2.5.1 Homebrew archive in the cache. The script checks the cached archive digest before extraction, verifies the executable signature, runs all three export modes against a local fixture and builds the app with the tested engine. A failed verification stops the build.

### Windows x64 verification

Run the following in PowerShell 7 on a Windows desktop with WebView2 and the build prerequisites listed above. Stop if any command fails.

~~~powershell
npm ci
npm run build
./scripts/windows-engine.ps1
$env:REQUIRE_ENGINE = '1'
npm test
node scripts/build-release.mjs --tauri
./scripts/windows-package.ps1
~~~

The first script verifies the upstream SiteOne archive against its release SHA-256. The second extracts the portable ZIP into a fresh directory and checks webview startup, native IPC and engine discovery. A successful run produces an unsigned portable ZIP at `build/SiteHako-windows-x64.zip`. Extract the whole directory before launching the app. Use PowerShell 7 Expand-Archive for site ZIPs with non-ASCII paths. Some Windows tar.exe versions cannot decode them.

## Options and limits

The page limit ranges from 1 to 10,000 and defaults to 1,000. Images, scripts, stylesheets and fonts have no effect on that limit. A single page can still request many assets. SiteHako uses two workers and up to three requests per second. Depth can be single-page, 1–5 levels or unlimited within the page budget. Automatic script cleanup starts enabled for offline viewing and disabled for migration. Check analytics and embeds individually before publishing.

Only archive content you are entitled to copy. The starting URL cannot contain credentials, query strings or fragments. Discovered URLs, reports and logs can contain sensitive data. Inspect exports before sharing. Processing happens on your computer. Opening an exported page may still execute scripts or contact remote hosts.

**Saved** and **Partially saved** both support immediate ZIP export, including older saves with broken links, missing reports or request errors. The archive contains the files in `site/`. Logs and reports stay outside it. SiteOne directory shortcuts do not count as content pages. macOS checks archive integrity. On Windows, current builds compare the file list, sizes and decompressed bytes with the source. The older portable v0.1.0 build uses PowerShell and SHA-256.

For multi-page saves SiteHako first discovers pages with assets disabled, then fetches the selected HTML pages and their resources. This usually requests each page twice. Redirects and errors can reduce the final page count. A limit of one or **This page only** skips discovery.

Progress shows elapsed time and processed requests out of those currently known for each phase. Counts restart between phases and the total can grow as more assets appear. Final counts reflect exported files. The image count covers nonempty files with recognized image extensions.

**Fetch assets from other domains** is on by default and includes CDN images and external scripts. Turn it off in Options before saving if you do not have permission to download those assets. JavaScript-generated images may be unavailable offline. Test key pages offline and keep an independent backup before migration.

Counts refer to files already written, not a predicted total. Limits, redirects, robots rules, browser-only rendering and unlinked resources can leave gaps. Login, forms, databases and server code are not reproduced. Interrupted jobs keep partial files. Check discovery.log or engine.log when a job fails.

## Prepare a Windows update from macOS or Windows

With Python 3.9+ and a current GitHub CLI signed in as a maintainer, run this from a clean, pushed `main` checkout. Use the MSIX last submitted to Partner Center, not the portable ZIP or the preview package.

~~~sh
python3 scripts/store-update.py path/to/previous.msix
~~~

The command increments the third version component and sends the three public manifest identity fields and version to GitHub Actions. Windows CI rebuilds the binaries and notices, tests the package and retains the unsigned MSIX as a workflow artifact for seven days. **Artifacts in a public repository are downloadable by signed-in readers.** The tool verifies the download against the job commit, digest and package identity. Review `build/store/<version>/SiteHako-store-x64.msix` before submitting it to the existing product in Partner Center. No Store credentials are needed by CI. No automatic submission occurs.

Use `--check` for offline validation, `--version 1.1.0.0` to specify a higher version or `--resume RUN_ID` to collect the same build after an interruption. Supply the same previous package and any version override when resuming.

Add `--mac-archive` to also create an ad hoc Apple silicon ZIP in the same workflow. Download the Mac artifact separately from the run page. Neither package is published automatically.

### Local Microsoft Store preparation

[Privacy policy](PRIVACY.md) · [Store listing and certification notes](packaging/windows/store/listing.md) · [Checklist in Japanese](packaging/windows/store/README.ja.md)

For historical v0.1.0 testing only, run `python3 scripts/store-kit.py <path-to-Windows-ZIP>` with Python 3.9+. Only the pinned v0.1.0 ZIP is accepted. Extract `build/store/SiteHako-0.1.0-StoreKit.zip` on Windows and run `./prepare.ps1` for a preview, or `./prepare.ps1 -Store` with the three public manifest values. The kit requires the Windows SDK, WebView2 and the x64 Visual C++ v14 runtime for the unpacked checks. A manual Desktop checks workflow run tests the kit with synthetic identifiers. No upload or submission occurs.

For the current Store build, install the Windows SDK and run `./scripts/windows-msix.ps1` after the Windows build. It uses a preview identity, packs and unpacks an unsigned MSIX with MakeAppx, compares the payload hashes and launches the unpacked executable. This does not install or submit the package. Installed-app testing and certification are separate steps.

For a submission candidate, supply `STORE_IDENTITY`, `STORE_PUBLISHER` and `STORE_PUBLISHER_DISPLAY_NAME` from [Partner Center product identity](https://learn.microsoft.com/windows/apps/publish/view-app-identity-details) as build environment variables. Set `STORE_VERSION` to a four-part version with a nonzero major and a zero revision. Run `./scripts/windows-msix.ps1 -Store`. The desktop application declares `runFullTrust` to run the packaged crawler and write to a user-selected folder.

## Additional checks

- `npm run test:browser` exercises the standalone demo and a simulated native bridge in Chrome.
- `SITEHAKO_STRESS=1 npm test` verifies up to 10,000 local HTML files without crawling a remote host.
- For a desktop smoke test, run `node scripts/qa-site.mjs` on the same computer as SiteHako. Use the printed loopback addresses for a two-page site with a graphic and CSS, a missing link, and a 15-second response for cancellation. Stop with Ctrl+C. The server shuts down after 30 minutes.
- `npm run coverage` uses Bash, Python 3 and matching LLVM tools (set `LLVM_BIN` if needed) to measure Rust core lines, excluding test modules. On macOS the minimum is 97% of core lines. The subsequent `npm run coverage:api` checks all lines of `ui/api.ts` with Node.js. These reports exclude React views, native webview hosts and platform code compiled only on other systems.
- `bash scripts/icons.sh` regenerates the packaged icons from the SVG master using librsvg and ImageMagick.

## Source and licensing

- ui/ contains the bilingual React interface. native/ implements the CLI adapter, history, preview selection and ZIP export.
- src-tauri/ contains the cross-platform host. scripts/Mac.swift is the alternate macOS preview host.
- The application's code is MIT licensed. See [third-party notices](notices/) for React, React DOM, Scheduler and SiteOne Crawler. Check all transitive and bundled software notices before redistributing a binary.
