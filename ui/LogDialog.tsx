import { useEffect, useRef, useState } from 'react'
import { call } from './api'

type Row = {
  phase: 'discover' | 'fetch'
  done: number
  total: number
  name: string
  status: number
  kind: string
  time: string
  size: string
}
type Props = { id: string; live: boolean; en: boolean; onClose: () => void }
const failed = (row: Row) => row.status <= 0 || row.status >= 400

export function LogDialog({ id, live, en, onClose }: Props) {
  const dialog = useRef<HTMLDialogElement>(null)
  const [rows, setRows] = useState<Row[]>()
  const [error, setError] = useState(false)
  const [errorsOnly, setErrorsOnly] = useState(false)
  const t = (ja: string, english: string) => (en ? english : ja)
  useEffect(() => {
    const el = dialog.current!
    el.showModal()
    return () => el.close()
  }, [])
  useEffect(() => {
    let closed = false
    let timer: number | undefined
    async function refresh() {
      try {
        const [json] = await call('logs', id)
        if (closed) return
        const data = JSON.parse(json)
        if (!Array.isArray(data)) throw new Error()
        setRows(data)
        setError(false)
      } catch {
        if (!closed) setError(true)
      }
      if (!closed && live) timer = window.setTimeout(refresh, 1200)
    }
    void refresh()
    return () => {
      closed = true
      clearTimeout(timer)
    }
  }, [id, live])
  const errors = rows?.filter(failed) ?? []
  const visible = errorsOnly ? errors : rows
  return (
    <dialog className="logs" ref={dialog} aria-labelledby="logs-heading" onCancel={onClose}>
      <div className="line">
        <h2 id="logs-heading">{t('詳細ログ', 'Detailed log')}</h2>
        <button type="button" onClick={onClose}>{t('閉じる', 'Close')}</button>
      </div>
      <div className="line summary">
        <span>
          {live && t('自動更新中 · ', 'Live · ')}
          {t('新しい順に最大300件', 'Up to 300 recent requests, newest first')}
        </span>
        <label>
          <input type="checkbox" checked={errorsOnly} onChange={e => setErrorsOnly(e.target.checked)} />
          {t('エラーのみ', 'Errors only')} ({errors.length})
        </label>
      </div>
      {error && <p role="alert">{t('ログを読み込めませんでした。', 'Could not read the log.')}</p>}
      <div className="log-scroll" tabIndex={0}>
        {visible?.length ? (
          <table>
            <thead><tr>
              <th>{t('処理', 'Phase')}</th><th>{t('対象', 'File')}</th>
              <th>{t('種類', 'Type')}</th><th>{t('結果', 'Result')}</th>
              <th>{t('応答時間', 'Time')}</th><th>{t('サイズ', 'Size')}</th>
            </tr></thead>
            <tbody>{visible.map((row, i) => (
              <tr key={i}>
                <td>{row.phase === 'discover' ? t('探索', 'Find') : t('取得', 'Fetch')} {row.done}/{row.total}</td>
                <td>{row.name}</td>
                <td>{row.kind}</td>
                <td className={failed(row) ? 'log-error' : ''}>
                  {row.status === -2 ? t('タイムアウト', 'Timeout') :
                    row.status <= 0 ? t('取得失敗', 'Failed') + ' (' + row.status + ')' : 'HTTP ' + row.status}
                </td>
                <td>{row.time || '—'}</td><td>{row.size || '—'}</td>
              </tr>
            ))}</tbody>
          </table>
        ) : !error && (
          <p role="status">{!rows ? t('読み込み中…', 'Loading…') :
            rows.length ? t('表示範囲にエラーはありません。', 'No errors in these requests.') :
            live ? t('最初の応答を待っています。', 'Waiting for the first response.') :
            t('表示できる取得記録がありません。', 'No request records available.')}</p>
        )}
      </div>
    </dialog>
  )
}
