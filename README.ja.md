# SiteHako — Webサイトを丸ごと保存して、オフラインで閲覧・移管できるデスクトップアプリ

[English](README.md) · [SiteOne Crawler](https://github.com/janreges/siteone-crawler) · [MITライセンス](LICENSE)

自分で管理するサイトの保存や、許可を得たサイトの移管を担当する方向けのアプリです。URLを入力し、保存モードと保存先を選ぶと、SiteOne Crawlerがリンクをたどってページや画像を取得します。保存後は一覧からHTMLを開いたり、移管用のZIPを作成したりできます。

**現在は開発プレビューです。** 実際の保存にはSiteOne Crawlerが必要です。エンジン同梱のMac版は、そのまま起動できます。Mac向けにSwiftとWebKitを使った起動方法も用意しています。Appleシリコン搭載MacではTauri版のリリースビルドも確認済みです。Windows版は検証中です。

| 目的 | 保存モード | 保存結果 |
| --- | --- | --- |
| 移動中にマニュアルを読む | オフライン閲覧 | リンクをローカル用に書き換えたHTMLと画像など |
| 公開ページを静的ホスティングへ移す | サイト移管 | /guide/ を guide/index.html にするなど、元のURL構造を優先したファイル |
| 記事を再編集する | Markdown | 本文を中心としたMarkdownファイル |

## 初めて保存するとき

1. エンジンが同梱されていない場合は、[公式配布ページ](https://github.com/janreges/siteone-crawler/releases)からOSとCPUに合ったSiteOne Crawlerを導入します。想定バージョンは2.5.1です。PATH上に配置するか、環境変数 SITEHAKO_ENGINE に信頼できる実行ファイルの絶対パスを指定します。
2. アプリを起動し、許可を得たサイトのURLを入力します。初回は「詳細設定」で「このページだけ」を選ぶと短時間で確認できます。
3. 保存先を選び「保存を開始」を押します。初期設定ではダウンロードフォルダ内のSiteHakoに、実行ごとに別のフォルダを作ります。
4. 「保存済み」からプレビューし、report.json で取得漏れを確認します。「ZIPを作成」で site/ の中身だけがまとまります。移管時は展開した中身を転送します。

保存先を変えた場合は、再起動後に同じフォルダを選び直すと履歴を確認できます。既存の site.zip は上書きしません。中断した場合は取得済みのファイルを残します。失敗した場合は保存先の engine.log を確認してください。

## 設定例

- **小さな資料サイト**　リンクの深さを2階層、最大取得URL数を300に設定。外部の画像配信サービスも保存する場合は、取得が許可されていることを確認して「外部ドメインの素材も取得する」を選びます。
- **静的サイトへの移管**　サイト移管では解析タグの自動除去を初期状態でオフにします。移管後の計測や外部サービスの動作は個別に確認してください。
- **記事のテキストだけを利用**　Markdownを選び、画像の保存をオフにします。

上限は画像なども含めて1〜10,000 URL、初期値は1,000です。同時処理は2件、毎秒3リクエストに制限します。件数は出力済みのファイル数です。エンジンが正常終了し、対象形式が1件以上あれば完了と表示します。

## 開発環境で動かす

Node.js 24または26、npm、安定版Rustと[各OSのTauri開発環境](https://v2.tauri.app/start/prerequisites/)を用意してください。WindowsではMSVC、WebView2、Windows PowerShellと.NETを使います。検証にはPowerShell 7も必要です。Mac版のビルドにはXcodeのコマンドラインツールが必要です。

~~~sh
npm ci
npm test
npm run desktop
~~~

| コマンド | 内容 |
| --- | --- |
| npm run mac | Mac用のローカル版を build/mac/SiteHako.app に作成。公証済みの配布版ではありません |
| npm run demo | dist/standalone.html を生成。ブラウザだけで設定を選んでコマンドを確認・コピーできます。実際の取得は行いません |
| npm run dev | 開発時のみ使用。表示されたURLを同じ端末で開きます。URLは外部に共有せず、終了時はCtrl+Cで停止します |
| npm test | Rustのテストとテスト用プロセスで検証。エンジンがあればローカルの2ページで3モードの保存も確認します |

### Appleシリコン搭載Macでの動作確認

HomebrewでSiteOne Crawlerを導入済みの場合や、バージョン2.5.1のダウンロードがキャッシュに残っている場合は、依存関係のインストール後に次のコマンドで確認できます。

~~~sh
bash scripts/verify-mac.sh
~~~

キャッシュを利用する場合は、展開前にSHA-256を照合します。実行ファイルの署名を確認し、ローカルでテスト用サイトの保存に成功すると、エンジンを同梱したアプリが生成されます。署名確認に失敗した場合は処理を中止します。

### Windows x64でのビルドと検証

Windows上でPowerShell 7を使い、プロジェクトのルートで以下を実行します。WebView2でアプリが起動できるデスクトップ環境が必要です。

~~~powershell
npm ci
npm run build
./scripts/windows-engine.ps1
$env:REQUIRE_ENGINE = '1'
npm test
cargo build --locked --manifest-path src-tauri/Cargo.toml --release --features tauri/custom-protocol
./scripts/windows-package.ps1
~~~

SiteOneの公式リリースにあるSHA-256とダウンロード内容を照合し、テスト用サイトを保存します。作成したZIPを別フォルダに展開して画面からRustへの接続とエンジンの検出を確認します。成功すると署名なしの開発用ファイル `build/SiteHako-windows-x64.zip` が生成されます。フォルダごと展開して使います。Windowsのtar.exeでは日本語のファイル名を読み取れない場合があります。サイトのZIPはPowerShell 7のExpand-Archiveで展開してください。

## 対応範囲

- 開始URLはHTTPとHTTPSに対応します。認証情報、クエリ、フラグメントを含む開始URLは受け付けません。
- 動的表示、リンクのないページ、外部素材、取得制限によって保存できない部分があります。ログイン処理、フォームの送信先、データベース、サーバー上のプログラムは移行できません。
- 保存したHTMLを開くとスクリプトの実行や外部への通信が発生することがあります。信頼できる内容のみを開いてください。ログや取得したページには非公開情報が含まれる可能性があります。配布前に内容を確認してください。

本体はMITライセンスです。[同梱ソフトウェアの表記](notices/)も参照してください。
