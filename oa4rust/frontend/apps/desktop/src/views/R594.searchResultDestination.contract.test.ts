// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R594 全局搜索：组织结果去向与单域截断提示（真挂载行为断言）。
 *
 * 由 note 088 分诊表 #31 的「源码守卫 + 内存变异元测试」转为真挂载行为断言：
 *  - 组织/文档/流程去向：真点击结果行，断言 router 落地路径（含 encodeURIComponent 编码）；
 *  - 截断说明：role=note + 文案含单域上限 20（DOM 断言）；
 *  - 达上限后缀：达上限的域页签显示「已达上限」，未达上限的不显示（DOM 断言）。
 *  - 源码注释「对齐后端默认 limit」非用户可见行为、jsdom 不可断言，删除并写明理由（见 note 148）。
 *  - 内存变异元测试（改源码字符串断言守卫判红）删除，由外部注入反证 + 格式无关证明覆盖。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'
import { createMemoryHistory, createRouter } from 'vue-router'
import SearchApp from './SearchApp.vue'

const mocks = vi.hoisted(() => ({
  post: vi.fn(),
  personList: Array.from({ length: 20 }, (_, i) => ({ id: 'p-' + i, name: '人员' + i, unitName: '研发部' })),
  envelope: {
    designList: [] as any[],
    viewList: [] as any[],
    docList: [] as any[],
    processList: [] as any[],
    personList: [] as any[],
  },
}))

vi.mock('@oa4rust/sdk', () => ({ api: { post: mocks.post } }))

const Blank = { render: () => null }

async function flush(): Promise<void> {
  for (let i = 0; i < 40; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

async function mountAndSearch(keyword = 'E2E') {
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
  const input = host.querySelector('input') as HTMLInputElement
  input.value = keyword
  input.dispatchEvent(new Event('input'))
  await nextTick()
  host.querySelector('form')?.dispatchEvent(new Event('submit', { cancelable: true, bubbles: true }))
  await flush()
  return { host, router }
}

function tab(host: HTMLElement, title: string): HTMLElement {
  const el = [...host.querySelectorAll('details.result-tab')].find((d) => d.querySelector('summary')?.textContent?.trim() === title) as HTMLElement | undefined
  if (!el) throw new Error('缺少结果页签: ' + title)
  return el
}

describe('R594 全局搜索组织去向与截断提示（真挂载行为）', () => {
  beforeEach(() => {
    mocks.envelope.designList = []
    mocks.envelope.viewList = []
    mocks.envelope.docList = []
    mocks.envelope.processList = []
    mocks.envelope.personList = mocks.personList
    mocks.post.mockReset().mockResolvedValue({ data: mocks.envelope })
  })

  it('① 组织结果行点击落到人员详情 /org/person/<id>', async () => {
    const { host, router } = await mountAndSearch()
    const orgRow = tab(host, '组织').querySelector('.result-item') as HTMLElement
    orgRow.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await flush()
    expect(router.currentRoute.value.fullPath).toBe('/org/person/p-0')
  })

  it('② 组织 id 经 encodeURIComponent 编码（含空格 id）', async () => {
    mocks.envelope.personList = [{ id: 'p 1', name: '人员甲', unitName: '研发部' }]
    const { host, router } = await mountAndSearch()
    const orgRow = tab(host, '组织').querySelector('.result-item') as HTMLElement
    orgRow.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await flush()
    expect(router.currentRoute.value.fullPath).toBe('/org/person/p%201')
  })

  it('③ 文档结果行落到 /content/detail/<id>?source=document', async () => {
    mocks.envelope.docList = [{ id: 'doc-1', title: '季度报销制度', status: 'published', category: '' }]
    const { host, router } = await mountAndSearch()
    const docRow = tab(host, '文档').querySelector('.result-item') as HTMLElement
    docRow.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await flush()
    expect(router.currentRoute.value.fullPath).toBe('/content/detail/doc-1?source=document')
  })

  it('④ 流程结果行落到 /workbench/todo', async () => {
    mocks.envelope.processList = [{ id: 'wf-1', name: '请假流程', category: '' }]
    const { host, router } = await mountAndSearch()
    const processRow = tab(host, '流程').querySelector('.result-item') as HTMLElement
    processRow.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await flush()
    expect(router.currentRoute.value.fullPath).toBe('/workbench/todo')
  })

  it('⑤ summary 旁 role=note 截断说明显示单域上限 20', async () => {
    const { host } = await mountAndSearch()
    const note = host.querySelector('[data-testid="search-limit-note"]')
    expect(note?.getAttribute('role')).toBe('note')
    expect(note?.textContent).toContain('每个来源最多返回前 20 条；结果不全时请细化关键词。')
  })

  it('⑥ 达上限的域页签显示「已达上限」，未达上限的域不显示', async () => {
    const { host } = await mountAndSearch()
    expect(tab(host, '组织').querySelector('[data-testid="tab-limit-org"]')?.textContent).toContain('已达上限')
    expect(tab(host, '文档').querySelector('[data-testid="tab-limit-doc"]')).toBeNull()
  })

  it('⑦ 五个域同时达上限时五个页签都给出提示', async () => {
    const twenty = Array.from({ length: 20 }, (_, i) => ({ id: 'x-' + i, name: '项' + i, category: '', status: 'published' }))
    mocks.envelope.designList = twenty
    mocks.envelope.viewList = twenty
    mocks.envelope.docList = twenty
    mocks.envelope.processList = twenty
    mocks.envelope.personList = twenty
    const { host } = await mountAndSearch()
    for (const t of ['doc', 'process', 'org', 'design', 'view']) {
      expect(host.querySelector(`[data-testid="tab-limit-${t}"]`)?.textContent).toContain('已达上限')
    }
  })
})
