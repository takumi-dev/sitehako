# SiteHako · Microsoft Store

## 日本語（ja-JP）

### 短い説明

Webサイトをページや画像ごとパソコンに保存。オフライン閲覧、移管用のZIP作成、Markdownへの変換ができます。

### 説明

管理しているサイトをリニューアルする前に、今のページを手元に残しておきたい。ネットがつながらない場所でも資料を読みたい。SiteHakoは、URLと保存先を指定して、リンク先のページや画像をまとめて保存できるデスクトップアプリです。

「オフライン閲覧」で保存したページはブラウザーで開けます。「サイト移管」では元のURL構造をできるだけ保った静的ファイルを作成します。「Markdown」は記事をテキストで整理したいときに便利です。保存後は「保存済み」からファイルを開いたり、ZIPにまとめたりできます。

取得にはインターネット接続が必要です。保存の許可があるサイトと素材に限ってご利用ください。外部ドメインの素材は初期設定で取得対象です。動画の埋め込みなどは閲覧時にも通信が必要です。動的な表示、ログイン、フォーム送信、サーバー側のデータは完全には再現できません。移管前には必ず保存内容をご確認ください。

### 機能

- HTMLと画像をまとめて保存し、ブラウザーで閲覧
- 静的サイトへの移管やMarkdownへの書き出し
- ページ数とリンクの深さを指定。画像やCSSはページ数の対象外
- 詳細ログで取得結果とエラーを確認
- 保存したファイルをZIPにまとめ、エクスプローラーで保存場所を表示

検索キーワード候補　オフライン閲覧、Webサイト保存、サイト移管、静的サイト、Markdown、アーカイブ、ZIP

## English (en-US)

### Short description

Save websites for offline reading, export static files as a ZIP, or turn articles into Markdown.

### Description

Keep a readable copy of your site before a redesign, or take documentation with you when you travel. Enter a URL and choose a folder. SiteHako follows page links and saves pages and assets to your PC.

Use offline mode to browse saved HTML. For a static site migration, preserve the original URL structure where possible and export a ZIP. Choose Markdown when you want text files for your notes. Return to Saved sites to find your exports.

Saving requires a connection. Only copy sites and assets you have permission to save. External assets are enabled by default. Embedded videos and other remote content may still require a connection. Dynamic pages may be incomplete. Login, form processing and server-side data are not backed up. Review your files before publishing a static copy.

### Features

- Save linked HTML pages and images for offline browsing
- Export a static site or convert articles to Markdown
- Limit page count and link depth without counting images or CSS as pages
- Inspect requests and failures in the detailed log
- Create a ZIP and locate it in File Explorer

Keyword suggestions — offline reader, website archive, static site, site migration, Markdown, ZIP

## Notes for certification

SiteHako is an x64 desktop application. No account, payment, admin elevation or separate crawler installation is required. Use a PC with Microsoft Edge WebView2 Runtime and Windows PowerShell available. Select English from the language menu if needed.

1. Use a public HTTPS page you control or are authorized to save. Use a simple HTML page with an image and no login. Paste its URL without a query or fragment.
2. Choose offline mode. In Options set the page limit to 1 and disable external assets for this check. Start saving. The detailed log lists the requests.
3. Open the saved files and check the HTML. Export ZIP, then choose Show ZIP in folder. The archive contains the exported files. The job log stays outside the archive.
4. Return to Saved sites to review the entry. Delete the test job folder in Explorer after testing.

### Restricted capability justification — runFullTrust

SiteHako is a Win32 desktop application built with Tauri and WebView2. It launches the packaged SiteOne Crawler executable to retrieve user-selected websites, reads progress and writes exports to a user-selected directory. It uses Windows PowerShell for the folder chooser and ZIP creation and validation, and Explorer to show files. These operations run as the current user and do not require elevation. The crawler is included in the package. SiteHako does not install a system service or download a separate executable for the crawl.

### Screenshot captions in display order

| Screen | 日本語 | English |
| --- | --- | --- |
| 1 | URLを入力し、保存方法を選びます。 | Enter a URL and choose an export format. |
| 2 | 取得するページ数、リンクの深さ、画像や外部素材の扱いを設定できます。 | Set page and depth limits and choose which assets to include. |
| 3 | 詳細ログでページや画像の取得結果を確認できます。 | Inspect individual page and image requests in the detailed log. |
| 4 | 保存済みのサイトからファイルや作成したZIPを開けます。 | Find the exported files and locate the ZIP from Saved sites. |
