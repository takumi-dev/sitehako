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

上限は画像なども含めて1〜10,000 URL、初期値は1,000です。同時処理は2件、毎秒3リクエストに制限します。進行中は出力済みのファイルを数え、終了時には内容も検査します。

## 保存結果の確認

- **保存完了**　エンジンが正常終了し、読めるページが1件以上あり、実施した検査で問題を検出しなかった状態です。未発見のURLやJavaScriptで生成される画面まで保存できた保証はありません。
- **要確認**　空ファイル、リンク先の不足、HTTPエラー、検査できないファイルなどがあります。「内容を検査」で再確認できます。問題が残る間はZIP作成を見合わせます。取得したデータは保存先に残ります。
- **ページを取得できませんでした**　空白のみのページ、スクリプトだけのHTMLなどを除いた結果、検査で確認できたページがありません。
- **停止・失敗・中断**　履歴から保存先を確認できます。再実行は別フォルダへの新規保存です。

SiteOneが自動生成する転送用HTMLはページ数に含めません。転送先のHTMLは独立して検査し、欠落や空ファイルを検出します。ZIPは作成後にMacで圧縮データの整合性を検査し、Windowsで元ファイルと展開データの件数・サイズ・SHA-256を照合します。

検査対象はUTF-8のHTML・Markdown（1ファイル4 MiBまで）とSiteOne 2.5.1のJSONレポート（32 MiBまで）です。HTMLではリンク、画像、スタイルシート、スクリプトなどの一般的な参照先を保存済みファイルと照合します。CSS内のURL、srcset、Markdown内リンク、動的な通信、外部サイトの移動先は検証しません。検査中にネットワーク通信は行いません。初回結果の `audit.json` と `report.json` はZIPに含めません。移管前に、ネットワークを切った状態で主要なページや画像を確認し、元データを別途保管してください。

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
node scripts/build-release.mjs --tauri
./scripts/windows-package.ps1
~~~

SiteOneの公式リリースにあるSHA-256とダウンロード内容を照合し、テスト用サイトを保存します。作成したZIPを別フォルダに展開して画面からRustへの接続とエンジンの検出を確認します。成功すると署名なしの開発用ファイル `build/SiteHako-windows-x64.zip` が生成されます。フォルダごと展開して使います。Windowsのtar.exeでは日本語のファイル名を読み取れない場合があります。サイトのZIPはPowerShell 7のExpand-Archiveで展開してください。

### Microsoft Store向けの準備

Windowsのビルド後、Windows 10/11 SDKがある環境で `./scripts/windows-msix.ps1` を実行します。検証用の仮の識別子でMSIXを作成し、展開後のファイルとアプリの起動を確認します。インストール済み環境でのテストとストア認定は別途必要です。

提出用には[Partner Centerの製品ID](https://learn.microsoft.com/windows/apps/publish/view-app-identity-details)から `STORE_IDENTITY`、`STORE_PUBLISHER`、`STORE_PUBLISHER_DISPLAY_NAME` に対応する値をビルド環境で設定します。`STORE_VERSION` は先頭が1以上、末尾が0の4区分です。`./scripts/windows-msix.ps1 -Store` は提出候補をローカル生成するだけです。ストアへ送信しません。デスクトップアプリが保存先を操作し、同梱のクローラーを実行するために `runFullTrust` を宣言しています。

### 品質確認

- `npm run test:browser` でChrome上のデモとテスト用のデスクトップ連携を確認します。
- `SITEHAKO_STRESS=1 npm test` で最大1万件のローカルHTMLを検査します。Webサイトへの負荷試験は行いません。
- 実機テストではSiteHakoと同じ端末で `node scripts/qa-site.mjs` を実行します。表示される3つのローカルURLで、画像とCSS付きの2ページの保存、リンク切れの検出、15秒間応答を待つページの中断を試せます。Ctrl+Cまたは30分経過で終了します。
- `npm run coverage` はBash、Python 3、Rustと同じ版のLLVMツールを使用します。必要に応じて `LLVM_BIN` を設定してください。テスト用モジュールを除いたRustコアの行カバレッジを計測します。 macOSではRustコアの行カバレッジ97%以上を求めます。続いて `npm run coverage:api` で `ui/api.ts` の全行をテストします。Reactの画面、WebViewのホスト、別のOSでのみビルドされるコードは測定範囲に含まれません。
- `bash scripts/icons.sh` はSVGからアプリとStore向けのアイコンを生成します。librsvgとImageMagickが必要です。

## 対応範囲

- 開始URLはHTTPとHTTPSに対応します。認証情報、クエリ、フラグメントを含む開始URLは受け付けません。
- 動的表示、リンクのないページ、外部素材、取得制限によって保存できない部分があります。ログイン処理、フォームの送信先、データベース、サーバー上のプログラムは移行できません。
- 保存したHTMLを開くとスクリプトの実行や外部への通信が発生することがあります。信頼できる内容のみを開いてください。ログや取得したページには非公開情報が含まれる可能性があります。配布前に内容を確認してください。

本体はMITライセンスです。[同梱ソフトウェアの表記](notices/)も参照してください。
