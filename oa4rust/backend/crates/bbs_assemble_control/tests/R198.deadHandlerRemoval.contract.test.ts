// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R198 BBS 零消费死 handler 删除契约（test-first）。
 * bbs_assemble_control/src/lib.rs 的 reply_filter_list_page_page_count_count 未被 routes.rs 接线，
 * 真实路由 handler 是 u2::u2_reply_filter_list（routes.rs:175-176，u2.rs:1215）。
 * 生成物 generated_routes.rs:3465 仅登记 tool_name 字面量，description 指向真实 handler。
 * strict()=false 仅软化删除断言；真实 handler/路由/生成物/基线守卫恒硬。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const LIB = resolve(import.meta.dirname, '../src/lib.rs')
const ROUTES = resolve(import.meta.dirname, '../src/routes.rs')
const U2 = resolve(import.meta.dirname, '../src/u2.rs')
const GEN = resolve(import.meta.dirname, '../../mcp_server/src/generated_routes.rs')
const RT = resolve(import.meta.dirname, '../../../../tests/contracts/route-methods.test.ts')

const strict = () => process.env.R198_STRICT !== 'false' && (globalThis as any).__R198_STRICT__ !== false
const compact = (s: string) => s.replace(/\s+/g, '')
const lib = () => readFileSync(LIB, 'utf8')
const routes = () => readFileSync(ROUTES, 'utf8')
const u2 = () => readFileSync(U2, 'utf8')
const gen = () => readFileSync(GEN, 'utf8')
const rt = () => readFileSync(RT, 'utf8')

const DEAD_NAME = 'reply_filter_list_page_page_count_count'
const hasDead = (src: string) => {
  const s = compact(src)
  return s.includes('pubasyncfn' + DEAD_NAME + '(') || s.includes('pubfn' + DEAD_NAME + '(')
}
const LIVE_FN = compact('pub async fn u2_reply_filter_list(')
const LIVE_ROUTE = compact('put(u2::u2_reply_filter_list)')
const LIVE_PATH = compact('reply/filter/list/page/{page}/count/{count}')
const GEN_TOOL = 'legacy_bbs_assemble_control_bbs_assemble_control_reply_filter_list_page_page_count_count'
const GEN_DESC = 'u2::u2_reply_filter_list handler'

describe('R198 BBS 零消费死 handler 删除', () => {
  it('死 handler 定义清零：lib.rs/routes.rs/u2.rs 不得再声明', () => {
    if (!strict()) return
    expect(hasDead(lib()), 'lib.rs 须删死 handler 定义').toBe(false)
    expect(hasDead(routes()), 'routes.rs 不得接线死 handler').toBe(false)
    expect(hasDead(u2()), 'u2.rs 不得声明死 handler').toBe(false)
  })

  it('真实 handler 零回归：u2_reply_filter_list 定义与路由注册逐字保留', () => {
    expect(compact(u2()).includes(LIVE_FN), 'u2.rs 真实 handler 定义须保留').toBe(true)
    expect(compact(routes()).includes(LIVE_PATH), '真实路由路径须保留').toBe(true)
    expect(compact(routes()).includes(LIVE_ROUTE), '真实路由 handler 须保留').toBe(true)
  })

  it('生成物登记与 route 基线零回归（恒硬）', () => {
    const g = gen()
    // R207 新口径（队长裁决 A）：孤儿 tool_name 无真实消费者须清零，取代旧的历史保留断言。
    expect(g.includes(GEN_TOOL), '生成物 tool_name 字面量须清零（R207 新口径）').toBe(false)
    // R207 裁决 B：GEN_DESC 与裁决 A 的孤儿 tool_name 属同一 RouteDef 块，整块删除后一并清零。
    expect(g.includes(GEN_DESC), '生成物 description 须清零（R207 裁决 B，与裁决 A 同源）').toBe(false)
    const t = rt()
    expect(t.includes('const UNREGISTERED_BASELINE = 859'), 'UNREGISTERED 基线须为 859').toBe(true)
    expect(t.includes('const API_UNREGISTERED_BASELINE = 129'), 'API_UNREGISTERED 基线须为 129').toBe(true)
    expect(t.includes('const MIN_REGISTERED_PATHS = 4052'), 'MIN_REGISTERED 基线须为 4052（t2 去 /api 与 /program_center 前缀后按实测下调）').toBe(true)
  })

  it('双向反证/3组 CAS：死定义回归、真实 handler 改线、基线上调均须被锁住', () => {
    if (!strict()) return
    const c1 = lib().replace('pub async fn reply_list_sub_id(', 'pub async fn ' + DEAD_NAME + '(')
    expect(c1, 'CAS1 须命中 lib.rs 注入点').not.toBe(lib())
    expect(hasDead(c1), 'CAS1 死定义回归须被锁住').toBe(true)
    const c2 = routes().replace('put(u2::u2_reply_filter_list)', 'put(crate::' + DEAD_NAME + ')')
    expect(c2, 'CAS2 须命中 routes.rs 改线注入点').not.toBe(routes())
    expect(c2.includes(DEAD_NAME), 'CAS2 死 handler 改线须出现').toBe(true)
    expect(compact(c2).includes(LIVE_ROUTE), 'CAS2 真实 handler 须同时失守').toBe(false)
    const c3 = rt().replace('const UNREGISTERED_BASELINE = 859', 'const UNREGISTERED_BASELINE = 860')
    expect(c3, 'CAS3 须命中 route 基线注入点').not.toBe(rt())
    expect(c3.includes('const UNREGISTERED_BASELINE = 859'), 'CAS3 基线上调须被锁住').toBe(false)
  })

  it('软化自洽：FALSE 仅跳过删除断言，真值文件与硬断言不变', () => {
    expect(hasDead(lib()), '软化不得改变磁盘真值').toBe(false)
    expect(compact(routes()).includes(LIVE_ROUTE), '软化不得关闭硬断言').toBe(true)
  })
})
