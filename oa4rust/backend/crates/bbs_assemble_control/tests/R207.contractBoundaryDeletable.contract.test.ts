// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R207 契约面可删新口径 RED 契约测试（test-first）。
 *
 * 口径（队长裁决）：可删 ⟺ 全局无真实消费者。
 *   - 前端 API 调用、AUTH 白名单、MCP tool_name 登记、测试引用都不算真实消费者；
 *   - 有真实消费者的 handler 与 MCP 登记一律保留（fail loud / surgical changes）。
 *
 * 目标孤儿残留：reply_filter_list_page_page_count_count 已由 R198 从 lib.rs 删除，
 * 全仓仅剩 generated_routes.rs 的 tool_name 字面量登记（原 :3465）。该登记无真实消费者，
 * 属删函数后的孤儿残留，须清零；当前尚未删除，故本测试首断言为 RED。
 *
 * 受保护项（当前存在→须保持）：attendanceconfigList 前端 API 有真实消费者；
 * u2_reply_filter_list 是真实路由 handler；相邻 user_subject_* / subject_creamed_* 是另一路真实端点。
 *
 * 注意：R198.deadHandlerRemoval.contract.test.ts:55 断言同一 tool_name "须保留"，
 * 与本轮新口径直接冲突；队长须裁决旧测试处置，本测试不修改他人 inScope 文件。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const GEN = resolve(import.meta.dirname, '../../mcp_server/src/generated_routes.rs')
const ROUTES = resolve(import.meta.dirname, '../src/routes.rs')
const U2 = resolve(import.meta.dirname, '../src/u2.rs')
const APIS = resolve(import.meta.dirname, '../../../../frontend/packages/apis/src/index.ts')

const compact = (s: string) => s.replace(/\s+/g, '')
const gen = () => readFileSync(GEN, 'utf8')
const routes = () => readFileSync(ROUTES, 'utf8')
const u2 = () => readFileSync(U2, 'utf8')
const apis = () => readFileSync(APIS, 'utf8')

// 已删函数的孤儿 tool_name 登记（R198/R199 已删函数，无真实消费者）
const ORPHAN_TOOL =
  'legacy_bbs_assemble_control_bbs_assemble_control_reply_filter_list_page_page_count_count'

// 相邻合法登记：另一路真实端点，删除孤儿时须精确、不得误删
const NEIGHBOR_TOOLS = [
  'legacy_bbs_assemble_control_bbs_assemble_control_user_subject',
  'legacy_bbs_assemble_control_bbs_assemble_control_user_subject_my_list_page_page_count_count',
  'legacy_bbs_assemble_control_bbs_assemble_control_subject_creamed_list_page_page_count_count',
]

describe('R207 契约面可删新口径：可删⟺全局无真实消费者', () => {
  it('可删判据：无真实消费者的孤儿 tool_name 登记须清零（RED：当前存在→失败）', () => {
    // why：删函数后的孤儿登记虚增 MCP 契约面，且无前端/AUTH/MCP 运行消费者，
    // 按新口径须随函数一并删除；当前残留未删，断言失败即为 RED。
    expect(
      gen().includes(ORPHAN_TOOL),
      '孤儿 tool_name 登记须删除（当前 generated_routes.rs 仍残留）',
    ).toBe(false)
  })

  it('受保护项：有真实消费者的前端 API 与真实 handler/路由须保留（恒通过）', () => {
    // why：attendanceconfigList 有真实前端消费者；u2_reply_filter_list 是真实端点，
    // 删孤儿登记时不得连带删除有真实消费者的 handler 与 API。
    expect(
      apis().includes('attendanceconfigList'),
      'attendanceconfigList 前端 API 消费者须保留',
    ).toBe(true)
    expect(
      compact(u2()).includes(compact('pub async fn u2_reply_filter_list(')),
      'u2.rs 真实 handler 定义须保留',
    ).toBe(true)
    expect(
      compact(routes()).includes(compact('put(u2::u2_reply_filter_list)')),
      'routes.rs 真实路由注册须保留',
    ).toBe(true)
  })

  it('受保护项：相邻合法 MCP tool_name 登记不得被误删（恒通过）', () => {
    // why：孤儿登记与相邻真实端点在同一生成物中，删除必须精确，
    // 否则会误删另一路真实端点的 MCP 登记。
    const g = gen()
    for (const tool of NEIGHBOR_TOOLS) {
      expect(g.includes(tool), '相邻合法 tool_name 须保留 ' + tool).toBe(true)
    }
  })

  it('双向反证：移除孤儿登记后须通过、回归注入后须失败；受保护项误删须失守', () => {
    // why：证明"可删"与"受保护"两类断言都能真实捕捉变更，而非恒真/恒假。
    const g = gen()
    expect(g.includes(ORPHAN_TOOL), 'CAS1 干净生成物须无孤儿登记（可删口径）').toBe(false)
    const orphanLine = '        tool_name: "' + ORPHAN_TOOL + '",\n'
    const cleanG = g
    const injected = cleanG.replace(
      '        tool_name: "' + NEIGHBOR_TOOLS[0] + '",\n',
      '        tool_name: "' + NEIGHBOR_TOOLS[0] + '",\n' + orphanLine,
    )
    expect(injected, 'CAS1 回归注入须命中合法登记行').not.toBe(g)
    expect(injected.includes(ORPHAN_TOOL), 'CAS1 回归注入须被可删断言捕捉').toBe(true)

    const regressed = cleanG.replace(
      '        tool_name: "' + NEIGHBOR_TOOLS[0] + '",\n',
      orphanLine,
    )
    expect(regressed, 'CAS2 须命中回归注入点').not.toBe(cleanG)
    expect(regressed.includes(ORPHAN_TOOL), 'CAS2 孤儿登记回归须被可删断言捕捉').toBe(true)

    const protectedLine =
      "  attendanceconfigList: () => api.get('/api/attendance/assemble/control/attendanceconfig/list'),"
    const brokenApis = apis().replace(protectedLine, '')
    expect(brokenApis, 'CAS3 须命中前端 API 注入点').not.toBe(apis())
    expect(brokenApis.includes('attendanceconfigList'), 'CAS3 前端 API 误删须被保护断言捕捉').toBe(false)
  })
})
