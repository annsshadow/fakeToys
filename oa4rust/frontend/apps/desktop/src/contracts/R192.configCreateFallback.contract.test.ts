// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R192 config_create 兼容导出 config 字段契约（test-first）。
 * ConfigDesigner 导出对象用 config 键承载配置内容，但后端 config_create
 * 只读 value 键，导致导出的 JSON 重新导入后存空串、重载显示空 {}。
 * 本契约行为级读源码精确定位 config_create 函数体，断言 value 读取
 * 先取 value、缺失时 fallback 到 config，且 as_str/NULL 兜底链完整。
 * strict() 仅供双向反证软化。
 */
import { describe, expect, it } from 'vitest'
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const strict = () => process.env.R192_STRICT !== 'false' && (globalThis as any).__R192_STRICT__ !== false

const DIR = import.meta.dirname
const LIB = resolve(DIR, '../../../../../backend/crates/console/src/lib.rs')

const read = (p: string) => (existsSync(p) ? readFileSync(p, 'utf8') : '')
const compact = (s: string) => s.replace(/\s+/g, '')

/** 精确定位 config_create handler 函数体（到下一个顶层 fn 声明） */
const configCreateBody = (src: string) => {
  const start = src.indexOf('pub async fn config_create(')
  if (start < 0) return ''
  const rest = src.slice(start)
  const nxt = rest.search(/\n(?:pub\s+)?(?:async\s+)?fn\s/)
  return nxt < 0 ? rest : rest.slice(0, nxt)
}

/** value 读取含 config 兜底 */
const hasConfigFallback = (body: string) => compact(body).includes('.or_else(||payload.get("config"))')

/** value 优先 + 完整 as_str/NULL 兜底链 */
const VALUE_FALLBACK = /letvalue=payload\.get\("value"\)\.or_else\(\|\|payload\.get\("config"\)\)\.and_then\(\|v\|v\.as_str\(\)\)\.unwrap_or_default\(\)\.to_string\(\)/
const valueFirst = (body: string) => VALUE_FALLBACK.test(compact(body))

/** 不能是 config 优先（应保持 value 优先向后兼容） */
const CONFIG_FIRST = /letvalue=payload\.get\("config"\)\.or_else\(\|\|payload\.get\("value"\)\)/
const notConfigFirst = (body: string) => !CONFIG_FIRST.test(compact(body))

describe('R192 config_create 补 config fallback：value 优先 + config 兜底', () => {
  it('① value 读取已含 .or_else(|| payload.get("config")) 兜底', () => {
    if (!strict()) return
    const src = read(LIB)
    expect(src.length, 'lib.rs 须可读').toBeGreaterThan(0)
    const body = configCreateBody(src)
    expect(body.length, '须定位到 config_create 函数体').toBeGreaterThan(0)
    expect(body, '须定位 config_create handler').toContain('pub async fn config_create(')
    expect(hasConfigFallback(body), 'value 读取须含 config 兜底').toBe(true)
  })

  it('② value 优先且 as_str/NULL 兜底/转字符串链完整', () => {
    if (!strict()) return
    const body = configCreateBody(read(LIB))
    expect(valueFirst(body), '须先取 value 再 fallback config 且链完整').toBe(true)
    expect(notConfigFirst(body), '不得改为 config 优先').toBe(true)
  })

  it('③ 双向反证 3 组 CAS：旧/错位状态必被检测器判失败', () => {
    if (!strict()) return
    const good = 'let value = payload.get("value").or_else(|| payload.get("config")).and_then(|v| v.as_str()).unwrap_or_default().to_string();'
    const oldOnly = 'let value = payload.get("value").and_then(|v| v.as_str()).unwrap_or_default().to_string();'
    const configFirst = 'let value = payload.get("config").or_else(|| payload.get("value")).and_then(|v| v.as_str()).unwrap_or_default().to_string();'
    const noFallback = 'let value = payload.get("value").and_then(|v| v.as_str()).to_string();'
    expect(hasConfigFallback(good)).toBe(true)
    expect(valueFirst(good)).toBe(true)
    expect(hasConfigFallback(oldOnly), 'CAS1: 旧只读 value 须判失败').toBe(false)
    expect(notConfigFirst(configFirst), 'CAS2: config 优先须判失败').toBe(false)
    expect(valueFirst(noFallback), 'CAS3: 缺 NULL 兜底须判失败').toBe(false)
  })

  it('④ 软化开关自洽：R192_STRICT=false 时全部断言跳过', () => {
    if (!strict()) {
      expect(strict()).toBe(false)
      return
    }
    expect(strict()).toBe(true)
  })
})
