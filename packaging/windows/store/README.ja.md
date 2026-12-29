# SiteHako の Microsoft Store パッケージ

現行版はリポジトリのWindowsビルド手順に従い、同じソースツリーで `./scripts/windows-msix.ps1` を実行します。提出候補を作成する場合は下記3項目と、前回の提出より大きい4区分の `STORE_VERSION`（末尾は0）を環境変数に設定し、`./scripts/windows-msix.ps1 -Store` を実行してください。実行ファイルだけの差し替えは避け、ライセンス一覧も再生成します。

## 旧版の再現用キット（GitHub v0.1.0）

Windows x64 用の作業キットです。キットのZIP自体や、GitHubのポータブル版ZIPは提出しません。Storeへの送信、証明書の登録、署名、インストールは実行しません。

## アカウントと名前

1. [開発者登録](https://storedeveloper.microsoft.com/)で、配布主体に合う区分を選び、本人または事業の確認と規約の確認を済ませます。個人事業を含め仕事と関連する配布では Company の条件を確認してください。発行元名や市場ごとの公開情報も確認します。
2. [Partner Center](https://partner.microsoft.com/dashboard/apps-and-games/overview) の「New product」→「MSIX or PWA app」で SiteHako の空きを確認して予約します。使えない場合は別名で提出せず、パッケージの表示名も含めて見直します。
3. 「Product management」→「Product identity」の下記3項目を手元に控えます。ストアIDやパッケージファミリ名とは異なります。公開されるマニフェストに入るので、表示名などを事前に確認してください。本人確認資料や認証情報は不要です。

| 項目 | ビルド時の変数 |
| --- | --- |
| Package/Identity/Name | STORE_IDENTITY |
| Package/Identity/Publisher | STORE_PUBLISHER（CN=を含む） |
| Package/Properties/PublisherDisplayName | STORE_PUBLISHER_DISPLAY_NAME |

## 旧版の再現手順（提出には使用しません）

Windows x64、Windows 10/11 SDK の MakeAppx、WebView2 Runtime、展開した実行ファイルのテスト用に Visual C++ v14 x64 ランタイムが必要です。PowerShell 7 推奨。Rust、Node.js、証明書はキットのビルドには不要です。

キットのZIPを短いパスの空フォルダーに展開し、prepare.ps1 がある場所で PowerShell を開きます。配布用ZIPは展開せず隣に置きます。まず仮のIDで確認します。

~~~powershell
./prepare.ps1
~~~

成功すると build/SiteHako-check-x64.msix ができます。これは提出できません。旧版の設定を再現する場合に限り次のコマンドで3項目を直接入力します。

~~~powershell
./prepare.ps1 -Store
~~~

GitHub v0.1.0 のWindows版ZIPのSHA-256を照合し、同じアプリ、取得エンジン、ライセンスと通知を使用します。MSIXを作成して再展開し、各ファイルと両方の実行ファイルの起動を確認します。最後に表示される SHA-256 と一致する **build/SiteHako-store-x64.msix** が検証用の出力です。エラーで終わった場合は以前の出力を使わないでください。アプリ版は0.1.0、キットのStore用管理番号は1.0.1.0です。現行版の掲載文とは動作が異なります。

## 提出前に確認すること

- [ ] 別のクリーンなWindows環境で、ローカルのテスト用証明書で署名したコピーかStoreの非公開テスト配信を使ってインストール。テスト用の署名済みコピーを一般配布しないこと。
- [ ] スタートメニューから起動。WebView2とVCLibs、同梱エンジンが動くことを確認。開発ツールがない環境で保存、ZIP作成、保存場所の表示、再起動後の履歴を確認。
- [ ] 許可された小規模サイトで3モード、外部素材のオン・オフ、中断、書き込み不可、リンク切れ、日本語のフォルダー名を確認。アンインストール後も保存先を確認。
- [ ] キーボードとナレーター、高DPI、狭いウィンドウ、Windows App Certification Kitでの検査。失敗を解消してから提出。
- [ ] 実際のWindows版を最大化し、listing.md の順で日英それぞれ4枚を目安に撮影。PCは横1366×768以上のPNG、各50MB以下。ユーザー名、パス、個人の履歴などが映らない環境で、広告文やロゴを加えず撮影。各言語の掲載欄に個別に登録。StoreLogo.png は300×300の掲載用アイコン。
- [ ] PRIVACY.md をレビューし、公開後に https://github.com/takumi-dev/sitehako/blob/main/PRIVACY.md を未ログインで読めることを確認。サポート先候補 https://github.com/takumi-dev/sitehako/issues も確認。URLが有効になるまで提出しないこと。
- [ ] Store掲載は「ユーティリティとツール」、無料、PCのみ、日英を候補に、対象市場と公開する事業者情報を決定。年齢区分、プライバシー申告、輸出関連の設問には実態に沿って回答。取得先への通信とローカル保存がある点を考慮。
- [ ] 審査メモと runFullTrust の理由は listing.md を参照。パッケージ検証後、認定後の公開を手動にする設定を確認し、本人の最終判断で提出。

[Microsoftの準備チェックリスト](https://learn.microsoft.com/windows/apps/publish/store-readiness-checklist) · [画像要件](https://learn.microsoft.com/windows/apps/publish/publish-your-app/msix/screenshots-and-images) · [製品ID](https://learn.microsoft.com/windows/apps/publish/view-app-identity-details)
