// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readdirSync, readFileSync, statSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { REGISTERED_BACKEND_ROUTES } from './backend-registered-routes.fixture'

/**
 * Desktop endpoint contract guard.
 *
 * 采集来源：desktop src 全部 .ts/.vue（不含测试）+ packages/apis/src/domainFacades.ts。
 * 只采集 api/mapi.get|post|put|delete|patch|upload(...) 与 createRequest('...') 的首参字面量，
 * 模板变量 ${...} 归一为 {}。每个采到的端点 OK 当且仅当满足其一：
 *   (a) 与 REGISTERED_BACKEND_ROUTES 段级匹配（数字段、{...}/{...} 段 → *）；
 *   (b) 在 KNOWN_BACKEND_GAPS 中显式声明（后端确实未注册，附理由，不虚构）；
 *   (c) 在 FIXTURE_GAPS 中（后端已注册但路由快照 fixture 缺该条，附源码证据）。
 * 自检：采集数必须 >= MIN_COLLECTED_ENDPOINTS，否则直接失败。
 * 2026-12-10（t11）之前本守卫的采集正则是 /\/api\/[A-Za-z0-9_\-/{}$.]+/g，而 desktop src
 * 里 "/api/" 字面量为 0，collect 恒为空、断言 toEqual([]) 永远通过——从未校验过任何端点。
 * 现改为与 mobile-endpoints.test.ts 同型的「调用首参」采集，并加数量自检，杜绝再次空转。
 */

// 后端确实未注册、但前端仍有调用的遗留表面：必须逐条写明理由。
const KNOWN_BACKEND_GAPS: string[] = [
  // domainFacades.ts listApplications：后端未注册该路径（program 路由只有带子段的注册形态），
  // 无替代端点；待后端补齐 program application 列表路由后删除本项。
  '/program/application/list',
]

// 后端已注册（见理由中的源码行），但 backend-registered-routes.fixture.ts 快照缺该路由。
// 该 fixture 由 backend/scripts/gen_mcp_tools.py 生成；重新生成并确认后应删除本项。
const FIXTURE_GAPS: string[] = [
  // u2_router.rs:16 已注册 PUT /org/team/leader（t1 团队写路由），但 backend-registered-routes.fixture.ts
  // 快照仍是旧生成结果；重新生成 fixture 并确认后删除本项。
  '/org/team/leader',
]

// 采集下限：当前真实采集约数百条；低于此值说明采集逻辑又坏了（空转/正则失效），直接失败。
const MIN_COLLECTED_ENDPOINTS = 100

const desktopSrcRoot = resolve(import.meta.dirname, '../../frontend/apps/desktop/src')
const facadeSource = resolve(import.meta.dirname, '../../frontend/packages/apis/src/domainFacades.ts')

function walkFiles(dir: string, out: string[]): void {
  for (const name of readdirSync(dir)) {
    const full = resolve(dir, name)
    const st = statSync(full)
    if (st.isDirectory()) walkFiles(full, out)
    else if (/\.(ts|vue)$/.test(name) && !name.endsWith('.test.ts')) out.push(full)
  }
}

/** 跳过 ${...} 表达式（括号配对，字符串/模板内不计数）。返回 '}' 之后的位置。 */
function skipBraced(s: string, i: number): number {
  let depth = 1
  while (i < s.length) {
    const c = s[i]!
    if (c === "'" || c === '"') {
      i = skipQuoted(s, i, c)
      continue
    }
    if (c === '`') {
      i = skipTemplate(s, i)
      continue
    }
    if (c === '{') depth++
    if (c === '}' && --depth === 0) return i + 1
    i++
  }
  return i
}
function skipQuoted(s: string, i: number, q: string): number {
  i++
  while (i < s.length) {
    if (s[i] === '\\') { i += 2; continue }
    if (s[i] === q) return i + 1
    i++
  }
  return i
}
function skipTemplate(s: string, i: number): number {
  i++
  while (i < s.length) {
    const c = s[i]!
    if (c === '\\') { i += 2; continue }
    if (c === '`') return i + 1
    if (c === '$' && s[i + 1] === '{') { i = skipBraced(s, i + 2); continue }
    i++
  }
  return i
}

