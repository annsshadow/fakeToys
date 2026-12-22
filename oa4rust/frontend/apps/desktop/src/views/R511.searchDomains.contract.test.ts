// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R511 全局搜索三域接入契约：文档/流程/组织分组、结果行可点击、分域计数。
 *
 * t858：原 ①–⑦ 的源码文本断言与 ⑧–⑩ 的三条内存变异元测试全部收口成**真挂载 SearchApp**
 * 的行为断言（本文件原有的运行时 ⑪⑫ 就是 harness）。逐条落点：
 * - ① → ⑬：三组 <details> 默认折叠、各组只含自己那一域的行；
 * - ② → ⑭：每条 .result-item 都是 role=button + tabindex=0，且 Space 与 Enter 都能激活；
 * - ③ → ⑫（既有）：doc/process/org 三种去向，design 不可跳；
 * - ④⑤ → ⑪（既有）：三域数据真渲染、摘要「共 5 条」与五域计数；
 * - ⑥⑦ → ⑮：既有 tab 文案、副标题三域、占位符；
 * - ⑧⑨⑩ 变异元测试 → 删除，覆盖者 = 外部注入证明（note 162 §2）。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'
import { createMemoryHistory, createRouter } from 'vue-router'
import SearchApp from './SearchApp.vue'

const mocks = vi.hoisted(() => ({
  post: vi.fn(),
  envelope: {
    designList: [{ id: 'd1', name: '请假流程设计', category: '人事' }],
    viewList: [{ id: 'v1', name: '请假视图', category: 'query' }],
    docList: [{ id: 'doc-1', title: '季度报销制度', status: 'published', category: '' }],
    processList: [{ id: 'p1', name: '报销流程', category: '财务' }],
    // 故意带 PII：视图只映射 name/category，运行时断言它们不出现。
    personList: [{ id: 'u1', name: '张三', category: 'unit-1', mobile: '13800000000', email: 'zhangsan@example.com' }],
  },
}))

vi.mock('@oa4rust/sdk', () => ({ api: { post: mocks.post } }))

const Blank = { render: () => null }

