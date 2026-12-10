// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R567：文件空间「更新时间」展示契约。
 * 后端已返回 updateTime（含微秒与时区后缀），本契约只锁前端展示：
 *   非空 → 分钟级 YYYY-MM-DD HH:mm；空串 / 纯空白 / 缺字段 → 「—」；uploadTime 回落仍生效。
 * 三条变异反证必须实测判红：改回原样直出 / 空串分支原样返回 / 抽屉改回直出。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { formatBusinessDateTime } from '../utils/date'

const VIEW = resolve(import.meta.dirname, 'ContentFilesView.vue')
const SRC = readFileSync(VIEW, 'utf8')

function bodyOf(source: string): string {
  const m = source.match(/function fileTimeText\([^)]*\)[^{]*\{([\s\S]*?)\n\}/)
  if (!m) throw new Error('视图 fileTimeText 函数体不可定位')
  return m[1]
}
function renderWith(body: string, row: Record<string, unknown>): string {
  return new Function('row', 'formatBusinessDateTime', body)(row, formatBusinessDateTime) as string
}
function drawerExpr(source: string): string {
  const i = source.indexOf('更新时间：{{')
  if (i < 0) return ''
  const j = source.indexOf('}}', i)
  return j < 0 ? '' : source.slice(i, j + 2)
}
function drawerGuard(source: string): string {
  const expr = drawerExpr(source)
  if (!expr.includes('fileTimeText(selectedFile)')) return '抽屉更新时间未走 fileTimeText'
  if (!expr.includes("'—'")) return '抽屉缺少 selectedFile 为空时的「—」兜底'
  return ''
}
function failureOf(fn: () => void): string {
  try { fn(); return '' } catch (e) { return (e as Error).message }
}

const BODY = bodyOf(SRC)

describe('R567 文件空间更新时间展示', () => {
  it('基线：函数可定位，表格与抽屉都接线', () => {
    expect(BODY.length).toBeGreaterThan(0)
    expect(SRC).toContain('{{ fileTimeText(f) }}')
    expect(drawerGuard(SRC)).toBe('')
  })

  it('① 微秒 + 时区后缀渲染成分钟级', () => {
    expect(renderWith(BODY, { updateTime: '2026-12-10 23:40:52.386302+08' })).toBe('2026-12-10 23:40')
  })

  it('② 空串渲染「—」', () => {
    expect(renderWith(BODY, { updateTime: '' })).toBe('—')
  })

  it('③ 纯空白串渲染「—」', () => {
    expect(renderWith(BODY, { updateTime: '   ' })).toBe('—')
  })

  it('④ uploadTime 回落仍生效', () => {
    expect(renderWith(BODY, { updateTime: null, uploadTime: '2026-12-02 08:00:00' })).toBe('2026-12-02 08:00')
  })

  it('⑤反证：表达式改回原样直出 → 微秒断言红', () => {
    const mutated = BODY.replace("return raw ? formatBusinessDateTime(raw) : '—'", "return String(row.updateTime ?? row.uploadTime ?? '—')")
    expect(mutated).not.toBe(BODY)
    const failure = failureOf(() => expect(renderWith(mutated, { updateTime: '2026-12-10 23:40:52.386302+08' })).toBe('2026-12-10 23:40'))
    expect(failure).toContain("expected '2026-12-10 23:40:52.386302+08' to be '2026-12-10 23:40'")
  })

  it('⑥反证：空串分支改回原样返回 → 空白断言红', () => {
    const mutated = BODY.replace("return raw ? formatBusinessDateTime(raw) : '—'", "return raw ? formatBusinessDateTime(raw) : String(row.updateTime ?? row.uploadTime ?? '')")
    expect(mutated).not.toBe(BODY)
    const failure = failureOf(() => expect(renderWith(mutated, { updateTime: '' })).toBe('—'))
    expect(failure).toContain("expected '' to be '—'")
  })

  it('⑦反证：抽屉改回直出 → 抽屉守卫红', () => {
    const mutated = SRC.replace("selectedFile ? fileTimeText(selectedFile) : '—'", "String(selectedFile.updateTime ?? selectedFile.uploadTime ?? '—')")
    expect(mutated).not.toBe(SRC)
    expect(drawerGuard(mutated)).toBe('抽屉更新时间未走 fileTimeText')
  })
})
