// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t674 R14 行为化：把原 R14.workbenchTodo.contract.test.ts 的 it3/4/5
 * （筛选/排序/详情的源码正则断言）改为真实挂载 + 交互 + DOM 断言。
 *
 * 判据：源码文本断言保护的是实现细节（matchKw 用 appliedKeyword、sortedTodos 调 .sort、
 * detailPath 拼 '/approval/detail/'），biome 改空白/引号即可打红但行为不变。
 * 本文件挂载 WorkbenchTodo.vue，只断言用户可见行为：
 *   ① 输入关键字但未提交不过滤，提交后只剩匹配行（证明 appliedKeyword 而非 keyword 参与）；
 *   ② 切换排序下拉后行顺序按标题翻转（证明 sortedTodos 真消费 sortBy）；
 *   ③ 每行详情链接指向 /approval/detail/:id 且按行 id 读取（证明 detailPath 按 id 生成）。
 * 改坏任一行为（把 appliedKeyword 换成 keyword / 去掉排序 / 详情 href 写死）本文件必红。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({ todoResponse: [] as unknown[] }))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(true)
    Promise.resolve().then(async () => {
      try { data.value = await opts.queryFn() } catch (e) { error.value = e } finally { isLoading.value = false }
    })
    return { data, error, isLoading, refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

const TODO_PATH = '/processplatform/assemble/surface/task/list/my/paging/1/size/20'
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => {
      if (path === TODO_PATH) return { data: { data: H.todoResponse } }
      return { data: {} }
    }),
    post: vi.fn(async () => ({ data: {} })),
    put: vi.fn(async () => ({ data: {} })),
    delete: vi.fn(async () => ({ data: {} })),
  },
  useSession: () => ({ state: { user: null } }),
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
}))

// 标题序与创建时间序刻意相反：默认按 createTime，切换 sortBy=title 后顺序应翻转。
const ROWS = [
  { id: 'todo-z', title: 'Zebra 审批', source: 'approve', createTime: '2026-01-01 09:00', status: '待处理' },
  { id: 'todo-a', title: 'Alpha 待阅', source: 'read', createTime: '2026-01-03 09:00', status: '已审批' },
  { id: 'todo-m', title: 'Middle 抄送', source: 'cc', createTime: '2026-01-02 09:00', status: '待处理' },
]

async function flush(): Promise<void> {
  for (let i = 0; i < 60; i++) { await Promise.resolve(); await nextTick() }
}

async function mountTodo() {
  const { default: View } = await import('./WorkbenchTodo.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', {
    props: ['to'],
    setup(props: any, { slots }: any) {
      return () => h('a', { href: props.to }, slots.default?.())
    },
  })
  app.mount(host)
  await flush()
  return { host, app }
}

function rowEls(host: HTMLElement): HTMLElement[] {
  return Array.from(host.querySelectorAll('[data-testid="workbench-todo-row"]')) as HTMLElement[]
}
function titles(host: HTMLElement): string[] {
  return rowEls(host).map((row) => (row.querySelector('.o2-row-title')?.textContent ?? '').trim())
}

describe('R14 我的待办：筛选/排序/详情行为断言（源码文本断言的行为化）', () => {
  beforeEach(() => { H.todoResponse = ROWS.map((r) => ({ ...r })) })

  it('筛选：输入关键字但未提交不过滤，提交后只剩匹配行（appliedKeyword 真消费）', async () => {
    const { host, app } = await mountTodo()
    expect(titles(host).length, '三行应全部渲染').toBe(3)
    const input = host.querySelector('#workbench-todo-keyword') as HTMLInputElement
    input.value = 'Alpha'
    input.dispatchEvent(new Event('input', { bubbles: true }))
    await flush()
    expect(titles(host), '未 submit 时 keyword 未写入 appliedKeyword，列表不应被过滤（默认按 createTime 排序三行）').toEqual([
      'Zebra 审批', 'Middle 抄送', 'Alpha 待阅',
    ])
    const form = host.querySelector('form.workbench-todo-filter') as HTMLFormElement
    form.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }))
    await flush()
    expect(titles(host), 'submit 后 appliedKeyword 生效，只剩匹配行').toEqual(['Alpha 待阅'])
    app.unmount(); host.remove()
  })

  it('排序：切换 sortBy 后行顺序按标题翻转（sortedTodos 真消费 sortBy）', async () => {
    const { host, app } = await mountTodo()
    // 默认 createTime：Zebra(01-01) < Middle(01-02) < Alpha(01-03)
    expect(titles(host)).toEqual(['Zebra 审批', 'Middle 抄送', 'Alpha 待阅'])
    const select = host.querySelector('#workbench-todo-sort-select') as HTMLSelectElement
    select.value = 'title'
    select.dispatchEvent(new Event('change', { bubbles: true }))
    await flush()
    expect(titles(host), '按标题排序应为 Alpha / Middle / Zebra').toEqual([
      'Alpha 待阅', 'Middle 抄送', 'Zebra 审批',
    ])
    app.unmount(); host.remove()
  })

  it('详情：每行链接指向 /approval/detail/:id 且按行 id 读取（非写死、非位置）', async () => {
    const { host, app } = await mountTodo()
    const rows = rowEls(host)
    expect(rows.length).toBe(3)
    const hrefs = rows.map((row) => (row.querySelector('.o2-row-title')?.getAttribute('href') ?? '')).sort()
    expect(hrefs).toEqual([
      '/approval/detail/todo-a',
      '/approval/detail/todo-m',
      '/approval/detail/todo-z',
    ])
    app.unmount(); host.remove()
  })
})
