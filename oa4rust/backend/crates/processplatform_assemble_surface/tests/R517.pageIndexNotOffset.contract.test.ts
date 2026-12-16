// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R517 回归守卫：分页族必须把「页码」换算成 OFFSET，而不是把 page 直接当 OFFSET。
 *
 * 缺陷背景（t104）：31 个 *paging* / *filter/page/size* core 曾写成
 *   let page = shared::response::page_offset(page)?;
 * 并把 page 绑进 LIMIT $1::bigint OFFSET $2::bigint，导致第 1 页丢最新一条、
 * 相邻页阶梯重叠 size-1 行（page_offset 只是 OFFSET 上界校验器，不是页码换算）。
 *
 * 判定口径：
 *  - 每个分页 core 的函数体须含 page_window(page, size)，绑定 &offset，且不含 page_offset(page)；
 *  - shared::response::page_window 自身须按 (page - 1).saturating_mul(size) 算 offset（防被改坏）；
 *  - 三条内存注入反证证明上述断言双向有效（不写工作树）。
 */
import { readdirSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const SRC_DIR = resolve(import.meta.dirname, '../src')
const RESPONSE = resolve(import.meta.dirname, '../../shared_http/src/response.rs')

// C3 拆分后 handler 分散在 src 的族模块里：拼起整个 src 再按函数体判定。
const lib = () =>
  readdirSync(SRC_DIR)
    .filter((f) => f.endsWith('.rs'))
    .sort()
    .map((f) => readFileSync(resolve(SRC_DIR, f), 'utf8'))
    .join('\n')
const response = () => readFileSync(RESPONSE, 'utf8')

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

// 31 个受影响的分页 core（t104 清单）
const PAGING_CORES = [
  'draft_list_my_paging_page_size_size_core',
  'handover_list_paging_page_size_size_core',
  'read_list_filter_page_size_size_manage_core',
  'read_list_my_filter_page_size_size_core',
  'read_v2_list_create_paging_page_size_size_core',
  'read_v2_list_paging_page_size_size_core',
  'readcompleted_list_filter_page_size_size_manage_core',
  'readcompleted_list_my_filter_page_size_size_core',
  'readcompleted_list_my_paging_page_size_size_core',
  'readcompleted_v2_list_create_paging_page_size_size_core',
  'readcompleted_v2_list_paging_page_size_size_core',
  'record_list_job_job_paging_page_size_size',
  'record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_core',
  'review_v2_list_create_paging_page_size_size_core',
  'review_v2_list_paging_page_size_size_core',
  'review_v2_list_paging_page_size_size_manage_core',
  'serialnumber_list_paging_page_size_size_core',
  'task_list_filter_page_size_size_manage_core',
  'task_list_my_filter_page_size_size_core',
  'task_v2_list_create_paging_page_size_size_core',
  'task_v2_list_paging_page_size_size_core',
  'taskcompleted_list_filter_page_size_size_manage_core',
  'taskcompleted_list_my_filter_page_size_size_core',
  'taskcompleted_list_my_paging_page_size_size_core',
  'taskcompleted_v2_list_create_paging_page_size_size_core',
  'taskcompleted_v2_list_paging_page_size_size_core',
  'work_list_filter_page_size_size_manage_core',
  'work_list_paging_page_size_size_application_applicationFlag_filter_manage_core',
  'work_v2_list_paging_page_size_size_core',
  'workcompleted_list_filter_page_size_size_manage_core',
  'workcompleted_list_paging_page_size_size_application_applicationFlag_filter_manage_core',
] as const

/** 分页 core 是否已用页码换算：page_window + &offset 绑定，且不再把 page 当 OFFSET。 */
const usesPageWindow = (body: string): boolean =>
  body.includes('page_window(page, size)') && body.includes('&offset') && !body.includes('page_offset(page)')

/** 分页 core 是否仍是「page 当 OFFSET」缺陷形态（用于反证）。 */
const treatsPageAsOffset = (body: string): boolean =>
  body.includes('page_offset(page)') || /OFFSET \$[0-9]+::bigint[\s\S]*&page\b/.test(body)

/** page_window 是否仍按页码换算 offset（而不是 offset = page）。 */
const pageWindowComputesOffset = (src: string): boolean =>
  functionBody(src, 'page_window').includes('(page - 1).saturating_mul(size)')

describe('R517 分页族：页码不得当 OFFSET', () => {
  it('31 个分页 core 均使用 page_window 且绑定 &offset（逐个断言）', () => {
    // why：page_offset 只是 OFFSET 上界校验；沿用会把第 1 页当第 0 页、相邻页重叠。
    expect(PAGING_CORES.length, '清单须覆盖 31 个分页 core').toBe(31)
    const src = lib()
    for (const name of PAGING_CORES) {
      const body = functionBody(src, name)
      expect(body, `${name} 函数体须存在`).not.toBe('')
      expect(body.includes('page_window(page, size)'), `${name} 须用 page_window(page, size)`).toBe(true)
      expect(body.includes('page_offset(page)'), `${name} 不得再把 page 当 OFFSET`).toBe(false)
      expect(body.includes('&offset'), `${name} 分页绑定须为 &offset`).toBe(true)
    }
  })

  it('page_window 算法守卫：仍按 (page - 1).saturating_mul(size) 计算 offset', () => {
    // why：31 个函数都依赖这一处换算，它被改成 offset=page 就等于缺陷回归。
    expect(pageWindowComputesOffset(response()), 'page_window 须按页码换算 offset').toBe(true)
  })

  it('反证 1：函数体注入 page_offset(page) 须判红', () => {
    const clean = functionBody(lib(), PAGING_CORES[0])
    expect(usesPageWindow(clean), '干净函数体须为 true').toBe(true)
    const injected = clean.replace('page_window(page, size)', 'page_offset(page)')
    expect(usesPageWindow(injected), '注入 page_offset 后须为 false').toBe(false)
    expect(treatsPageAsOffset(injected), '注入 page_offset 须被缺陷判定捕捉').toBe(true)
  })

  it('反证 2：注入 OFFSET $2::bigint + &page 绑定须判红', () => {
    const rebound = functionBody(lib(), PAGING_CORES[0]).replace('&offset', '&page')
    expect(treatsPageAsOffset(rebound), '把绑定改回 &page 须被缺陷判定捕捉').toBe(true)
    expect(usesPageWindow(rebound), '把绑定改回 &page 须判红').toBe(false)
  })

  it('反证 3：篡改 page_window 为 offset=page 须判红', () => {
    const tampered = 'pub fn page_window(page: i64, size: i64) -> Result<(i64, i64), AppError> { let offset = page; Ok((size, offset)) }'
    expect(pageWindowComputesOffset(tampered), 'offset=page 的篡改须判红').toBe(false)
  })
})
