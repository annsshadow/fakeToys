// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R157 preview crate 生产零消费彻底删除契约（test-first）。
 * 断言 crate 源目录、装配点、4 类生成物中的 preview 路由已清零，
 * 且路由基线下限随删除合法下调。strict() 仅供双向反证软化。
 */
import { describe, expect, it } from 'vitest'
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const strict = () => process.env.R157_STRICT !== 'false' && (globalThis as any).__R157_STRICT__ !== false

const DIR = import.meta.dirname
const BACKEND = resolve(DIR, '../../../../../backend')
const OARUST = resolve(DIR, '../../../../..')
const TESTS = resolve(OARUST, 'tests/contracts')

const read = (p: string) => (existsSync(p) ? readFileSync(p, 'utf8') : '')
const compact = (s: string) => s.replace(/\s+/g, '')

// 精确标记：避免裸 "preview" 命中 wasi-snapshot-preview1 / mobilepreview / fileinfo preview pdf 等假阳性
const MARKERS = [
  'preview = { path',
  '"crates/preview"',
  'name = "preview"',
  '"preview",',
  '"/preview/convert"',
  "'/preview/convert'",
  '"/preview/upload"',
  "'/preview/upload'",
  'tag = "preview"',
  'preview_route',
  'parity__preview',
]
const hasPreview = (t: string) => MARKERS.some((m) => compact(t).includes(compact(m)))

const ASSEMBLY = [
  'backend/Cargo.toml',
  'backend/Cargo.lock',
  'backend/crates/mcp_server/Cargo.toml',
  'backend/crates/mcp_server/src/tool_bridge.rs',
].map((p) => resolve(OARUST, p))

const GENERATED = [
  'backend/crates/mcp_server/src/generated_routes.rs',
  'backend/crates/openapi/src/lib.rs',
  'tests/contracts/backend-route-methods.fixture.ts',
  'tests/contracts/backend-registered-routes.fixture.ts',
].map((p) => resolve(OARUST, p))

const CRATE_DIR = resolve(BACKEND, 'crates', 'preview')
const CRATE_FILES = ['Cargo.toml', 'src/lib.rs', 'src/tests_generated.rs'].map((p) =>
  resolve(CRATE_DIR, p),
)

describe('R157 preview crate 生产零消费彻底删除且生成物与源同步', () => {
  it('① preview crate 三文件删除且装配点清零', () => {
    if (!strict()) return
    for (const f of CRATE_FILES) {
      expect(existsSync(f), 'crate 文件须删除: ' + f).toBe(false)
    }
    for (const f of ASSEMBLY) {
      expect(hasPreview(read(f)), '装配点须无 preview 引用: ' + f).toBe(false)
    }
  })

  it('② 4 类生成物 preview 路由清零', () => {
    if (!strict()) return
    for (const f of GENERATED) {
      expect(hasPreview(read(f)), '生成物须无 preview 路由: ' + f).toBe(false)
    }
  })

  it('③ 路由基线合法下调且 fixture 路径数不低于基线', () => {
    if (!strict()) return
    const rt = read(resolve(TESTS, 'route-methods.test.ts'))
    const m = rt.match(/MIN_REGISTERED_PATHS\s*=\s*(\d+)/)
    expect(m, '须能读到 MIN_REGISTERED_PATHS').toBeTruthy()
    const min = Number((m as any)[1])
    expect(min, '基线须从 4058 合法下调').toBeLessThan(4058)
    // 裁撤 preview/mind/ai 等非 OA 功能后 fixture 由 4052 降至 2774，下限连降防伪造。
    expect(min, '基线不得过低').toBeGreaterThan(2500)
    const fx = read(resolve(TESTS, 'backend-route-methods.fixture.ts'))
    const keys = (fx.match(/^\s{2}'\//gm) || []).length
    expect(keys, 'fixture 路径数须 >= 下调后基线').toBeGreaterThanOrEqual(min)
  })

  it('④ 双向反证 3 组 CAS：注入 preview 标记必被 detector 捕获', () => {
    if (!strict()) return
    const clean = 'let x = 1'
    expect(hasPreview(clean)).toBe(false)
    const cas = [
      'preview = { path = "crates/preview" }',
      'path: "/preview/upload",',
      "'/preview/convert': ['POST'],",
    ]
    for (const inj of cas) {
      expect(hasPreview(clean + inj), 'CAS 注入须被捕获: ' + inj).toBe(true)
    }
  })

  it('⑤ tool_bridge 与 mcp_server 依赖无悬空 preview 工具', () => {
    if (!strict()) return
    const tb = read(resolve(BACKEND, 'crates/mcp_server/src/tool_bridge.rs'))
    const mc = read(resolve(BACKEND, 'crates/mcp_server/Cargo.toml'))
    expect(tb.includes('preview'), 'tool_bridge 不得残留 preview 工具').toBe(false)
    expect(mc.includes('preview'), 'mcp_server 依赖不得残留 preview').toBe(false)
  })
})
