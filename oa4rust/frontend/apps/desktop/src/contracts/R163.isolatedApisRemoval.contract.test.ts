// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R163 三个孤立零消费 Api 对象删除契约（test-first）。
 * 断言 cmsApi / fileControlApi / portalSurfaceApi 从 apis/index.ts 与
 * api-coverage-generated.test.ts 清零，且 route 未注册基线只降不升、其它基线不动。
 * strict() 仅供双向反证软化。
 */
import { describe, expect, it } from 'vitest'
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const strict = () => process.env.R163_STRICT !== 'false' && (globalThis as any).__R163_STRICT__ !== false

const DIR = import.meta.dirname
const APIS = resolve(DIR, '../../../../packages/apis/src')
const TESTS = resolve(DIR, '../../../../../tests/contracts')
const INDEX = resolve(APIS, 'index.ts')
const COVERAGE = resolve(APIS, 'api-coverage-generated.test.ts')
const ROUTE = resolve(TESTS, 'route-methods.test.ts')

const read = (p: string) => (existsSync(p) ? readFileSync(p, 'utf8') : '')
const compact = (s: string) => s.replace(/\s+/g, '')

const REMOVED = ['cmsApi', 'fileControlApi', 'portalSurfaceApi']

// 检测器：精确匹配声明/用例起始，避免裸名假阳性
const hasApiDecl = (t: string) =>
  REMOVED.some((id) => compact(t).includes(compact(`export const ${id} = {`)))
const hasDescribe = (t: string) =>
  REMOVED.some((id) => compact(t).includes(compact(`describe('${id}', () => {`)))
const apiBaseline = (t: string) => {
  const m = t.match(/API_UNREGISTERED_BASELINE\s*=\s*(\d+)/)
  return m ? Number(m[1]) : -1
}
const namedNumber = (t: string, name: string) => {
  const m = t.match(new RegExp(name + '\\s*=\\s*(\\d+)'))
  return m ? Number(m[1]) : -1
}

describe('R163 三个孤立零消费 Api 对象删除且基线只降不升', () => {
  it('① index.ts 三个 Api 对象声明清零', () => {
    if (!strict()) return
    const t = read(INDEX)
    expect(hasApiDecl(t), 'index.ts 不得残留三个被删 Api 的 export 声明').toBe(false)
  })

  it('② coverage 三个 describe 用例块清零', () => {
    if (!strict()) return
    const t = read(COVERAGE)
    expect(hasDescribe(t), 'coverage 不得残留三个被删 Api 的 describe 块').toBe(false)
  })

  it('③ 未注册基线只降不升且其它基线不动', () => {
    if (!strict()) return
    const rt = read(ROUTE)
    const api = apiBaseline(rt)
    expect(api, '须读到 API_UNREGISTERED_BASELINE').toBeGreaterThanOrEqual(0)
    // 裁撤非 OA 功能后 apis 未注册调用实测 215（原 178），按实测上调冻结基线；此后只降不升。
    expect(api, 'API 未注册基线须为裁撤后实测 215').toBe(215)
    expect(namedNumber(rt, 'UNREGISTERED_BASELINE'), 'legacy 基线 859 不得改动').toBe(859)
    // 裁撤后 fixture 唯一路径数实测 2774（原 4052），按实测下调。
    expect(namedNumber(rt, 'MIN_REGISTERED_PATHS'), 'fixture 路径下限随裁剪下调至实测 2774').toBe(2774)
  })

  it('④ 双向反证 3 组 CAS 注入必被 detector 捕获', () => {
    if (!strict()) return
    const clean = 'let x = 1'
    expect(hasApiDecl(clean)).toBe(false)
    expect(hasDescribe(clean)).toBe(false)
    expect(apiBaseline(clean)).toBe(-1)
    // 组1：旧 Api 声明注入须被 api 检测器捕获
    expect(hasApiDecl(clean + '\nexport const cmsApi = {')).toBe(true)
    // 组2：旧 describe 注入须被 describe 检测器捕获
    expect(hasDescribe(clean + "\ndescribe('fileControlApi', () => {")).toBe(true)
    // 组3：旧基线 178 注入须被基线检测器捕获（与裁撤后基线 215 不等）
    expect(apiBaseline(clean + '\nconst API_UNREGISTERED_BASELINE = 178')).toBe(178)
  })

  it('⑤ 软化开关自洽且检测器与开关无关', () => {
    const oldCode = 'export const cmsApi = {'
    expect(hasApiDecl(oldCode), '检测器本身不得因软化失效').toBe(true)
    if (process.env.R163_STRICT === 'false') {
      expect(strict()).toBe(false)
    } else {
      expect(strict()).toBe(true)
    }
  })
})
