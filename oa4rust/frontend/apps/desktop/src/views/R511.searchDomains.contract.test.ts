// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R511 全局搜索三域接入契约：文档/流程/组织分组、结果行可点击、分域计数。
 *
 * 三条反证各自对真实源文件做一次性文本变异，并在注释里记录实算结果：
 *  ⑧ 删掉 docList 解包行 → hasDocUnpack 由 true 变 false；
 *  ⑨ 第一条结果行去掉 role/tabindex/键盘事件 → isClickableRow 由 true 变 false；
 *  ⑩ 副标题删掉三域追加部分 → subtitleCoversThreeDomains 由 true 变 false。
 *
 * 口径说明：SearchApp.business 契约逐字断言旧副标题「跨查询设计与查询视图的统一检索」，
 * 该文件不在本任务 inScope 且不得修改；因此新副标题保留原短语并追加「并已接入文档、流程与组织」，
 * 反证三即删掉追加部分（回到只写两个域）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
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

const src = readFileSync(resolve(import.meta.dirname, 'SearchApp.vue'), 'utf8')
const template = src.slice(src.indexOf('<template>'), src.indexOf('</template>'))

/** 去掉模板注释与整行 // 注释，避免「注释里写了就算过」。 */
function stripComments(text: string): string {
  return text.replace(/<!--[\s\S]*?-->/g, '').replace(/^\s*\/\/.*$/gm, '')
}
const code = stripComments(src)