/**
 * 解析调用首参的字符串字面量（支持 'a' + '/b' 拼接与模板字符串），返回归一化路径；
 * 变量/表达式开头无法静态解析时返回 null。
 */
function firstStringArg(text: string, from: number): string | null {
  let i = from
  let out = ''
  while (i < text.length) {
    const c = text[i]!
    if (/\s/.test(c)) { i++; continue }
    if (c === "'" || c === '"') {
      i++
      while (i < text.length && text[i] !== c) {
        if (text[i] === '\\') { out += text[i + 1] ?? ''; i += 2 } else { out += text[i]; i++ }
      }
      i++
    } else if (c === '`') {
      i++
      while (i < text.length && text[i] !== '`') {
        const d = text[i]!
        if (d === '\\') { out += text[i + 1] ?? ''; i += 2; continue }
        if (d === '$' && text[i + 1] === '{') { i = skipBraced(text, i + 2); out += '{}'; continue }
        out += d
        i++
      }
      i++
    } else {
      return null
    }
    let j = i
    while (j < text.length && /\s/.test(text[j]!)) j++
    if (text[j] !== '+') break
    i = j + 1
  }
  return out || null
}

function collectEndpointPaths(): string[] {
  const files: string[] = []
  walkFiles(desktopSrcRoot, files)
  files.push(facadeSource)
  const paths = new Set<string>()
  for (const file of files) {
    const text = readFileSync(file, 'utf8')
    for (const m of text.matchAll(/\b(?:mapi|api)\.(?:get|post|put|delete|patch|upload)\s*(?:<[^<>()]*>)?\s*\(/g)) {
      const arg = firstStringArg(text, m.index! + m[0].length)
      if (arg && arg.startsWith('/')) paths.add(arg.split('?')[0]!.replace(/\/+/g, '/'))
    }
    for (const m of text.matchAll(/\bcreateRequest\(\s*['"`](\/[A-Za-z0-9_\-/$.]+)/g)) paths.add(m[1]!)
  }
  return [...paths]
}

/** 候选路径段：数字段、含 {} 或 ${ 的模板段 → *。 */
function segsUsed(p: string): string[] {
  return p.toLowerCase().split('/').filter(Boolean).map((s) => (s.includes('{}') || s.includes('${') || /^\d+$/.test(s) ? '*' : s))
}
/** 注册路由段：{...} 段 → *。 */
function segsPattern(p: string): string[] {
  return p.toLowerCase().split('/').filter(Boolean).map((s) => (s.startsWith('{') ? '*' : s))
}

const REGISTERED_PATTERNS = REGISTERED_BACKEND_ROUTES.map(segsPattern)
const segm = (a: string, b: string) => a === '*' || b === '*' || a === b

function hitsRegistered(path: string): boolean {
  const c = segsUsed(path)
  return REGISTERED_PATTERNS.some((r) => r.length === c.length && r.every((s, i) => segm(s, c[i]!)))
}

function inList(list: string[], path: string): boolean {
  const c = segsUsed(path)
  return list.some((g) => {
    const r = segsUsed(g)
    return r.length === c.length && r.every((s, i) => segm(s, c[i]!))
  })
}

describe('desktop endpoints are registered or acknowledged gaps', () => {
  const used = collectEndpointPaths()

  it('collects a non-trivial number of endpoints (guards against a silently empty collector)', () => {
    expect(used.length, `collected endpoints: ${used.length}`).toBeGreaterThanOrEqual(MIN_COLLECTED_ENDPOINTS)
  })

  it('no unregistered endpoint outside KNOWN_BACKEND_GAPS / FIXTURE_GAPS', () => {
    const flagged = used.filter((p) => !hitsRegistered(p) && !inList(KNOWN_BACKEND_GAPS, p) && !inList(FIXTURE_GAPS, p))
    expect(flagged, `unacknowledged unregistered endpoints: ${flagged.join(', ')}`).toEqual([])
  })
})
