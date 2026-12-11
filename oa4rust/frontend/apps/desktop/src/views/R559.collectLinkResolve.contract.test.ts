// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R559（t180）桌面收藏页链接解析契约：
 *  - 只有绝对 http(s) URL 才渲染可点 <a>（href/title 都是原文）；
 *  - 站内相对路径（H5 写入的 /pages/... 深链）渲染为不可点纯文本，并标注「移动端页面」；
 *  - 空 url 仍显示「—」；
 *  - R525:31 的 /class="collect-link"[^>]*:title="String\(row\.url\)"/ 必须仍命中。
 * 正向 4 条 + 变异反证 3 条（每条先给基线计数，再给变异后的 passed/failed 计数与判红原因）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const VIEW = resolve(import.meta.dirname, './CollectView.vue')
const SRC = readFileSync(VIEW, 'utf8')
const R525_RE = /class="collect-link"[^>]*:title="String\(row\.url\)"/

/** #cell-url 插槽块（链接列的唯一样式来源）。 */
function urlCell(src: string): string {
  const start = src.indexOf('#cell-url')
  if (start < 0) return ''
  const end = src.indexOf('</template>', start)
  return end < 0 ? '' : src.slice(start, end)
}
function externalLine(src: string): string {
  return urlCell(src).split('\n').find((l) => l.includes('collect-link')) ?? ''
}
function internalLine(src: string): string {
  return urlCell(src).split('\n').find((l) => l.includes('collect-internal')) ?? ''
}

/** 外链分支：可点 <a>、按 http(s) 判定、href/title 为原文、新窗口打开。 */
function gExternal(src: string): void {
  const line = externalLine(src)
  if (!line) throw new Error('外链分支缺失')
  if (!line.includes('<a ')) throw new Error('外链不是可点 <a>')
  if (!line.includes('isExternalUrl(row.url)')) throw new Error('外链未按 http(s) 判定')
  if (!line.includes(':href="String(row.url)"')) throw new Error('外链缺 :href')
  if (!line.includes('target="_blank"')) throw new Error('外链缺 target=_blank')
  if (!line.includes(':title="String(row.url)"')) throw new Error('外链缺 :title')
}
/** 站内分支：不可点、必须展示原文、必须标注「移动端页面」。 */
function gInternal(src: string): void {
  const line = internalLine(src)
  if (!line) throw new Error('站内分支缺失')
  if (line.includes('<a ') || line.includes('href')) throw new Error('站内路径仍渲染为链接')
  if (!line.includes('移动端页面')) throw new Error('缺少移动端页面标注')
  if (!line.includes('{{ String(row.url) }}')) throw new Error('站内路径未展示原文')
}
/** 空值分支：仍显示破折号。 */
function gEmpty(src: string): void {
  if (!/<span v-else>—<\/span>/.test(urlCell(src))) throw new Error('空值未显示破折号')
}
/** R525:31 正则仍命中。 */
function gR525(src: string): void {
  if (!R525_RE.test(src)) throw new Error('R525:31 正则不再命中')
}

const GUARDS = [gExternal, gInternal, gEmpty, gR525]
function score(src: string): { passed: number; failed: number; reasons: string[] } {
  let passed = 0
  let failed = 0
  const reasons: string[] = []
  for (const guard of GUARDS) {
    try { guard(src); passed++ } catch (error) { failed++; reasons.push(error instanceof Error ? error.message : String(error)) }
  }
  return { passed, failed, reasons }
}

describe('R559 收藏链接解析：正向', () => {
  it('①绝对 http(s) 链接仍渲染可点 <a>，class 与 :title 同标签', () => {
    expect(() => gExternal(SRC)).not.toThrow()
    const line = externalLine(SRC)
    expect(line).toContain('class="collect-link"')
    expect(line).toMatch(/:title="String\(row\.url\)"/)
  })

  it('②站内相对路径不可点，纯文本保留原文并标注「移动端页面」', () => {
    expect(() => gInternal(SRC)).not.toThrow()
    expect(internalLine(SRC)).not.toContain('href')
  })

  it('③空 url 仍显示「—」', () => {
    expect(() => gEmpty(SRC)).not.toThrow()
  })

  it('④R525:31 正则仍命中（实跑为 true）', () => {
    expect(R525_RE.test(SRC)).toBe(true)
  })
})

describe('R559 变异反证（基线 4 passed / 0 failed）', () => {
  it('⑤把站内路径也渲染成 a → 判红', () => {
    expect(score(SRC)).toEqual({ passed: 4, failed: 0, reasons: [] })
    const mutated = SRC.replace(internalLine(SRC), '<a :href="String(row.url)" class="collect-internal" :title="String(row.url)"><span class="collect-internal__tag">移动端页面</span>{{ String(row.url) }}</a>')
    expect(mutated).not.toBe(SRC)
    const after = score(mutated)
    expect({ passed: after.passed, failed: after.failed }).toEqual({ passed: 3, failed: 1 })
    expect(after.reasons).toEqual(['站内路径仍渲染为链接'])
  })

  it('⑥去掉「移动端页面」标注 → 判红', () => {
    const mutated = SRC.replace(internalLine(SRC), internalLine(SRC).replace('移动端页面', ''))
    expect(mutated).not.toBe(SRC)
    const after = score(mutated)
    expect({ passed: after.passed, failed: after.failed }).toEqual({ passed: 3, failed: 1 })
    expect(after.reasons).toEqual(['缺少移动端页面标注'])
  })

  it('⑦删掉 :title 表达式 → 判红', () => {
    const mutated = SRC.replace(externalLine(SRC), externalLine(SRC).replace(' :title="String(row.url)"', ''))
    expect(mutated).not.toBe(SRC)
    const after = score(mutated)
    expect({ passed: after.passed, failed: after.failed }).toEqual({ passed: 2, failed: 2 })
    expect(after.reasons).toEqual(['外链缺 :title', 'R525:31 正则不再命中'])
  })
})