describe('R511 运行时：三域结果可查可点', () => {
  beforeEach(() => {
    mocks.post.mockResolvedValue({ data: mocks.envelope })
  })

  async function flush(): Promise<void> {
    for (let i = 0; i < 40; i++) {
      await Promise.resolve()
      await nextTick()
    }
  }

  async function mountSearch() {
    document.body.innerHTML = ''
    const host = document.createElement('div')
    document.body.appendChild(host)
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [
        { path: '/content/search', component: Blank },
        { path: '/content/detail/:id', component: Blank },
        { path: '/workbench/todo', component: Blank },
        { path: '/org/person/:id', component: Blank },
      ],
    })
    await router.push('/content/search')
    await router.isReady()
    const app = createApp(SearchApp)
    app.use(router)
    app.mount(host)
    await flush()
    return { host, router }
  }

  async function submitSearch(host: HTMLElement, text: string): Promise<void> {
    const input = host.querySelector('input') as HTMLInputElement
    input.value = text
    input.dispatchEvent(new Event('input'))
    await nextTick()
    host.querySelector('form')?.dispatchEvent(new Event('submit', { cancelable: true, bubbles: true }))
    await flush()
  }

  function group(host: HTMLElement, label: string): HTMLElement | undefined {
    return [...host.querySelectorAll('details.result-tab')].find(
      (d) => d.querySelector('summary')?.textContent?.trim() === label,
    ) as HTMLElement | undefined
  }

  it('⑪ 三组渲染真实信封数据，摘要显示五域条数，组织行不回显手机号/邮箱', async () => {
    const { host } = await mountSearch()
    await submitSearch(host, '报销')
    expect(mocks.post).toHaveBeenCalled()
    expect(group(host, '文档')?.textContent).toContain('季度报销制度')
    expect(group(host, '流程')?.textContent).toContain('报销流程')
    expect(group(host, '组织')?.textContent).toContain('张三')
    // 即使后端行里带了 PII，视图也只映射 name/category
    expect(group(host, '组织')?.textContent).not.toContain('13800000000')
    expect(group(host, '组织')?.textContent).not.toContain('zhangsan@example.com')
    const summary = host.querySelector('[data-testid="search-result-summary"]')?.textContent ?? ''
    expect(summary).toContain('共 5 条')
    for (const part of ['文档 1', '流程 1', '组织 1', '设计 1', '视图 1']) expect(summary).toContain(part)
  })

  it('⑫ 文档行点击跳详情、流程行 Enter 跳待办、组织行跳账号管理；design 行不可跳', async () => {
    const { host, router } = await mountSearch()
    await submitSearch(host, '报销')
    const row = (label: string) => group(host, label)?.querySelector('.result-item') as HTMLElement
    row('文档').dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await flush()
    expect(router.currentRoute.value.fullPath).toBe('/content/detail/doc-1?source=document')
    row('流程').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }))
    await flush()
    expect(router.currentRoute.value.fullPath).toBe('/workbench/todo')
    row('组织').dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await flush()
    expect(router.currentRoute.value.fullPath).toBe('/org/person/u1')
    const afterOrg = router.currentRoute.value.fullPath
    // design/view 没有去向：点击后路由不变
    row('查询设计').dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await flush()
    expect(router.currentRoute.value.fullPath).toBe(afterOrg)
  })

  it('⑬ 三组 tab 默认折叠，且每组只含自己那一域的行', async () => {
    const { host } = await mountSearch()
    await submitSearch(host, '报销')
    const doc = group(host, '文档')
    for (const [label, ownText, foreignText] of [
      ['文档', '季度报销制度', '报销流程'],
      ['流程', '报销流程', '季度报销制度'],
      ['组织', '张三', '季度报销制度'],
    ]) {
      const node = group(host, label as string)
      expect(node, '缺少分组 ' + label).toBeTruthy()
      expect(node!.hasAttribute('open'), label + ' 组不是默认折叠').toBe(false)
      expect(node!.textContent).toContain(ownText)
      expect(node!.textContent).not.toContain(foreignText)
    }
    expect(doc?.textContent).toContain('季度报销制度')
  })

  it('⑭ 每条结果行都是 role=button + tabindex=0，Space 与 Enter 都能激活', async () => {
    const { host, router } = await mountSearch()
    await submitSearch(host, '报销')
    const rows = [...host.querySelectorAll('.result-item')] as HTMLElement[]
    expect(rows.length).toBeGreaterThan(0)
    for (const row of rows) {
      expect(row.getAttribute('role')).toBe('button')
      expect(row.getAttribute('tabindex')).toBe('0')
    }
    const processRow = group(host, '流程')?.querySelector('.result-item') as HTMLElement
    processRow.dispatchEvent(new KeyboardEvent('keydown', { key: ' ', bubbles: true, cancelable: true }))
    await flush()
    expect(router.currentRoute.value.fullPath).toBe('/workbench/todo')
  })

  it('⑮ 既有 tab 文案、三域副标题与占位符都在渲染结果里', async () => {
    const { host } = await mountSearch()
    await submitSearch(host, '报销')
    const tabs = host.querySelector('[role="tablist"]')
    expect(tabs, '缺少 result-tabs 的 role=tablist').toBeTruthy()
    const summaries = [...host.querySelectorAll('summary')].map((node) => node.textContent?.trim())
    for (const label of ['全部结果', '查询设计', '查询视图']) {
      expect(summaries, '既有 tab 文案丢了 ' + label).toContain(label)
    }
    expect(host.textContent ?? '').toMatch(/文档[\s\S]*流程[\s\S]*组织/)
    expect((host.querySelector('input') as HTMLInputElement).getAttribute('placeholder')).toContain(
      '搜索文档、流程、组织',
    )
  })
})
