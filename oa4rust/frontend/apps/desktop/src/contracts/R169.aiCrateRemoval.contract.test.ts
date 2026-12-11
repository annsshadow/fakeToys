// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R169 ai 三 crate 生产零消费彻底删除契约（test-first）。
 * 断言三 crate 源目录、装配点、4 类生成物、tool_bridge 悬空工具中的 ai 已清零，
 * 且路由基线下限随删除合法下调。strict() 仅供双向反证软化。
 */
import { describe, expect, it } from 'vitest'
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { resolve } from 'node:path'

const strict = () => process.env.R169_STRICT !== 'false' && (globalThis as any).__R169_STRICT__ !== false

const DIR = import.meta.dirname
const BACKEND = resolve(DIR, '../../../../../backend')
const OARUST = resolve(DIR, '../../../../..')
const TESTS = resolve(OARUST, 'tests/contracts')

const read = (p: string) => (existsSync(p) ? readFileSync(p, 'utf8') : '')
const compact = (s: string) => s.replace(/\s+/g, '')

const MARKERS = [
  'pub use ai;',
  'pub use ai_assemble_control;',
  'pub use ai_core_entity;',
  '.merge(ai::router',
  '.merge(ai_assemble_control::router',
  '.merge(ai_core_entity::router',
  'name: "ai_chat"',
  'name: "ai_assemble_config"',
  'name: "ai_core_list"',
  '"/ai',
  "'/ai",
  'tag = "ai"',
  'parity__ai',
  '"crates/ai"',
  '"ai",',
  'ai = { path',
]
const hasAi = (t: string) => MARKERS.some((m) => compact(t).includes(compact(m)))

// R8-E/R169 精确豁免：公告域是 search crate 的真实注册业务端点（x_ai_ann，migration 096），
// 属公告业务而非被删的 ai 三 crate 残留；t145 在 ann/list 之外新增 ann/create 与 ann/delete。
// t196 又新增 ann/update（公告编辑），同属公告业务。
// 删除会破坏正常业务，故仅在判定前精确剔除这几个合法字面，其余 marker 与断言保持原样。
const ANN_BUSINESS = [
  '/ai/assemble/control/ann/list',
  '/ai/assemble/control/ann/create',
  '/ai/assemble/control/ann/update',
  '/ai/assemble/control/ann/delete/',
]
const stripBusinessExempt = (t: string) =>
  ANN_BUSINESS.reduce((acc, literal) => acc.split(literal).join(''), t)

const SOURCE_FILES = [
  'backend/src/lib.rs',
  'backend/src/pub_uses.rs',
  'backend/Cargo.toml',
  'backend/crates/mcp_server/Cargo.toml',
  'backend/Cargo.lock',
  'backend/crates/mcp_server/src/tool_bridge.rs',
].map((p) => resolve(OARUST, p))

const GENERATED = [
  'backend/crates/mcp_server/src/generated_routes.rs',
  'backend/crates/openapi/src/lib.rs',
  'backend/crates/parity/src/generated_tests.rs',
  'tests/contracts/backend-route-methods.fixture.ts',
  'tests/contracts/backend-registered-routes.fixture.ts',
].map((p) => resolve(OARUST, p))

const CRATES = ['ai', 'ai_assemble_control', 'ai_core_entity'].map((c) =>
  resolve(BACKEND, 'crates', c),
)

const viewFiles = () => {
  const root = resolve(OARUST, 'frontend/apps/desktop/src/views')
  if (!existsSync(root)) return [] as string[]
  const out: string[] = []
  const walk = (dir: string) => {
    for (const e of readdirSync(dir, { withFileTypes: true })) {
      const p = resolve(dir, e.name)
      if (e.isDirectory()) walk(p)
      else if (e.isFile() && (e.name.endsWith('.vue') || e.name.endsWith('.ts'))) out.push(p)
    }
  }
  walk(root)
  return out
}

describe('R169 ai 三 crate 生产零消费彻底删除且生成物与源同步', () => {
  it('① 三 crate 源目录删除且装配点清零', () => {
    if (!strict()) return
    for (const c of CRATES) {
      const left = existsSync(c)
        ? readdirSync(c, { recursive: true, withFileTypes: true })
            .filter((e) => e.isFile())
            .map((e) => e.name)
        : []
      expect(left, 'crate 源须删除干净: ' + c).toEqual([])
    }
    for (const f of SOURCE_FILES) {
      expect(hasAi(read(f)), '装配点须无 ai 引用: ' + f).toBe(false)
    }
  })

  it('② 4 类生成物 ai 清零', () => {
    if (!strict()) return

    for (const f of GENERATED) {
      expect(hasAi(stripBusinessExempt(read(f))), '生成物须无 ai: ' + f).toBe(false)
    }
  })

  it('③ tool_bridge ai 工具清零且路由基线合法下调', () => {
    if (!strict()) return
    const tb = read(resolve(BACKEND, 'crates/mcp_server/src/tool_bridge.rs'))
    for (const t of ['ai_chat', 'ai_assemble_config', 'ai_core_list']) {
      expect(tb.includes(t), 'tool_bridge 不得残留 ' + t).toBe(false)
    }
    const rt = read(resolve(TESTS, 'route-methods.test.ts'))
    const m = rt.match(/MIN_REGISTERED_PATHS\s*=\s*(\d+)/)
    expect(m, '须能读到 MIN_REGISTERED_PATHS').toBeTruthy()
    const min = Number((m as any)[1])
    expect(min, '基线须从 4131 合法下调').toBeLessThan(4131)
    // 裁撤非 OA 功能后 fixture 由 4052 降至 2774，下限连降防伪造。
    expect(min, '基线不得过低').toBeGreaterThan(2500)
    const fx = read(resolve(TESTS, 'backend-route-methods.fixture.ts'))
    const keys = (fx.match(/^\s{2}'\//gm) || []).length
    expect(keys, 'fixture 路径数须 >= 下调后基线').toBeGreaterThanOrEqual(min)
  })

  it('④ 双向反证 3 组 CAS：注入 ai 标记必被 detector 捕获', () => {
    if (!strict()) return
    const clean = 'let x = 1'
    expect(hasAi(clean)).toBe(false)
    const cas = [
      'pub use ai;',
      'name: "ai_chat",',
      "'/ai/foo': ['GET'],",
    ]
    for (const inj of cas) {
      expect(hasAi(clean + inj), 'CAS 注入须被捕获: ' + inj).toBe(true)
    }
  })

  it('⑤ 桌面生产视图零 /ai 消费（apis 死定义本轮 Out of scope）', () => {
    if (!strict()) return
    const files = viewFiles().filter((f) => !f.endsWith('.test.ts'))
    for (const f of files) {
      expect(stripBusinessExempt(read(f)).includes('/ai'), '视图须无 /ai 消费: ' + f).toBe(false)
    }
  })
})
