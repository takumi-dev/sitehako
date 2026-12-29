# SiteHako — Webサイトを丸ごと保存して、オフラインで閲覧・移管できるデスクトップアプリ

[English](README.md) · [SiteOne Crawler](https://github.com/janreges/siteone-crawler) · [MITライセンス](LICENSE)

自分で管理するサイトの保存や、許可を得たサイトの移管を担当する方向けのアプリです。URLを入力し、保存モードと保存先を選ぶと、SiteOne Crawlerがリンクをたどってページや画像を取得します。保存後は一覧からHTMLを開いたり、移管用のZIPを作成したりできます。

**[Windows版をMicrosoft Storeから入手](https://apps.microsoft.com/detail/9N0W0J99BQ7H?hl=ja-JP&gl=JP)** · [プライバシーポリシー](PRIVACY.md) · [1.0.2.0の追加ライセンス表記](packaging/windows/store/notices-1.0.2.0.txt)

Store版では、Windows標準のフォルダー選択画面を使い、作成したZIPの中身を元ファイルと照合します。画面ごとの拡大率にも対応しています。Store版の更新はMicrosoft Storeから届きます。GitHubから入手したZIP版は手動での更新が必要です。

**[Mac版の最新リリース](https://github.com/takumi-dev/sitehako/releases/latest)** · [コマンド作成デモをダウンロード](https://github.com/takumi-dev/sitehako/releases/download/v0.1.0/SiteHako-0.1.0-demo.html)

どちらのZIPにも保存エンジンのSiteOne Crawler 2.5.1が入っています。ZIPをフォルダごと展開してから起動してください。

| お使いの環境 | ダウンロード | 起動方法 |
| --- | --- | --- |
| Windows x64 | [Windows版ZIP v0.1.0](https://github.com/takumi-dev/sitehako/releases/download/v0.1.0/SiteHako-0.1.0-windows-x64.zip) | SiteHako.exe を開きます。WebView2とVisual C++ v14ランタイム（x64）が必要です。アプリは未署名です。 |
| Appleシリコン搭載Mac | [Mac版ZIP](https://github.com/takumi-dev/sitehako/releases/latest) | SiteHako.app を開きます。アドホック署名済みで、Appleの公証は受けていません。 |

OSの保護機能により起動できない場合があります。保護機能は有効にしたまま、必要に応じて下記のビルド手順を利用してください。配布ファイルの照合にはリリースに含まれる SHA256SUMS を使えます。HTMLデモでは設定を試して保存コマンドを作成できます。サイトの取得は行いません。

| 目的 | 保存モード | 保存結果 |
| --- | --- | --- |
| 移動中にマニュアルを読む | オフライン閲覧 | リンクをローカル用に書き換えたHTMLと画像など |
| 公開ページを静的ホスティングへ移す | サイト移管 | /guide/ を guide/index.html にするなど、元のURL構造を優先したファイル |
| 記事を再編集する | Markdown | 本文を中心としたMarkdownファイル |

## 初めて保存するとき

1. 上のZIPを利用する場合は、展開したアプリを開きます。エンジンを同梱せずにビルドした場合は、[公式配布ページ](https://github.com/janreges/siteone-crawler/releases)からOSとCPUに合ったSiteOne Crawlerを導入します。想定バージョンは2.5.1です。PATH上に配置するか、環境変数 SITEHAKO_ENGINE に信頼できる実行ファイルの絶対パスを指定します。
2. 保存の許可を得たサイトのURLを入力します。初回は「詳細設定」で「このページだけ」を選ぶと短時間で確認できます。
3. 保存先を選び「保存を開始」を押します。初期設定ではダウンロードフォルダ内のSiteHakoに、実行ごとに別のフォルダを作ります。
4. 「保存したファイルを表示」でページや画像の入った site/ が直接開きます。
5. 「ZIPを作成」を押すと、同じ画面に完了メッセージと保存先が表示されます。完了メッセージ内の「ZIPの保存場所を開く」を押すと、Finder またはエクスプローラーで site.zip が選択されます。「保存済み」からも開けます。

保存先を変えた場合は、再起動後に同じフォルダを選び直すと履歴を確認できます。既存の site.zip は上書きしません。中断した場合は取得済みのファイルを残します。失敗した場合は保存先の discovery.log または engine.log を確認してください。

## 設定例

- **小さな資料サイト**　リンクの深さを2階層、最大取得ページ数を300に設定。同じドメインの素材だけを保存したい場合は「外部ドメインの素材も取得する」をオフにします。
- **静的サイトへの移管**　サイト移管では解析タグの自動除去を初期状態でオフにします。移管後の計測や外部サービスの動作は個別に確認してください。
- **記事のテキストだけを利用**　Markdownを選び、画像の保存をオフにします。

## ページ数と進み具合

「最大取得ページ数」は1〜10,000ページの範囲で指定できます。初期値は1,000ページです。画像・CSS・JavaScript・フォントなどの素材はこの上限に含みません。例えば上限が1ページでも、そのページの画像が20枚あればすべて取得対象になります。素材が多いと、実際の通信量や保存容量は大きくなります。

複数ページを保存する場合、まず素材を除いてページを探索し、次に選んだページと素材を取得します。このためHTMLには通常2回アクセスします。リダイレクトや取得エラーがある場合は、指定した件数より少なくなることがあります。上限1ページまたは「このページだけ」なら探索を省きます。同時処理は2件、毎秒3リクエストに制限します。

取得中は処理済み件数と、その時点で見つかった件数、経過時間を表示します。工程が変わると件数はリセットされます。素材が見つかるたびに合計が増えることがあります。ファイルの書き出し後は、実際に保存できたページ数・ファイル数・サイズを表示します。

## 画像が足りないとき

画像の件数は拡張子をもとに数えた空でない画像ファイルの数です。「外部ドメインの素材も取得する」は初期設定でオンです。CDN上の画像や外部のスクリプトなども取得対象になります。外部素材の取得が許可されていない場合は、保存前に詳細設定でオフにしてください。JavaScriptで後から表示される画像などは保存できないことがあります。

「詳細ログ」では保存中と保存後に、各工程の件数、ファイル名、応答結果、応答時間、サイズを新しい順に最大300件確認できます。保存中は自動更新します。「エラーのみ」でタイムアウトなどを絞り込めます。各ログの末尾256 KiBから取得記録を抽出し、URLのクエリなどは表示しません。元のログは保存先に残ります。

YouTube（プライバシー強化モードを含む）とVimeoの埋め込み動画は外部プレーヤーを参照します。再生にはインターネット接続が必要です。HTMLを直接開くと、参照元が送信されずYouTubeでエラー153になる場合があります。移管時は公開先でも再生を確認してください。

## 保存結果とZIP

「保存完了」「一部を保存しました」のどちらでも、リンク切れや取得エラーの有無にかかわらず、保存できたファイルを直接ZIPにできます。以前の保存分も対象です。ログやレポートはZIPに含みません。ページ数にはSiteOneが作成する転送用HTMLを含めません。停止や失敗の場合も取得済みのファイルはフォルダに残ります。

ZIP作成時はMacで圧縮データの整合性を確認し、Windowsの現行版ではファイル一覧・サイズ・展開後の内容を元ファイルと照合します。旧ポータブル版（v0.1.0）ではPowerShellとSHA-256を使用します。移管前に主要なページや画像をオフラインで開き、元データを別途保管してください。

## 開発環境で動かす

Node.js 24または26、npm、安定版Rustと[各OSのTauri開発環境](https://v2.tauri.app/start/prerequisites/)を用意してください。WindowsではMSVCとWebView2を使います。パッケージ作成と検証にはPowerShell 7も必要です。Mac版のビルドにはXcodeのコマンドラインツールが必要です。

~~~sh
npm ci
npm test
npm run desktop
~~~

| コマンド | 内容 |
| --- | --- |
| npm run mac | Mac用のローカル版を build/mac/SiteHako.app に作成。公証済みの配布版ではありません |
| npm run demo | dist/standalone.html を生成。ブラウザで設定を選び、POSIXシェル用のコマンドをコピーできます。実際に実行するには空のフォルダとSiteOne、複数ページの場合はNode.jsが必要です |
| npm run dev | 開発時のみ使用。表示されたURLを同じ端末で開きます。URLは外部に共有せず、終了時はCtrl+Cで停止します |
| npm test | Rustのテストとテスト用プロセスで検証。エンジンがあればローカルの2ページで3モードの保存も確認します |

### Appleシリコン搭載Macでの動作確認

GitHub配布版を確認するには、Mac版ZIPと[SHA256SUMS](https://github.com/takumi-dev/sitehako/releases/latest)を同じフォルダーに保存し、展開前にそのフォルダーで次のコマンドを実行します。照合に失敗した場合は開かないでください。この確認で分かるのは配布時のファイルと一致するかどうかです。発行元の本人確認やAppleの公証は含まれません。

~~~sh
grep -E '  SiteHako-[0-9]+\.[0-9]+\.[0-9]+-macOS-arm64\.zip$' SHA256SUMS | shasum -a 256 -c -
~~~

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

SiteOneの公式リリースにあるSHA-256とダウンロード内容を照合し、テスト用サイトを保存します。作成したZIPを別フォルダに展開して画面からRustへの接続とエンジンの検出を確認します。成功すると署名なしのポータブル版 `build/SiteHako-windows-x64.zip` が生成されます。フォルダごと展開して使います。Windowsのtar.exeでは日本語のファイル名を読み取れない場合があります。サイトのZIPはPowerShell 7のExpand-Archiveで展開してください。

### MacからWindowsの更新版を作る

メンテナーはPython 3.9以上とログイン済みの最新のGitHub CLIを用意します。GitHubに送信済みで未コミットの変更がない `main` から、前回Partner Centerに提出したMSIXを指定します。仮のMSIXやポータブル版ZIPは使えません。

~~~sh
python3 scripts/store-update.py path/to/previous.msix
~~~

1. 前回の公開用の製品情報3項目と、第3区分を1増やした版番号をGitHub Actionsに渡します。前回のMSIXは送信しません。
2. Windows環境でビルドし、ライセンス一覧を再生成します。起動とZIP出力を検証し、更新用MSIXを7日間保存します。公開リポジトリの成果物はログインした閲覧者もダウンロードできます。
3. 成功後にダウンロードし、コミット、ハッシュ、製品情報を照合します。`build/store/<版番号>/SiteHako-store-x64.msix` を確認し、Partner Centerの既存製品の更新として提出します。ストアへの自動提出はありません。

ネット接続なしでの事前確認は `--check`、版番号の指定は `--version 1.1.0.0`、中断した処理の再開は `--resume 実行ID` を付けます。再開時は前回と同じMSIXと版番号の指定を使います。

`--mac-archive` を追加すると、同じ実行でAppleシリコン向けのアドホック署名版ZIPも作成します。Mac版は実行ページの成果物から別途取得します。どちらの版も自動公開しません。

### Microsoft Store向けの準備

[プライバシーポリシー](PRIVACY.md) · [提出前の手順](packaging/windows/store/README.ja.md) · [掲載文と審査メモ](packaging/windows/store/listing.md)

旧版の再現テストに限り、Python 3.9以上で `python3 scripts/store-kit.py <Windows版ZIPのパス>` を実行します。v0.1.0のハッシュが一致した場合に限り `build/store/SiteHako-0.1.0-StoreKit.zip` を作成します。展開先のWindowsで `./prepare.ps1` を実行して仮のMSIXを確認します。GitHub ActionsのDesktop checksを手動実行すると、架空の識別子でキットの動作を検証します。提出やアップロードは行いません。

現行のStore版を作成するには、Windowsのビルド後、Windows 10/11 SDKがある環境で `./scripts/windows-msix.ps1` を実行します。検証用の仮の識別子でMSIXを作成し、展開後のファイルとアプリの起動を確認します。インストール済み環境でのテストとストア認定は別途必要です。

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
