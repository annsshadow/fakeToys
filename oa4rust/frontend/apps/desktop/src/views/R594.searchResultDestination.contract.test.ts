// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R594 全局搜索：组织结果去向与单域截断提示。
 *
 * 正向：① 组织行跳人员详情且对 id 编码；② 文档/流程去向逐字未变；③ 截断说明用常量并对齐后端默认 limit；
 *       ④ 达到上限的域页签给出「已达上限」提示；⑤ 运行时 20 条组织结果时提示真实渲染且点击落到人员详情。
 * 反证（对真实源文件做一次性文本变异后断言守卫判红）：
 *       ⑥ 组织改回 /org/accounts；⑦ 去掉 encodeURIComponent；⑧ 常量换回魔法数 20；⑨ 去掉「已达上限」后缀。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'
import { createMemoryHistory, createRouter } from 'vue-router'
import SearchApp from './SearchApp.vue'

const mocks = vi.hoisted(() => ({
  post: vi.fn(),
  personList: Array.from({ length: 20 }, (_, i) => ({ id: 'p-' + i, name: '人员' + i, unitName: '研发部' })),
  envelope: {
    designList: [],
    viewList: [],
    docList: [{ id: 'doc-1', title: '季度报销制度', status: 'published', category: '' }],
    processList: [],
    personList: [] as { id: string; name: string; unitName: string }[],
  },
}))

vi.mock('@oa4rust/sdk', () => ({ api: { post: mocks.post } }))

const Blank = { render: () => null }
const source = readFileSync(resolve(import.meta.dirname, 'SearchApp.vue'), 'utf8')

/** 去掉模板注释与整行 // 注释，避免「注释里写了就算过」。 */
function stripComments(text: string): string {
  return text.replace(/<!--[\s\S]*?-->/g, '').replace(/^\s*\/\/.*$/gm, '')
}
const code = stripComments(source)

function openResultBody(src: string): string {
  const start = src.indexOf('function openResult')
  const end = src.indexOf('function countOf')
  return start >= 0 && end > start ? src.slice(start, end) : ''
}

/** 组织分支的完整 router.push 表达式（真实源码，不手写）。 */
function orgDestination(src = source): string {
  const line = openResultBody(src).split('\n').find((l) => l.includes("r?.type === 'org'")) ?? ''
  return line.slice(line.indexOf('router.push('))
}

function orgGoesToPersonDetail(src = source): boolean {
  return orgDestination(src).includes("router.push('/org/person/'")
}

function orgEncodesId(src = source): boolean {
  return orgDestination(src).includes('encodeURIComponent(String(r.id))')
}

/** 文档与流程分支逐字未变。 */
function docAndProcessUnchanged(src = source): boolean {
  const lines = openResultBody(src).split('\n')
  const docLine = lines.find((l) => l.includes("r?.type === 'doc'")) ?? ''
  const processLine = lines.find((l) => l.includes("r?.type === 'process'")) ?? ''
  return docLine.includes('router.push(')
    && docLine.includes('/content/detail/')
    && docLine.includes('encodeURIComponent(String(r.id))')
    && docLine.includes('?source=document')
    && processLine.trim() === "else if (r?.type === 'process') router.push('/workbench/todo')"
}

/** 截断说明：常量 + 对齐后端默认 limit 的注释 + role=note/testid + 如实文案。 */
function limitNoteHonest(src = source): boolean {
  const note = /<p class="result-limit-note"[^>]*data-testid="search-limit-note"[^>]*>([^<]*)<\/p>/.exec(src)?.[1] ?? ''
  return src.includes('const SEARCH_PER_DOMAIN_LIMIT = 20')
    && /queryview_search[\s\S]{0,120}默认 limit|默认 limit[\s\S]{0,120}queryview_search/.test(src)
    && src.includes('role="note"')
    && note.includes('每个来源最多返回前 {{ SEARCH_PER_DOMAIN_LIMIT }} 条；结果不全时请细化关键词。')
}

/** 五个域页签都在达到上限时给出后缀提示，且判定复用常量。 */
function limitSuffixRendered(src = source): boolean {
  return src.includes('return countOf(type) === SEARCH_PER_DOMAIN_LIMIT')
    && ['doc', 'process', 'org', 'design', 'view'].every((type) => src.includes('data-testid="tab-limit-' + type + '"'))
    && (src.match(/（已达上限）/g) ?? []).length >= 5
}