function doSearchBody(source: string): string {
  const start = source.indexOf('async function doSearch()')
  if (start < 0) return ''
  const rest = source.slice(start + 1)
  const next = /\n(?:async )?function \w+\(/.exec(rest)
  return source.slice(start, next ? start + 1 + next.index : source.indexOf('</script>', start))
}

/** 结果行的开标签（逐行取：v-for 里的 `=>` 会让 [^>]* 正则提前截断）。 */
function resultRows(source: string): string[] {
  return source.split('\n').map((l) => l.trim()).filter((l) => l.startsWith('<li') && l.includes('class="result-item"'))
}

function firstResultRow(source: string): string {
  return resultRows(source)[0] ?? ''
}

function isClickableAttributes(row: string): boolean {
  return (
    row.includes('role="button"') &&
    row.includes('tabindex="0"') &&
    row.includes('@click="openResult(r)"') &&
    row.includes('@keydown.enter.prevent="openResult(r)"') &&
    row.includes('@keydown.space.prevent="openResult(r)"')
  )
}

function isClickableRow(source: string): boolean {
  return isClickableAttributes(firstResultRow(source))
}

function hasDocUnpack(source: string): boolean {
  const body = doSearchBody(source)
  return body.includes('envelope.docList') && body.includes('...docList.map(')
}

function subtitleText(source: string): string {
  return /<p class="subtitle">([^<]*)<\/p>/.exec(source)?.[1] ?? ''
}

function subtitleCoversThreeDomains(source: string): boolean {
  const text = subtitleText(source)
  return ['文档', '流程', '组织'].every((d) => text.includes(d))
}

describe('R511 全局搜索三域（文档/流程/组织）', () => {
  it('① 结果区新增「文档」「流程」「组织」三组 tab，默认折叠并按 type 过滤', () => {
    for (const [label, type] of [['文档', 'doc'], ['流程', 'process'], ['组织', 'org']]) {
      expect(template, label).toContain('<summary role="tab">' + label + '</summary>')
      expect(template, type).toContain("results.filter(x=>x.type==='" + type + "')")
    }
    const groups = template.split('<details class="result-tab"').slice(1)
    const newOnes = groups.filter((g) => /<summary role="tab">(文档|流程|组织)<\/summary>/.test(g))
    expect(newOnes.length).toBe(3)
    for (const g of newOnes) expect(g.split('\n')[0]).not.toContain('open')
  })

  it('② 每条 .result-item 都是 role=button + tabindex=0，支持鼠标与 Enter/Space', () => {
    const rows = resultRows(code)
    expect(rows.length).toBe(6)
    for (const row of rows) expect(isClickableAttributes(row), row).toBe(true)
  })

  it('③ 去向按类型分发：doc → 文档详情、process → 待办、org → 人员详情，不新增假路由', () => {
    expect(code).toContain("import { useRouter } from 'vue-router'")
    const body = code.slice(code.indexOf('function openResult'), code.indexOf('function countOf'))
    const targets = body.split('\n').filter((l) => l.includes('router.push('))
    expect(targets.length).toBe(3)
    expect(targets[0]).toContain('/content/detail/')
    expect(targets[0]).toContain('?source=document')
    expect(targets[1]).toContain("'/workbench/todo'")
    expect(targets[2]).toContain("'/org/person/'")
  })

  it('④ doSearch 解包 docList/processList/personList，并用 Array.isArray 兜底缺键', () => {
    const body = doSearchBody(src)
    for (const key of ['docList', 'processList', 'personList']) {
      expect(body).toContain('const ' + key + ': any[] = Array.isArray(envelope.' + key + ') ? envelope.' + key + ' : []')
      expect(body).toContain('...' + key + '.map(')
    }
  })

  it('⑤ 结果区顶部显示「共 N 条」与五域条数摘要', () => {
    expect(template).toContain('共 {{ results.length }} 条')
    for (const [label, type] of [['文档', 'doc'], ['流程', 'process'], ['组织', 'org'], ['设计', 'design'], ['视图', 'view']]) {
      expect(template).toContain(label + " {{ countOf('" + type + "') }}")
    }
  })

  it('⑥ 既有 tab 文案与 role=tablist 结构零改动', () => {
    expect(template).toContain('<div class="result-tabs" role="tablist" aria-label="结果分类" data-testid="search-results-tabs">')
    for (const label of ['全部结果', '查询设计', '查询视图']) {
      expect(template).toContain('<summary role="tab">' + label + '</summary>')
    }
  })

  it('⑦ 副标题不再只写两个域，占位符与三域能力一致', () => {
    expect(subtitleCoversThreeDomains(src)).toBe(true)
    expect(template).toContain('placeholder="搜索文档、流程、组织..."')
  })

  it('⑧ 反证一：删掉 docList 解包行 → ④ 的守卫失守', () => {
    const line = 'const docList: any[] = Array.isArray(envelope.docList) ? envelope.docList : []'
    expect(hasDocUnpack(src)).toBe(true) // 实算：true
    const mutated = src.replace(line, '')
    expect(mutated).not.toBe(src)
    expect(hasDocUnpack(mutated)).toBe(false) // 实算：false（envelope.docList 已不存在）
  })

  it('⑨ 反证二：第一条结果行改回不可点击的 <li> → ② 的守卫失守', () => {
    const row = firstResultRow(code)
    expect(isClickableRow(code)).toBe(true) // 实算：true
    const attrs = ' role="button" tabindex="0" @click="openResult(r)" @keydown.enter.prevent="openResult(r)" @keydown.space.prevent="openResult(r)"'
    expect(row).toContain(attrs)
    const mutated = code.replace(row, row.replace(attrs, ''))
    expect(mutated).not.toBe(code)
    expect(isClickableRow(mutated)).toBe(false) // 实算：false
  })

  it('⑩ 反证三：副标题改回只写两个域 → ⑦ 的守卫失守', () => {
    expect(subtitleCoversThreeDomains(src)).toBe(true) // 实算：true
    const mutated = src.replace('，并已接入文档、流程与组织', '')
    expect(mutated).not.toBe(src)
    expect(subtitleCoversThreeDomains(mutated)).toBe(false) // 实算：false
  })
})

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

  it('⑪ 运行时：三组渲染真实信封数据，摘要显示五域条数，组织行不回显手机号/邮箱', async () => {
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

  it('⑫ 运行时：文档行点击跳详情、流程行 Enter 跳待办、组织行跳账号管理；design 行不可跳', async () => {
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
})

