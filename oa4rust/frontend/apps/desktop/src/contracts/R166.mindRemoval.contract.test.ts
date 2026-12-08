// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R166 mind 彻底删除契约（test-first）。
 * 断言三 crate 源目录、装配点、4 类生成物、tool_bridge 悬空工具中的 mind 已清零，
 * 且路由基线下限随删除合法下调。strict() 仅供双向反证软化。
 */
import { describe, expect, it } from 'vitest'
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { resolve } from 'node:path'

const strict = () => process.env.R166_STRICT !== 'false' && (globalThis as any).__R166_STRICT__ !== false

const DIR = import.meta.dirname
const BACKEND = resolve(DIR, '../../../../../backend')
const OARUST = resolve(DIR, '../../../../..')
const TESTS = resolve(OARUST, 'tests/contracts')

const read = (p: string) => (existsSync(p) ? readFileSync(p, 'utf8') : '')
const compact = (s: string) => s.replace(/\s+/g, '')

const MARKERS = [
  'pub use mind;',
  'pub use mind_assemble_control;',
  'pub use mind_core_entity;',
  '.merge(mind::router',
  '.merge(mind_assemble_control::router',
  '.merge(mind_core_entity::router',
  'name: "mind_map_list"',
  'name: "mind_map_create"',
  'name: "mind_assemble_list"',
  'name: "mind_core_list"',
  '"/mind',
  "'/mind",
  'tag = "mind"',
  'parity__mind',
  '"crates/mind"',
  '"mind",',
  'mind = { path',
]
const hasMind = (t: string) => MARKERS.some((m) => compact(t).includes(compact(m)))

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

const CRATES = ['mind', 'mind_assemble_control', 'mind_core_entity'].map((c) =>
  resolve(BACKEND, 'crates', c),
)

describe('R166 mind 彻底删除且生成物与源同步', () => {
  it('① 三 crate 源目录删除且装配点清零', () => {
    if (!strict()) return
    for (const c of CRATES) {
      // git 不跟踪空目录：ops_remove 删文件后残留空目录属工作树 artifact，
      // 提交后自然消失；只断言无残留文件（空子目录不算）。
      const left = existsSync(c)
        ? readdirSync(c, { recursive: true, withFileTypes: true })
            .filter((e) => e.isFile())
            .map((e) => e.name)
        : []
      expect(left, 'crate 源须删除干净: ' + c).toEqual([])
    }
    for (const f of SOURCE_FILES) {
      expect(hasMind(read(f)), '装配点须无 mind 引用: ' + f).toBe(false)
    }
  })

  it('② 4 类生成物 mind 清零', () => {
    if (!strict()) return
    for (const f of GENERATED) {
      expect(hasMind(read(f)), '生成物须无 mind: ' + f).toBe(false)
    }
  })

  it('③ tool_bridge 4 工具清零且路由基线合法下调', () => {
    if (!strict()) return
    const tb = read(resolve(BACKEND, 'crates/mcp_server/src/tool_bridge.rs'))
    for (const t of ['mind_map_list', 'mind_map_create', 'mind_assemble_list', 'mind_core_list']) {
      expect(tb.includes(t), 'tool_bridge 不得残留 ' + t).toBe(false)
    }
    const rt = read(resolve(TESTS, 'route-methods.test.ts'))
    const m = rt.match(/MIN_REGISTERED_PATHS\s*=\s*(\d+)/)
    expect(m, '须能读到 MIN_REGISTERED_PATHS').toBeTruthy()
    const min = Number((m as any)[1])
    expect(min, '基线须从 4170 合法下调').toBeLessThan(4170)
    // 裁撤非 OA 功能后 fixture 由 4052 降至 2774，下限连降防伪造。
    expect(min, '基线不得过低').toBeGreaterThan(2500)
    const fx = read(resolve(TESTS, 'backend-route-methods.fixture.ts'))
    const keys = (fx.match(/^\s{2}'\//gm) || []).length
    expect(keys, 'fixture 路径数须 >= 下调后基线').toBeGreaterThanOrEqual(min)
  })

  it('④ 双向反证 3 组 CAS：注入 mind 标记必被 detector 捕获', () => {
    if (!strict()) return
    const clean = 'let x = 1'
    expect(hasMind(clean)).toBe(false)
    const cas = [
      'pub use mind;',
      'name: "mind_map_list",',
      "'/mind/foo': ['GET'],",
    ]
    for (const inj of cas) {
      expect(hasMind(clean + inj), 'CAS 注入须被捕获: ' + inj).toBe(true)
    }
  })

  it('⑤ 前端生产零消费保持（mindApi 无定义/导出）', () => {
    if (!strict()) return
    const api = read(resolve(OARUST, 'frontend/packages/apis/src/index.ts'))
    expect(api.includes('mindApi')).toBe(false)
  })
})
