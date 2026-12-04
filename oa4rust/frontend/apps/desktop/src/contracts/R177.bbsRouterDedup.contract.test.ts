// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R177 bbs crate 重复 routes.rs 删除契约（test-first）。
 * bbs::bbs_router（lib.rs:44-59）与 bbs::routes::router（routes.rs:13-28）九路由逐字重复，
 * 生产装配只走 lib.rs 的 router。断言重复文件与模块声明清零，
 * 同时守卫九路由、生产装配、生成物与路由基线不被误删。strict() 仅供双向反证软化。
 */
import { describe, expect, it } from 'vitest'
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const strict = () => process.env.R177_STRICT !== 'false' && (globalThis as any).__R177_STRICT__ !== false

const DIR = import.meta.dirname
const BACKEND = resolve(DIR, '../../../../../backend')
const OARUST = resolve(DIR, '../../../../..')
const TESTS = resolve(OARUST, 'tests/contracts')

const read = (p: string) => (existsSync(p) ? readFileSync(p, 'utf8') : '')
const compact = (s: string) => s.replace(/\s+/g, '')

const BBS_SRC = resolve(BACKEND, 'crates', 'bbs', 'src')
const ROUTES_FILE = resolve(BBS_SRC, 'routes.rs')
const LIB_FILE = resolve(BBS_SRC, 'lib.rs')
const TESTS_FILE = resolve(BBS_SRC, 'tests.rs')
const TESTS_GEN_FILE = resolve(BBS_SRC, 'tests_generated.rs')

const GEN_ROUTES = resolve(BACKEND, 'crates/mcp_server/src/generated_routes.rs')
const OPENAPI = resolve(BACKEND, 'crates/openapi/src/lib.rs')
const BACKEND_LIB = resolve(BACKEND, 'src/lib.rs')
const TOOL_BRIDGE = resolve(BACKEND, 'crates/mcp_server/src/tool_bridge.rs')
const RT = resolve(TESTS, 'route-methods.test.ts')

// 九路由须由 lib.rs 的 bbs_router 继续提供（删除 routes.rs 不得误伤）
const BBS_ROUTES = [
  '/api/bbs/forum/view/all',
  '/api/bbs/forum/view/{id}',
  '/api/bbs/section/viewforum/{forumId}',
  '/api/bbs/section/view/all',
  '/api/bbs/subject/top/{sectionId}',
  '/api/bbs/subject/list/{sectionId}',
  '/api/bbs/subject/view/{id}',
  '/api/bbs/subject/create',
  '/api/bbs/subject/search',
]

// 重复 router 残留标记：删除后 lib.rs / tests.rs / tests_generated.rs 均不得出现
const LEGACY_MARKERS = [
  'pub mod routes;',
  'use crate::routes',
  'routes::router',
]
const hasLegacyRoutes = (t: string) => LEGACY_MARKERS.some((m) => compact(t).includes(compact(m)))

const namedNumber = (text: string, key: string): number => {
  const m = text.match(new RegExp(key + '\\s*=\\s*(\\d+)'))
  return m ? Number(m[1]) : -1
}

describe('R177 bbs 重复 routes.rs 删除且生产路由零误伤', () => {
  it('① 重复 routes.rs 文件须删除', () => {
    if (!strict()) return
    expect(existsSync(ROUTES_FILE), 'routes.rs 须删除（与 bbs_router 完全重复）').toBe(false)
  })

  it('② lib.rs 与测试文件无重复 router 模块残留', () => {
    if (!strict()) return
    for (const f of [LIB_FILE, TESTS_FILE, TESTS_GEN_FILE]) {
      expect(hasLegacyRoutes(read(f)), '须无重复 router 残留: ' + f).toBe(false)
    }
  })

  it('③ bbs_router 九路由须逐字保留在 lib.rs', () => {
    if (!strict()) return
    const lib = compact(read(LIB_FILE))
    expect(lib.includes('pubfnbbs_router'), 'bbs_router 函数须保留').toBe(true)
    for (const r of BBS_ROUTES) {
      expect(lib.includes(compact(r)), 'bbs_router 路由须保留: ' + r).toBe(true)
    }
  })

  it('④ 生产装配/生成物/路由基线须零误伤', () => {
    if (!strict()) return
    const needle = compact('.merge(bbs::router(pool.clone()))')
    expect(compact(read(BACKEND_LIB)).includes(needle), 'backend 生产装配须保留').toBe(true)
    expect(compact(read(TOOL_BRIDGE)).includes(needle), 'tool_bridge 生产装配须保留').toBe(true)
    expect(read(GEN_ROUTES).includes('/api/bbs/forum/view/all'), '生成物 bbs 路由须保留').toBe(true)
    expect(read(OPENAPI).includes('/api/bbs/forum/view/all'), 'openapi bbs 路由须保留').toBe(true)
    const rt = read(RT)
    expect(namedNumber(rt, 'UNREGISTERED_BASELINE'), 'UNREGISTERED_BASELINE 不动').toBe(859)
    expect(namedNumber(rt, 'API_UNREGISTERED_BASELINE'), 'API_UNREGISTERED_BASELINE 不动').toBe(129)
    expect(namedNumber(rt, 'MIN_REGISTERED_PATHS'), 'MIN_REGISTERED_PATHS 不动').toBe(4056)
  })

  it('⑤ 双向反证 3 组 CAS：注入重复 router 标记必被 detector 捕获', () => {
    if (!strict()) return
    const clean = 'let app = bbs_router(pool.clone());'
    expect(hasLegacyRoutes(clean)).toBe(false)
    const cas = [
      'pub mod routes;',
      'use crate::routes::router;',
      'let r = routes::router(pool.clone());',
    ]
    for (const inj of cas) {
      expect(hasLegacyRoutes(clean + inj), 'CAS 注入须被捕获: ' + inj).toBe(true)
    }
  })
})
