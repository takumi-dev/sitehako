import { useEffect, useState, useRef } from 'react'
import { createRoot } from 'react-dom/client'
import { Art, Icon } from './Graphics'
import { bytes, call, normalized, demo } from './api'
import { recipe as commandRecipe } from './recipe'
import { LogDialog } from './LogDialog'
import './style.css'

type Mode = 'offline' | 'migrate' | 'md'
type Screen = 'form' | 'library' | 'job'
const modes: Mode[] = ['offline', 'migrate', 'md']
function App() {
  const [en, setEn] = useState(localStorage.language === 'en')
  const t = (ja: string, english: string) => (en ? english : ja)
  const [recipe, setRecipe] = useState('')
  const [view, setView] = useState<Screen>('form')
  const [url, setUrl] = useState('')
  const [mode, setMode] = useState<Mode>('offline')
  const [config, setConfig] = useState<string[]>([])
  const [limit, setLimit] = useState('1000')
  const [depth, setDepth] = useState('10')
  const [assets, setAssets] = useState(true)
  const [images, setImages] = useState(true)
  const [clean, setClean] = useState(true)
  const [advanced, setAdvanced] = useState(false)
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const [list, setList] = useState<string[][]>([])
  const [logId, setLogId] = useState('')
  const zipNotice = useRef<HTMLDivElement>(null)
  const [createdZip, setCreatedZip] = useState('')
  const [zipping, setZipping] = useState('')
  const [preview, setPreview] = useState('')
  const [job, setJob] = useState('')
  const [stats, setStats] = useState(['idle', '0', '0', '0'])
  const [status, pages, files, size, imageCount = '0', visited = '0', remoteImages,
    phase, known = '0', selected = '0'] = stats
  const atLimit = depth !== '0' && Number(pages) >= Number(limit)
  const [elapsed, setElapsed] = useState(0)
  const started = useRef(0)
  const phaseName = phase === 'discover'
    ? t('ページを探しています', 'Finding pages')
    : phase === 'write'
      ? t('ファイルを書き出しています', 'Writing files')
      : t('ページと素材を取得しています', 'Fetching pages and assets')
  const nextLimit = Math.min(10000, Math.max(1000, Number(limit) * 2))
  const showRemoteHint = images && !assets && remoteImages === 'true'
  const working = status === 'running'
  const bottom = useRef<HTMLDivElement>(null)
  const titles = {
    offline: t('オフライン閲覧', 'Offline browsing'),
    migrate: t('サイト移管', 'Site migration'),
    md: 'Markdown',
  }
  const descriptions = {
    offline: t(
      'ページや画像をまとめて保存し、ネットに接続せずに閲覧します。',
      'Save pages and images for browsing without a connection.',
    ),
    migrate: t(
      '元のURL構造に沿って、別のサーバーに移せる形で保存します。',
      'Keep the URL structure for hosting on another server.',
    ),
    md: t(
      'ページの本文をMarkdown形式で保存し、記事や資料として使えます。',
      'Export readable page content as Markdown documents.',
    ),
  }
  const errors: Record<string, string> = {
    url: t(
      'http:// または https:// から始まるURLを入力してください。認証情報、クエリ、# は使えません。',
      'Enter an HTTP(S) URL without credentials, a query string or a fragment.',
    ),
    args: t('設定の値を確認してください。', 'Check the selected options.'),
    missing: t(
      'SiteOne Crawler が見つかりません。インストール後に再確認してください。',
      'SiteOne Crawler is missing. Install it and check again.',
    ),
    bridge: t(
      'アプリとの接続が切れました。起動時のURLを開き直してください。',
      'Reopen the URL printed on launch to reconnect.',
    ),
    exists: t('ZIPが既にあるため上書きしません。', 'A ZIP file already exists.'),
    zip: t(
      'ZIPを作成できませんでした。空き容量を確認してください。',
      'Could not export ZIP. Check free disk space.',
    ),
    empty: t('閲覧できるファイルがありません。', 'No files available to preview.'),
    launch: t('保存エンジンを起動できませんでした。', 'The engine could not start.'),
    incomplete: t(
      '保存が完了したデータから操作してください。',
      'Choose a finished save.',
    ),
    busy: t('他の保存が進行中です。', 'Another job is active.'),
    io: t(
      'ファイルを操作できません。保存先とアクセス権を確認してください。',
      'Check the folder and its permissions.',
    ),
  }
  const states: Record<string, string> = {
    running: t('保存しています', 'Saving site'),
    partial: t('一部を保存しました', 'Partially saved'),
    done: t('保存完了', 'Saved'),
    empty: t('ページを取得できませんでした', 'No pages saved'),
    cancelled: t('保存を停止しました', 'Stopped'),
    failed: t('保存に失敗しました', 'Save failed'),
    interrupted: t('中断', 'Interrupted'),
  }
  async function run(fn: () => Promise<void>) {
    if (busy) return
    setBusy(true)
    setError('')
    try {
      await fn()
    } catch (e) {
      setError(String(e))
    } finally {
      setBusy(false)
    }
  }
  const refresh = async () => setConfig(await call('config'))
  async function load() {
    const rows = await call('list'),
      entries = []
    for (let i = 0; i < rows.length; i += 9) entries.push(rows.slice(i, i + 9))
    setList(entries.sort((a, b) => Number(b[3]) - Number(a[3])))
  }
  function navigate(v: Screen) {
    if (working || busy) return
    setPreview('')
    setCreatedZip('')
    setView(v)
    setError('')
    if (v === 'library') void run(load)
  }
  useEffect(() => {
    void refresh().catch((e) => setError(String(e)))
  }, [])
  useEffect(() => {
    document.documentElement.lang = en ? 'en' : 'ja'
    localStorage.language = en ? 'en' : 'ja'
  }, [en])
  useEffect(() => {
    if (!working) return
    const id = setInterval(() => setElapsed(Math.floor((performance.now() - started.current) / 1000)), 1000)
    return () => clearInterval(id)
  }, [working])
  useEffect(() => {
    if (!working || busy) return
    let off = false
    const id = setTimeout(
      () =>
        call('poll')
          .then((s) => {
            if (!off) setStats(s)
          })
          .catch((e) => {
            if (!off) {
              setError(String(e))
              setStats(['interrupted', '0', '0', '0'])
            }
          }),
      350,
    )
    return () => {
      off = true
      clearTimeout(id)
    }
  }, [stats, busy, working])
  useEffect(() => {
    if (advanced) bottom.current?.scrollIntoView({ block: 'nearest' })
  }, [advanced])
  const start = (budget = limit) =>
    run(async () => {
      if (!/^\d{1,5}$/.test(budget) || Number(budget) < 1 || Number(budget) > 10000) {
        setAdvanced(true)
        throw 'args'
      }
      const address = normalized(url)
      if (demo) {
        const options: string[] = []
        if (assets) options.push('--allowed-domain-for-external-files=*')
        if (!images) options.push('--disable-images')
        if (mode === 'md') options.push('--markdown-export-dir=site')
        else {
          options.push(
            '--offline-export-dir=site',
            '--offline-export-remove-unwanted-code=' + Number(clean),
          )
          if (mode === 'migrate') options.push('--offline-export-preserve-url-structure')
        }
        setRecipe(commandRecipe(address, Number(budget), depth, options))
        return
      }
      const [id] = await call(
        'start',
        address,
        mode,
        budget,
        depth,
        assets ? '1' : '0',
        clean ? '1' : '0',
        images ? '1' : '0',
      )
      setPreview('')
      setLimit(budget)
      setCreatedZip('')
      setJob(id)
      started.current = performance.now()
      setElapsed(0)
      const single = depth === '0' || Number(budget) === 1
      setStats(['running', '0', '0', '0', '0', '0', 'false', single ? 'fetch' : 'discover', '0', single ? '1' : '0'])
      setView('job')
      setAdvanced(false)
    })
  useEffect(() => {
    if (createdZip) zipNotice.current?.scrollIntoView({ block: 'nearest' })
  }, [createdZip])
  const logButton = (id: string) => (
    <button type="button" aria-haspopup="dialog" onClick={() => setLogId(id)}>
      {t('詳細ログ', 'Detailed log')}
    </button>
  )
  const filesButton = (id: string) => (
    <button disabled={busy} onClick={() => run(async () => { await call('folder', id) })}>
      <Icon name="folder" size={18} />
      {t('保存したファイルを表示', 'Show saved files')}
    </button>
  )
  function output(id: string, kind: string, hasZip = false) {
    const created = createdZip === id
    const separator = config[0]?.includes('\\') ? '\\' : '/'
    const path = [config[0]?.replace(/[\\/]+$/, ''), id, 'site.zip'].join(separator)
    const take = (act: string) =>
      run(async () => {
        setPreview('')
        if (act !== 'zip') {
          await call(act, id)
          return
        }
        setCreatedZip('')
        setZipping(id)
        try {
          await call('zip', id)
          setCreatedZip(id)
          setList(rows => rows.map(row => row[0] === id ? [...row.slice(0, 8), 'true'] : row))
        } finally {
          setZipping('')
        }
      })
    const revealZip = (
      <button type="button" disabled={busy} onClick={() => take('reveal-zip')}>
        <Icon name="folder" size={18} />
        {t('ZIPの保存場所を開く', 'Show ZIP in folder')}
      </button>
    )
    return (
      <>
        {preview === id && (
          <div role="alert" className="review">
            <p>
              {t(
                '保存したページをブラウザで開きます。スクリプトが動作したり外部に通信したりすることがあります。信頼できるサイトですか？',
                'The page can run scripts or contact other sites in your browser. Do you trust this site?',
              )}
            </p>
            <div className="actions">
              <button disabled={busy} onClick={() => setPreview('')}>
                {t('キャンセル', 'Cancel')}
              </button>
              <button disabled={busy} onClick={() => take('preview')}>
                {t('信頼して開く', 'Trust and open')}
              </button>
            </div>
          </div>
        )}
        <div className="actions">
          {kind !== 'md' && (
            <button disabled={busy} onClick={() => setPreview(id)}>
              <Icon name="offline" size={18} />
              {t('プレビュー', 'Preview')}
            </button>
          )}
          {filesButton(id)}
          {!created && (hasZip ? revealZip : (
            <button disabled={busy} onClick={() => take('zip')}>
              {zipping === id ? t('ZIPを作成中…', 'Creating ZIP…') : t('ZIPを作成', 'Export ZIP')}
            </button>
          ))}
          {logButton(id)}
        </div>
        {created && (
          <div ref={zipNotice} className="zip-result">
            <div role="status">
              <strong>{t('ZIPを作成しました', 'ZIP created')}</strong>
              <small>{t('保存先', 'Saved to')}　{path}</small>
            </div>
            {revealZip}
          </div>
        )}
      </>
    )
  }
  const folder = (
    <div className="field">
      <strong>{t('保存先', 'Destination')}</strong>
      <div className="path">
        <div className="entry">
          <Icon name="folder" />
          <span title={config[0]}>
            {config[0]?.replace(
              /^.*[\\/]Downloads[\\/]SiteHako$/,
              t('ダウンロード / SiteHako', 'Downloads / SiteHako'),
            ) ?? '…'}
          </span>
        </div>
        <button
          type="button"
          disabled={busy || demo}
          onClick={() =>
            run(async () => {
              setPreview('')
              setCreatedZip('')
              setConfig(await call('pick'))
              if (view === 'library') await load()
            })
          }
        >
          {t('変更', 'Change')}
        </button>
      </div>
    </div>
  )
  const notice = error && (
    <div className="notice" role="alert">
      {errors[error] || errors.io}
    </div>
  )
  return (
    <div className="shell">
      <aside>
        <div className="brand">
          <img src="/mark.svg" alt="" />
          SiteHako
        </div>
        <nav>
          {(['form', 'library'] as const).map((v) => (
            <button
              key={v}
              className={view === v || (view === 'job' && v === 'form') ? 'active' : ''}
              disabled={working || busy}
              onClick={() => navigate(v)}
            >
              <Icon name={v === 'form' ? 'save' : 'library'} />
              {v === 'form' ? t('新しく保存', 'New save') : t('保存済み', 'Saved sites')}
            </button>
          ))}
        </nav>
        <label className="language">
          <Icon name="globe" />
          <select
            aria-label="Language"
            value={en ? 'en' : 'ja'}
            onChange={(e) => setEn(e.target.value === 'en')}
          >
            <option value="ja">日本語</option>
            <option value="en">English</option>
          </select>
          <Icon name="down" size={17} />
        </label>
      </aside>
      <main>
        {view === 'form' && (
          <>
            <header>
              <div>
                <h1>{t('サイトを保存', 'Save a website')}</h1>
                <p>
                  {t(
                    'Webサイトをまとめて保存して、オフラインで閲覧できます。',
                    'Keep a local copy of a website and browse it offline.',
                  )}
                </p>
              </div>
              <Art />
            </header>
            <form
              onChange={() => setRecipe('')}
              onSubmit={(e) => {
                e.preventDefault()
                void start()
              }}
            >
              <label className="field">
                <strong>{t('サイトのURL', 'Website URL')}</strong>
                <span className="entry">
                  <Icon name="link" />
                  <input
                    aria-label="URL"
                    autoComplete="off"
                    inputMode="url"
                    placeholder="https://example.com"
                    value={url}
                    onChange={(e) => {
                      setUrl(e.target.value)
                      setError('')
                    }}
                  />
                </span>
              </label>
              {error === 'url' && notice}
              <fieldset>
                <legend>{t('保存モード', 'Save mode')}</legend>
                <div className="modes">
                  {modes.map((m) => (
                    <label className={'mode ' + (mode === m ? 'chosen' : '')} key={m}>
                      <input
                        type="radio"
                        name="mode"
                        value={m}
                        checked={mode === m}
                        onChange={() => {
                          setMode(m)
                          setClean(m !== 'migrate')
                        }}
                      />
                      <Icon name={m} size={36} />
                      <b>{titles[m]}</b>
                      <span>{descriptions[m]}</span>
                    </label>
                  ))}
                </div>
              </fieldset>
              {folder}
              {advanced && (
                <section className="options" id="options">
                  <label>
                    {t('最大取得ページ数', 'Page limit')}
                    <input
                      type="number"
                      required
                      min="1"
                      max="10000"
                      value={limit}
                      onChange={(e) => setLimit(e.target.value)}
                    />
                  </label>
                  <label>
                    {t('リンクの深さ', 'Link depth')}
                    <span className="depth-field">
                      <select value={depth} onChange={(e) => setDepth(e.target.value)}>
                        <option value="10">{t('制限なし', 'Any depth')}</option>
                        <option value="0">{t('このページだけ', 'This page only')}</option>
                        {[1, 2, 3, 4, 5].map((n) => (
                          <option value={n} key={n}>
                            {n}
                            {t('階層', ' levels')}
                          </option>
                        ))}
                      </select>
                      <Icon name="down" size={18} />
                    </span>
                  </label>
                  <label>
                    <input
                      type="checkbox"
                      checked={images}
                      onChange={(e) => setImages(e.target.checked)}
                    />
                    {t('画像を保存する', 'Include images')}
                  </label>
                  <label>
                    <input
                      type="checkbox"
                      checked={assets}
                      onChange={(e) => setAssets(e.target.checked)}
                    />
                    {t('外部ドメインの素材も取得する', 'Fetch assets from other domains')}
                  </label>
                  <p>
                    {t(
                      '画像・CSS・JavaScriptなどの素材はページ数に含まれません。',
                      'Images, stylesheets, scripts and other assets do not count toward the page limit.',
                    )}
                  </p>
                  {mode !== 'md' && (
                    <label>
                      <input
                        type="checkbox"
                        checked={clean}
                        onChange={(e) => setClean(e.target.checked)}
                      />
                      {t('解析タグなどを自動除去する', 'Remove analytics and similar scripts')}
                    </label>
                  )}
                  <p>
                    {t(
                      '保存する権限のあるサイトに限ってお使いください。ログインやフォーム送信など、サーバー側の機能は保存できません。',
                      'Only archive authorized sites. Server-side features such as form processing cannot be copied.',
                    )}
                  </p>
                </section>
              )}
              {config[1] === 'false' && (
                <div className="notice">
                  {errors.missing}
                  <button type="button" onClick={() => run(refresh)}>
                    {t('再確認', 'Check again')}
                  </button>
                </div>
              )}
              {error !== 'url' && notice}
              {demo && (
                <div className="demo">
                  {t(
                    'ブラウザデモ · 保存せずに実行コマンドを作成します。',
                    'Browser demo · Generates a command without saving.',
                  )}
                  {recipe && (
                    <textarea
                      readOnly
                      aria-label="Command"
                      onFocus={(e) => e.target.select()}
                      value={recipe}
                    />
                  )}
                </div>
              )}
              <div className="bar" ref={bottom}>
                <button
                  className="plain"
                  type="button"
                  aria-expanded={advanced}
                  onClick={() => setAdvanced(!advanced)}
                >
                  <Icon name="sliders" />
                  {t('詳細設定', 'Options')}
                  <Icon name="down" size={18} />
                </button>
                <button className="primary" type="submit" disabled={busy || config[1] !== 'true'}>
                  <Icon name="save" />
                  {demo
                    ? t('コマンドを作成', 'Get command')
                    : busy
                      ? t('処理中…', 'Working…')
                      : t('保存を開始', 'Start saving')}
                </button>
              </div>
            </form>
          </>
        )}
        {view === 'library' && (
          <section className="history">
            <h1>{t('保存済み', 'Saved sites')}</h1>
            {folder}
            {notice}
            {list.length === 0 && !busy ? (
              <div className="empty">
                <Art />
                <h2>{t('まだ保存したサイトはありません', 'No saved sites yet')}</h2>
                <button className="primary" onClick={() => navigate('form')}>
                  {t('新しく保存', 'New save')}
                </button>
              </div>
            ) : (
              list.map(([id, domain, m, stamp, state, p, f, b, z]) => (
                <article key={id}>
                  <div className="line">
                    <h2>{domain}</h2>
                    <small>{states[state] || states.interrupted}</small>
                  </div>
                  <p>
                    {new Date(Number(stamp)).toLocaleString(en ? 'en-US' : 'ja-JP')} ·{' '}
                    {titles[m as Mode]} · {p} {t('ページ', 'pages')} · {f} {t('ファイル', 'files')}{' '}
                    · {bytes(b)}
                  </p>
                  {(state === 'done' || state === 'partial') && Number(p) > 0 ? (
                    output(id, m, z === 'true')
                  ) : (
                    <div className="actions">{filesButton(id)}{logButton(id)}</div>
                  )}
                </article>
              ))
            )}
          </section>
        )}
        {view === 'job' && (
          <section className="job">
            <Art />
            <h1 aria-live="polite">{working ? phaseName : states[status]}</h1>
            <p>
              {new URL(url).hostname} · {titles[mode]}
            </p>
            {working && (
              <div className="live">
                <progress
                  aria-label={phaseName}
                  max={Number(known) || 1}
                  value={Number(known) && phase !== 'write' ? Number(visited) : undefined}
                />
                <p>
                  {phase === 'write'
                    ? t('書き出したファイル', 'Files written') + ' ' + files
                    : Number(known) > 0
                      ? t('処理済み', 'Processed') + ' ' + visited + ' / ' + known + t(' 件', '')
                      : t('応答を待っています', 'Waiting for a response')}
                  {' · '}{t('経過', 'Elapsed')} {Math.floor(elapsed / 60)}:{String(elapsed % 60).padStart(2, '0')}
                </p>
                <small>
                  {phase === 'discover'
                    ? t(`最大${limit}ページ`, `Up to ${limit} pages`)
                    : t(`対象 ${selected}ページ`, `${selected} selected pages`)}
                  {phase === 'fetch' && t(' · 素材を含む件数は取得中に増えます', ' · Total includes assets and may grow')}
                </small>
              </div>
            )}
            {(!working || phase === 'write') && (
              <div className="metrics">
                <span>
                  {pages} {t('ページ', 'pages')}
                </span>
                <span>
                  {files} {t('ファイル', 'files')}
                </span>
                {images && mode !== 'md' && (
                  <span>{t('画像', 'Images')} {imageCount}</span>
                )}
                <span>{bytes(size)}</span>
              </div>
            )}
            {notice}
            {working ? (
              <div className="actions">
                <button disabled={busy} onClick={() => run(async () => setStats(await call('stop')))}>
                  <Icon name="stop" size={18} />
                  {t('停止', 'Stop')}
                </button>
                {logButton(job)}
              </div>
            ) : (
              <>
                {status === 'done' || status === 'partial' ? (
                  <>
                    {atLimit ? (
                      <p>
                        {t(
                          `上限の${Number(limit).toLocaleString('en-US')}ページを保存しました。`,
                          `Reached the limit of ${Number(limit).toLocaleString('en-US')} pages.`,
                        )}
                      </p>
                    ) : status === 'partial' && !showRemoteHint ? (
                      <p>{t('取得できたファイルをZIPにできます。', 'You can export the saved files as a ZIP.')}</p>
                    ) : null}
                    {showRemoteHint && (
                      <p>
                        {t(
                          'ネット上の画像を参照するページがあります。CDNなどの画像も保存するには、詳細設定で「外部ドメインの素材も取得する」をオンにしてください。',
                          'Some pages still reference online images. For CDN images, enable “Fetch assets from other domains” in Options.',
                        )}
                      </p>
                    )}
                    {output(job, mode)}
                    {atLimit && nextLimit > Number(limit) && (
                      <button
                        className="retry"
                        disabled={busy}
                        onClick={() => start(String(nextLimit))}
                      >
                        {t(
                          `上限を${nextLimit.toLocaleString('en-US')}ページに増やして再保存`,
                          `Save again with a page limit of ${nextLimit.toLocaleString('en-US')}`,
                        )}
                      </button>
                    )}
                  </>
                ) : (
                  <div className="actions">{filesButton(job)}{logButton(job)}</div>
                )}
                <button className="primary again" disabled={busy} onClick={() => navigate('form')}>
                  {t('保存画面に戻る', 'Back to new save')}
                </button>
              </>
            )}
          </section>
        )}
      </main>
      {logId && (
        <LogDialog key={logId} id={logId} live={working && job === logId} en={en} onClose={() => setLogId('')} />
      )}
    </div>
  )
}
createRoot(document.getElementById('root')!).render(<App />)
