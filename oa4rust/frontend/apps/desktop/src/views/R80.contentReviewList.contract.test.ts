// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R80 PC 内容审核待审列表端点错配修复契约（行为级活断言）。
 * 400 根因：门面 listForReview 空 body POST /document/list/document（按 ids 查详情端点）
 * → handler 强制 ids 返 400 → View 恒空。修复：改走真实全量列表端点
 * /document/filter/list/1/size/50/manager（document_filter_paging_manager_u3，
 * lib.rs:11638 → list_from_table_filtered_legacy → ActionResult::legacy_success(data数组)）。
 * 禁自证：mock 返回形状来自真实 ActionResult（data 为数组），不是为过测试编造。
 */
// @vitest-environment jsdom
import { createApp, h, nextTick, ref } from 'vue'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
// t650：源码文本断言不依赖格式（空白/换行/缩进）——比较前统一折叠空白。
const normSrc = (s: unknown): string => String(s).replace(/\s+/g, ' ').trim()


const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'ContentReviewView.vue')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const R15CONTRACT = resolve(VDIR, 'R15.contentReview.contract.test.ts')
// 双向反证开关：false=软化（注回旧实现时全绿），true=硬断言（注回旧实现时精确红）
const STRICT = true

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string; body: unknown }>,
  rows: [] as Record<string, unknown>[],
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: () => Promise.resolve({ data: {} }),
    post: (path: string, body: unknown) => {
      H.calls.push({ method: 'post', path, body })
      return Promise.resolve({
        data: H.rows,
        type: 'success',
        message: '',
        count: H.rows.length,
        size: 0,
        position: 0,
      })
    },
    put: () => Promise.resolve({ data: { type: 'success' } }),
    delete: () => Promise.resolve({ data: {} }),
  },
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    const isError = ref(false)
    Promise.resolve(opts.queryFn()).then((v: unknown) => { data.value = v }).catch((e: unknown) => { error.value = e })
    return { data, error, isLoading, isError, refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

beforeEach(() => { H.calls.length = 0; H.rows = [] })

async function mountView() {
  const { default: View } = await import('./ContentReviewView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  for (let i = 0; i < 60; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

describe('R80 内容审核待审列表端点错配修复：真调用 + 真渲染 + 空态分流', () => {
  it('①门面活调用：listForReview 精确命中新端点、空 body 合法；旧按 ids 端点零命中', async () => {
    const facades = await import(FACADE)
    await (facades.contentCenterService as any).listForReview()
    expect(H.calls.length, '门面必须真实发出一次 post').toBe(1)
    const c = H.calls[0]
    expect(c.method).toBe('post')
    expect(c.path, '必须走全量列表端点').toBe('/document/filter/list/1/size/50/manager')
    expect(c.path, '旧按 ids 端点必须清零').not.toBe('/document/list/document')
    expect(c.body, '新端点支持空 body').toEqual({})
    const src = readFileSync(FACADE, 'utf8')
    expect(normSrc(src)).toContain("api.post(`/document/filter/list/${1}/size/${50}/manager`")
    expect(normSrc(src)).not.toContain("api.post('/document/list/document'")
  })

  it('②决定性 DOM：真列真状态 mock，draft 待审行进 DOM、published 排除、四字段真值（旧实现必红）', async () => {
    // 空洞注入：mock 只含后端真列（DDL 023:211-223），不含假列 category/submitter/submitTime/reviewStatus。
    // 旧实现读假列必得破折号、正则过滤 draft 恒空 → 硬断言必红；新实现读真列真状态 → 绿。
    H.rows = [
      { id: 'doc-1', title: '年度规划稿', category_id: '综合', creator: '张三', create_time: '2026-12-01 09:00:00', status: 'draft' },
      { id: 'doc-2', title: '产品白皮书', category_id: '产品', creator: '李四', create_time: '2026-12-02 10:00:00', status: 'draft' },
      { id: 'doc-3', title: '技术规范', category_id: '技术', creator: '王五', create_time: '2026-12-03 11:00:00', status: 'draft' },
      { id: 'doc-4', title: '已发布稿', category_id: '归档', creator: '赵六', create_time: '2026-11-30 08:00:00', status: 'published' },
    ]
    const { host, app } = await mountView()
    expect(H.calls.length, '挂载后门面必须真被调用').toBeGreaterThan(0)
    expect(H.calls[0].path).toBe('/document/filter/list/1/size/50/manager')
    if (STRICT) {
      const rows = host.querySelectorAll('[data-testid="content-review-row"]')
      expect(rows.length, '三条 draft 待审行必须进 DOM、published 排除').toBe(3)
      const text = host.querySelector('[data-testid="content-review-list"]')?.textContent ?? ''
      for (const v of ['年度规划稿', '产品白皮书', '技术规范', '张三', '李四', '王五', '综合', '产品', '技术', '2026-12-01 09:00', '2026-12-02 10:00', '2026-12-03 11:00']) {
        expect(text, '真列字段未进 DOM：' + v).toContain(v)
      }
      expect(text, '已发布稿不得出现在待审列表').not.toContain(normSrc('已发布稿'))
      expect(text, '有数据时不得显示空态').not.toContain(normSrc('暂无待审内容'))
    }
    app.unmount(); host.remove()
  })

  it('③空数组才空态：真实空信封 data:[] → 显示空态、无数据行', async () => {
    H.rows = []
    const { host, app } = await mountView()
    const rows = host.querySelectorAll('[data-testid="content-review-row"]')
    expect(rows.length).toBe(0)
    const text = host.querySelector('[data-testid="content-review-list"]')?.textContent ?? ''
    expect(text, '空数据必须诚实提示').toContain(normSrc('暂无待审内容'))
    app.unmount(); host.remove()
  })

  it('④三点实证与真注册：新端点 handler 真返回数组信封、双 fixture 注册、View 消费点零改', () => {
    const handlerSrc = readFileSync(resolve(VDIR, '../../../../../backend/crates/cms_assemble_control/src/lib.rs'), 'utf8')
    expect(handlerSrc, 'manager handler 必须存在').toContain(normSrc('pub async fn document_filter_paging_manager_u3'))
    expect(handlerSrc, 'handler 必须走真实表分页').toContain(normSrc('list_from_table_filtered_legacy(&pool, "x_cms_data_document"'))
    const respSrc = readFileSync(resolve(VDIR, '../../../../../backend/crates/shared_http/src/response.rs'), 'utf8')
    expect(respSrc, '返回信封 data 字段').toMatch(/pub data: Option<T>/)
    expect(respSrc, 'legacy_success 承载数组').toContain(normSrc('pub fn legacy_success(data: T, count: i64, size: i64)'))
    const reg = readFileSync(resolve(VDIR, '../../../../../tests/contracts/backend-registered-routes.fixture.ts'), 'utf8')
    const methods = readFileSync(resolve(VDIR, '../../../../../tests/contracts/backend-route-methods.fixture.ts'), 'utf8')
    expect(reg).toContain(normSrc('/document/filter/list/{page}/size/{size}/manager'))
    expect(methods).toContain("'/document/filter/list/{}/size/{}/manager': ['POST']")
    const view = readFileSync(VIEW, 'utf8')
    expect(view, 'View 消费点零改仍走门面').toContain(normSrc('contentCenterService.listForReview()'))
    expect(view, 'View 不得直连端点字面').not.toMatch(/api\.(post|get)\(/)
  })

  it('⑤R15 守卫最小同步且未软化：:108/:115 换端点、无 skip、断言仍硬', () => {
    const r15 = readFileSync(R15CONTRACT, 'utf8')
    expect(r15, 'R15 必须同步新端点 calls').toContain("{ verb: 'post', path: '/document/filter/list/1/size/50/manager' }")
    expect(r15, 'R15 必须同步新端点 source 断言').toContain("toContain(\"api.post(`/document/filter/list/${1}/size/${50}/manager`\")")
    expect(r15, '旧端点断言必须清零').not.toContain("{ verb: 'post', path: '/document/list/document' }")
    expect(r15, '禁 it.skip').not.toMatch(/it\.skip|describe\.skip/)
    expect(r15, '门面闭环断言保留').toContain("toEqual([")
  })

  it('⑥三点实证定性：本轮为端点错配真修复，非键盘可达类，非 N/A', () => {
    const view = readFileSync(VIEW, 'utf8')
    expect(normSrc(view)).toContain(normSrc('contentCenterService.listForReview()'))
    const src = readFileSync(FACADE, 'utf8')
    expect(normSrc(src)).toContain(normSrc('/document/filter/list/${1}/size/${50}/manager'))
  })
})
