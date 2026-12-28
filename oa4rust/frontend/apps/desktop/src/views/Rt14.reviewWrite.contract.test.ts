// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t14 审核写库缺口行为级活断言：点行→填意见→通过/退回→确认，必须真发 PUT + body.opinion。
 * 与 R15/R80 静态契约互补：本测试真挂载组件、真走门面链、真抓 HTTP 动词/路径/body，禁止键盘可达类伪绿。
 */
// @vitest-environment jsdom
import { createApp, h, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string; body: unknown }>,
  rows: [] as Record<string, unknown>[],
}))
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: () => Promise.resolve({ data: {} }),
    post: (path: string) => { H.calls.push({ method: 'post', path, body: undefined }); return Promise.resolve({ data: H.rows, type: 'success', message: '' }) },
    put: (path: string, body?: unknown) => { H.calls.push({ method: 'put', path, body }); return Promise.resolve({ data: { type: 'success' }, type: 'success', message: '' }) },
    delete: () => Promise.resolve({ data: {} }),
  },
}))
vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    const isError = ref(false)
    Promise.resolve(opts.queryFn?.()).then((v: unknown) => { data.value = v }).catch((e: unknown) => { error.value = e })
    return { data, error, isLoading, isError, refetch: () => Promise.resolve() }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

async function mountView() {
  const { default: View } = await import('./ContentReviewView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  for (let i = 0; i < 80; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}
async function settle(host: HTMLElement, n = 80): Promise<void> { for (let i = 0; i < n; i++) { await Promise.resolve(); await nextTick() } }
function click(node: Element | null): void { (node as HTMLElement).dispatchEvent(new MouseEvent('click', { bubbles: true })) }
function putCalls(): Array<{ method: string; path: string; body: unknown }> { return H.calls.filter((c) => c.method === 'put') }

beforeEach(() => {
  H.calls.length = 0
  H.rows = [{ id: 'doc-42', title: '待审稿', category_id: '综合', creator: '张三', create_time: '2026-12-01 09:00:00', status: 'draft' }]
})

describe('t14 审核写库：确认后真发 PUT /document/publish/{id}/review + body.opinion', () => {
  it('①通过：点行→填意见→通过→确认，抓到 PUT /review 且 body.opinion 为真实输入', async () => {
    const { host, app } = await mountView()
    const row = host.querySelector('[data-testid="content-review-row"]')
    expect(row, '待审行必须渲染').not.toBeNull()
    click(row)
    await settle(host)
    const textarea = host.querySelector('#review-comment') as HTMLTextAreaElement
    expect(textarea, '审核意见输入框必须在抽屉内').not.toBeNull()
    textarea.value = '同意发布：内容合规'
    textarea.dispatchEvent(new Event('input', { bubbles: true }))
    await settle(host)
    const buttons = [...host.querySelectorAll('button')]
    const approve = buttons.find((b) => b.textContent?.trim() === '通过')
    expect(approve, '通过按钮必须存在').toBeTruthy()
    click(approve!)
    await settle(host)
    const dialog = host.querySelector('.o2-dialog')
    expect(dialog, '确认弹窗必须打开').not.toBeNull()
    const confirm = [...dialog!.querySelectorAll('button')].find((b) => b.textContent?.trim() === '确认执行')
    expect(confirm, '确认按钮必须存在').toBeTruthy()
    H.calls.length = 0 // 隔离：只观察确认后写库
    click(confirm!)
    await settle(host, 160)
    const puts = putCalls()
    expect(puts.length, '确认后必须真实发出一次 PUT').toBe(1)
    expect(puts[0].path, '必须命中审核意见审计端点').toBe('/document/publish/doc-42/review')
    expect(puts[0].body, '审核意见必须作为 body.opinion 落库').toEqual({ opinion: '同意发布：内容合规' })
    expect(host.textContent, '成功后必须展示反馈').toContain('已发布该文档')
    app.unmount(); host.remove()
  })

  it('②退回：填意见→退回→确认，抓到 PUT /cancel/review 且 body.opinion 为真实输入', async () => {
    const { host, app } = await mountView()
    click(host.querySelector('[data-testid="content-review-row"]'))
    await settle(host)
    const textarea = host.querySelector('#review-comment') as HTMLTextAreaElement
    textarea.value = '退回：事实待核'
    textarea.dispatchEvent(new Event('input', { bubbles: true }))
    await settle(host)
    const reject = [...host.querySelectorAll('button')].find((b) => b.textContent?.trim() === '退回')
    expect(reject).toBeTruthy()
    click(reject!)
    await settle(host)
    const confirm = [...host.querySelectorAll('.o2-dialog button')].find((b) => b.textContent?.trim() === '确认执行')
    expect(confirm).toBeTruthy()
    H.calls.length = 0
    click(confirm!)
    await settle(host, 160)
    const puts = putCalls()
    expect(puts.length).toBe(1)
    expect(puts[0].path).toBe('/document/publish/doc-42/cancel/review')
    expect(puts[0].body).toEqual({ opinion: '退回：事实待核' })
    expect(host.textContent).toContain('已退回该文档（撤销发布并恢复草稿）')
    app.unmount(); host.remove()
  })

  it('③意见空：通过即被拦截，零 PUT 且 role=alert 如实提示', async () => {
    const { host, app } = await mountView()
    click(host.querySelector('[data-testid="content-review-row"]'))
    await settle(host)
    const approve = [...host.querySelectorAll('button')].find((b) => b.textContent?.trim() === '通过')
    expect(approve, '通过按钮必须存在').toBeTruthy()
    H.calls.length = 0
    click(approve!)
    await settle(host, 120)
    expect(putCalls().length, '意见为空不得发出写库请求').toBe(0)
    expect(host.querySelector('.o2-dialog'), '意见为空不得打开确认弹窗').toBeNull()
    expect(host.querySelector('[role="alert"]')?.textContent).toContain('审核意见必填')
    app.unmount(); host.remove()
  })
})
