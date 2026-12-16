// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R210 RED 契约测试：9 处 FIXME(O10) manage list 端点占位错乱修复（test-first）。
 *
 * 业务意图（why）：
 * 这些 manage list 端点的路由语义是「o2 manage filter 翻页列表」，但当前 core 实现是
 * query_opt 按 xid 查单行 + error("read not found")，并把 page 绑成 page.to_string()——
 * 这是占位错乱而非契约行为。正确语义由同 crate 的 read_list_my_filter_page_size_size_core
 * 给出：page_window(page, size) 归一化后（page 从 1 起，offset=(page-1)*size）WHERE 1=1 ... LIMIT $1::bigint OFFSET $2::bigint，
 * 返回 legacy_success 数组。传 page>=1 时应得到多条记录，而非 read not found。
 *
 * 判定口径：可修 ⟺ 9 处 manage core 函数体不再含 xid 单行查询 / page.to_string()；
 * 受保护项（参照实现 + 四路由 + R170 已收官项）恒在。
 * 当前工作树缺陷仍在，故「缺陷须归零」断言为 RED；CAS 用内存字符串注入证明判定函数
 * 双向有效，不写工作树。
 *
 * 行为级说明（Fail Loud）：本测试不连真实 DB（不入库真值、无 DATABASE_URL），
 * 故以「源码函数体 + 参照实现文本对比」替代 HTTP 请求断言——断言 read manage core
 * 必须呈现 legacy_success 分页数组语义，而非 read not found 单行语义。
 */
import { readdirSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const SRC_DIR = resolve(import.meta.dirname, '../src')
const ROUTES = resolve(import.meta.dirname, '../src/routes.rs')
const GEN = resolve(import.meta.dirname, '../../mcp_server/src/generated_routes.rs')

// C3 拆分后 handler 分散在 src 的族模块里：拼起整个 src，判据仍是「源码函数体」，
// 但不再因为文件搬家而把「函数找不到」误报成「分页缺陷仍在」。
const lib = () =>
  readdirSync(SRC_DIR)
    .filter((f) => f.endsWith('.rs'))
    .sort()
    .map((f) => readFileSync(resolve(SRC_DIR, f), 'utf8'))
    .join('\n')
const routes = () => readFileSync(ROUTES, 'utf8')
const gen = () => readFileSync(GEN, 'utf8')

/** 截取 fn <name>(...) 的完整花括号函数体（花括号计数定位结束）。 */
const functionBody = (src: string, fnName: string): string => {
  const start = src.indexOf(`fn ${fnName}(`)
  if (start < 0) return ''
  const brace = src.indexOf('{', start)
  if (brace < 0) return ''
  let depth = 0
  for (let i = brace; i < src.length; i++) {
    const ch = src[i]
    if (ch === '{') depth++
    else if (ch === '}') {
      depth--
      if (depth === 0) return src.slice(brace, i + 1)
    }
  }
  return ''
}

// 9 处 FIXME(O10) manage core 逐字签名：lib.rs:9878/11984/14506/16239/18826/20800/20941/23674/23737
const MANAGE_CORES = [
  'read_list_filter_page_size_size_manage_core',
  'readcompleted_list_filter_page_size_size_manage_core',
  'review_v2_list_paging_page_size_size_manage_core',
  'task_list_filter_page_size_size_manage_core',
  'taskcompleted_list_filter_page_size_size_manage_core',
  'work_list_filter_page_size_size_manage_core',
  'work_list_paging_page_size_size_application_applicationFlag_filter_manage_core',
  'workcompleted_list_filter_page_size_size_manage_core',
  'workcompleted_list_paging_page_size_size_application_applicationFlag_filter_manage_core',
] as const

const DEFECT_XID = 'WHERE xid = $1'
const DEFECT_PAGE_TO_STRING = 'page.to_string()'

/** 单个 core 是否仍是占位错乱（xid 单行查询或 page.to_string 绑定）。 */
const defectiveCore = (src: string, name: string): boolean => {
  const body = functionBody(src, name)
  return body.includes(DEFECT_XID) || body.includes(DEFECT_PAGE_TO_STRING)
}
const allDefectiveCores = (src: string): string[] => MANAGE_CORES.filter(n => defectiveCore(src, n))

// ── 受保护字面量 ───────────────────────────────────────────
const REF_CORE = 'read_list_my_filter_page_size_size_core'
// 参照实现的口径是页码换算：page_window(page, size) + OFFSET 绑定，而不是把 page 当 OFFSET。
const referenceImplPresent = (src: string): boolean => {
  const body = functionBody(src, REF_CORE)
  return body.includes('page_window(page, size)') &&
    body.includes('LIMIT $1::bigint OFFSET $2::bigint') && body.includes('legacy_success')
}
const PROTECTED_ROUTES = [
  '/processplatform/assemble/surface/read/list/filter/{page}/size/{size}/manage',
  '/processplatform/assemble/surface/read/list/filter/manage/{page}/{size}/{size}',
  '/processplatform/assemble/surface/work/list/filter/{page}/size/{size}/manage',
  '/processplatform/assemble/surface/work/list/filter/manage/{page}/{size}/{size}',
]
const protectedRoutesPresent = (src: string): boolean => PROTECTED_ROUTES.every(r => src.includes(r))
// R170 已收官项：task_id_pass_expired tool_name 须保留（相邻名，不得误伤）
const TOOL_PASS_EXPIRED = 'legacy_processplatform_service_processing_processplatform_service_processing_task_id_pass_expired'

describe('R210 manage list 分页错乱修复：缺陷归零 + 受保护项保留', () => {
  it('可删目标：read manage core 分页错乱须归零（RED：缺陷文本仍在→失败）', () => {
    // why：read manage 路由语义是 o2 manage filter 翻页；当前 xid 单行 + page.to_string 占位，
    // 传 page>=1 落到 read not found 而非 legacy_success 多条记录。这是本轮唯一失败断言。
    const body = functionBody(lib(), 'read_list_filter_page_size_size_manage_core')
    const stompsPagination =
      (body.includes(DEFECT_XID) || body.includes(DEFECT_PAGE_TO_STRING)) &&
      !body.includes('legacy_success')
    expect(
      stompsPagination,
      'read manage core 仍含 xid 单行查询/page.to_string 且无 legacy_success 分页返回（期望 false，当前缺陷仍在→RED）'
    ).toBe(false)

    // 行为级替代（无法连 DB，Fail Loud）：正确实现须含 legacy_success 分页数组语义而非 read not found。
    expect(
      body.includes('legacy_success') && body.includes('LIMIT $1::bigint OFFSET $2::bigint'),
      '行为级：read manage core 须返回 legacy_success 分页数组（当前为 query_opt 单行 read not found）'
    ).toBe(true)

    // 9 处全量：FIXME(O10) 占位错乱须全部修复。
    expect(allDefectiveCores(lib()), '9 处 manage core 占位错乱须全部修复').toEqual([])
  })

  it('受保护项：参照分页实现 + 四路由 + R170 已收官项须保留（恒通过）', () => {
    // why：参照实现定义正确分页语义，路由是真实消费者，R170 收官项名字相邻不得误伤。
    expect(referenceImplPresent(lib()), '参照 read_list_my core 分页实现须保留').toBe(true)
    expect(protectedRoutesPresent(routes()), 'read/work 四条 manage 路由须保留').toBe(true)
    expect(gen().includes(TOOL_PASS_EXPIRED), 'R170 已收官项 task_id_pass_expired tool_name 须保留').toBe(true)
  })

  it('CAS1-CAS3 双向反证：注入缺陷文本须被判定函数捕捉（内存注入，不写工作树）', () => {
    // why：证明「缺陷归零」断言不是恒真——注入 xid/page.to_string 后判定须翻转。
    // CAS1：xid 单行查询变体
    const fnXid = `async fn read_list_filter_page_size_size_manage_core() { let _ = "${DEFECT_XID}"; }`
    expect(defectiveCore(fnXid, 'read_list_filter_page_size_size_manage_core'), 'CAS1 注入 xid 须被捕捉').toBe(true)
    // CAS2：page.to_string 变体
    const fnPage = `async fn read_list_filter_page_size_size_manage_core() { let _ = ${DEFECT_PAGE_TO_STRING}; }`
    expect(defectiveCore(fnPage, 'read_list_filter_page_size_size_manage_core'), 'CAS2 注入 page.to_string 须被捕捉').toBe(true)
    // CAS3：干净函数体→绿，聚合断言随注入翻转
    const fnClean = 'async fn read_list_filter_page_size_size_manage_core() { let _ = "WHERE 1=1 LIMIT $1::bigint OFFSET $2::bigint"; }'
    expect(defectiveCore(fnClean, 'read_list_filter_page_size_size_manage_core'), 'CAS3 干净体须为 false').toBe(false)
    expect(allDefectiveCores(fnClean), 'CAS3 干净体聚合须为空').toEqual([])
  })

  it('CAS4 反向：误删/误改参照实现须被受保护断言捕捉（内存注入，不写工作树）', () => {
    // why：证明「受保护」断言不是恒真——删掉 OFFSET 就会失守。
    const cleanRef = `async fn ${REF_CORE}() { let _ = "page_window(page, size) legacy_success LIMIT $1::bigint OFFSET $2::bigint"; }`
    const brokenRef = `async fn ${REF_CORE}() { let _ = "page_window(page, size) legacy_success LIMIT $1::bigint"; }`
    const legacyOffsetRef = `async fn ${REF_CORE}() { let _ = "page_size(size) page_offset(page) legacy_success LIMIT $1::bigint OFFSET $2::bigint"; }`
    expect(referenceImplPresent(cleanRef), 'CAS4 干净参照须为 true').toBe(true)
    expect(referenceImplPresent(brokenRef), 'CAS4 误改参照实现须被保护断言捕捉').toBe(false)
    expect(referenceImplPresent(legacyOffsetRef), 'CAS4 旧 page_offset 形态须被判红').toBe(false)
  })
})