describe('R594 全局搜索组织去向与截断提示（源码守卫）', () => {
  it('① 组织结果跳人员详情 /org/person/<id>，且 id 经过 encodeURIComponent', () => {
    expect(orgGoesToPersonDetail()).toBe(true)
    expect(orgEncodesId()).toBe(true)
  })

  it('② 文档与流程分支逐字未变', () => {
    expect(docAndProcessUnchanged()).toBe(true)
  })

  it('③ summary 旁有 role=note 的截断说明，20 来自 SEARCH_PER_DOMAIN_LIMIT 并注明对齐后端默认 limit', () => {
    expect(limitNoteHonest()).toBe(true)
  })

  it('④ 任一域达到上限时页签给出「已达上限」提示', () => {
    expect(limitSuffixRendered()).toBe(true)
  })

  it('⑤ 反证：组织改回 /org/accounts → ① 判红', () => {
    expect(orgGoesToPersonDetail()).toBe(true)
    const mutated = source.replace("router.push('/org/person/' + encodeURIComponent(String(r.id)))", "router.push('/org/accounts')")
    expect(mutated).not.toBe(source)
    expect(orgGoesToPersonDetail(mutated)).toBe(false)
  })

  it('⑥ 反证：去掉 encodeURIComponent → ① 判红', () => {
    expect(orgEncodesId()).toBe(true)
    const mutated = source.replace("router.push('/org/person/' + encodeURIComponent(String(r.id)))", "router.push('/org/person/' + String(r.id))")
    expect(mutated).not.toBe(source)
    expect(orgEncodesId(mutated)).toBe(false)
  })

  it('⑦ 反证：删常量、说明写回魔法数 20 → ③ 判红', () => {
    expect(limitNoteHonest()).toBe(true)
    const mutated = source.replace('const SEARCH_PER_DOMAIN_LIMIT = 20', '').replace('{{ SEARCH_PER_DOMAIN_LIMIT }}', '20')
    expect(mutated).not.toBe(source)
    expect(limitNoteHonest(mutated)).toBe(false)
  })

  it('⑧ 反证：去掉「已达上限」后缀 → ④ 判红', () => {
    expect(limitSuffixRendered()).toBe(true)
    const mutated = source.replace(/（已达上限）/g, '')
    expect(mutated).not.toBe(source)
    expect(limitSuffixRendered(mutated)).toBe(false)
  })
})

describe('R594 运行时：截断提示与组织去向', () => {
  beforeEach(() => {
    mocks.envelope.personList = mocks.personList
    mocks.post.mockResolvedValue({ data: mocks.envelope })
  })

  async function flush(): Promise<void> {
    for (let i = 0; i < 40; i++) {
      await Promise.resolve()
      await nextTick()
    }
  }

  it('⑨ 组织 20 条时显示截断说明与「已达上限」，未达上限的域不显示；点击组织行落到人员详情', async () => {
    document.body.innerHTML = ''
    const host = document.createElement('div')
    document.body.appendChild(host)
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [
        { path: '/content/search', component: Blank },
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
    input.value = 'E2E'
    input.dispatchEvent(new Event('input'))
    await nextTick()
    host.querySelector('form')?.dispatchEvent(new Event('submit', { cancelable: true, bubbles: true }))
    await flush()

    const note = host.querySelector('[data-testid="search-limit-note"]')
    expect(note?.getAttribute('role')).toBe('note')
    expect(note?.textContent).toContain('每个来源最多返回前 20 条；结果不全时请细化关键词。')
    const orgTab = [...host.querySelectorAll('details.result-tab')].find((d) => d.querySelector('summary')?.textContent?.trim() === '组织')
    expect(orgTab?.querySelector('[data-testid="tab-limit-org"]')).not.toBeNull()
    const docTab = [...host.querySelectorAll('details.result-tab')].find((d) => d.querySelector('summary')?.textContent?.trim() === '文档')
    expect(docTab?.querySelector('[data-testid="tab-limit-doc"]')).toBeNull()

    const orgRow = orgTab?.querySelector('.result-item') as HTMLElement
    orgRow.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await flush()
    expect(router.currentRoute.value.fullPath).toBe('/org/person/p-0')
  })
})
