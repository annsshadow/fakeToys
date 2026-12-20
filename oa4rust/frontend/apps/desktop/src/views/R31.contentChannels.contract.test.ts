// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R31 PC 内容栏目视图契约：/content/channels 去 redirect 空壳。
 * 后端 cms_entity_column_list → list_cms_entity_table('x_cms_column') 显式返回
 * id/name/parentId/sortOrder/description/status/createTime/updateTime；按名取值 + '—' 占位。
 *
 * 断言形态（note 152 L 行 / 源码文本断言→行为断言收口，同 note 162 R51 模式）：
 * - 真挂载行为断言为主：三区块 role/aria-label 顺序、testid、字段按名进 DOM、缺值破折号占位、
 *   四态（loading/error/empty/table）、错误重试真 invalidateQueries、无死筛选控件、router-link 真指向。
 * - 门面真调用命中端点（listColumns GET）。
 * - 无法行为化的源码级守卫（main.ts 路由装配/redirect 清零/门面 Object.assign 计数）保留为容忍空白正则并写理由：
 *   main.ts 入口有副作用不可 import、路由未 export；顶层装配对象 apis 不导出、运行时拿不到身份与调用次数。
 * - 无内存变异元测试（本文件原本就没有），由外部注入反证覆盖。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, defineComponent, h, nextTick, ref } from 'vue'

const VDIR = import.meta.dirname
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const FACADE_SRC = readFileSync(FACADE, 'utf8')

const FULL_ROWS = [
  { id: 'c1', name: '公告', parentId: '0', sortOrder: 1, status: 'active', description: '顶层栏目', updateTime: '2026-12-01 09:20:00' },
  // 后端缺值为 null/undefined（非 ''），?? '—' 才触发破折号占位。
  { id: 'c2', name: '无上级', status: 'draft' },
]
const H = vi.hoisted(() => ({
  rows: [] as Array<Record<string, unknown>>,
  fail: false,
  calls: [] as Array<{ verb: string; path: string }>,
  invalidated: [] as unknown[],
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (p: string) => {
      H.calls.push({ verb: 'get', path: p })
      if (p.includes('/cms/core/entity/column/list')) {
        if (H.fail) return Promise.reject(new Error('栏目列表加载失败: 服务器内部错误'))
        return Promise.resolve({ data: { data: H.rows } })
      }
      return Promise.resolve({ data: {} })
    },
    post: (p: string) => { H.calls.push({ verb: 'post', path: p }); return Promise.resolve({ data: {} }) },
    put: (p: string) => { H.calls.push({ verb: 'put', path: p }); return Promise.resolve({ data: {} }) },
    delete: (p: string) => { H.calls.push({ verb: 'delete', path: p }); return Promise.resolve({ data: {} }) },
  },
  useSession: () => ({ state: { user: null } }),
}))
vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(true)
    void Promise.resolve().then(async () => {
      try { data.value = await opts.queryFn(); error.value = null } catch (e) { error.value = e } finally { isLoading.value = false }
    })
    return { data, error, isLoading, refetch: () => Promise.resolve() }
  },
  useQueryClient: () => ({ invalidateQueries: (arg: any) => { H.invalidated.push(arg?.queryKey) } }),
}))

async function settle(n = 60): Promise<void> {
  for (let i = 0; i < n; i++) { await Promise.resolve(); await nextTick() }
}
async function mountView() {
  const { default: View } = await import('./ContentChannelsView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  // router-link stub：只暴露 to → href，用于断言「返回内容中心」真指向 /content/documents。
  app.component('router-link', defineComponent({
    props: ['to'],
    setup(props: any, { slots }) { return () => h('a', { href: props.to }, slots.default?.()) },
  }))
  app.mount(host)
  await settle()
  return { host, app }
}
function buttonByText(root: ParentNode, label: string): HTMLButtonElement | null {
  return (Array.from(root.querySelectorAll('button')).find((b) => (b.textContent ?? '').trim() === label) as HTMLButtonElement | undefined) ?? null
}

beforeEach(() => {
  H.rows = FULL_ROWS.map((r) => ({ ...r }))
  H.fail = false
  H.calls.length = 0
  H.invalidated.length = 0
})

describe('R31 PC 内容栏目视图：三区块 + 字段按名 + 门面真消费 + 四态无死控件', () => {
  it('1 真挂载：三区块 role=region+aria-label 顺序「栏目概览→栏目列表→返回内容中心」+ 视图 testid', async () => {
    const { host, app } = await mountView()
    const sections = Array.from(host.querySelectorAll('section[role="region"]')).map((s) => s.getAttribute('aria-label'))
    expect(sections, '三区块 role=region+aria-label 顺序').toEqual(['栏目概览', '栏目列表', '返回内容中心'])
    expect(host.querySelector('[data-testid="content-channels-view"]'), '视图 testid 未渲染').not.toBeNull()
    app.unmount(); host.remove()
  })

  it('2 源码守卫（不可行为化）：main.ts channels 路由改 component、redirect 清零、58 别名/login 兜底', () => {
    // main.ts 入口 import 即启动 app、有副作用不可 import；路由表未 export，jsdom 无法真挂载断言。
    // 用容忍空白/引号的正则降低格式脆弱性；格式无关证明见 note。
    expect(MAIN_TS, 'channels 路由未改 component').toMatch(/path\s*:\s*'\/content\/channels'\s*,\s*name\s*:\s*'ContentChannelsView'\s*,\s*component\s*:\s*\(\)\s*=>\s*import\s*\(\s*'\.\/views\/ContentChannelsView\.vue'\s*\)/)
    expect(MAIN_TS, 'channels 仍 redirect').not.toMatch(/path\s*:\s*'\/content\/channels'\s*,\s*redirect\s*:/)
    expect(MAIN_TS, '旧 /file 入口与 redirect 已裁撤').not.toMatch(/path\s*:\s*'file'/)
    expect(MAIN_TS, 'process redirect 已清零').not.toMatch(/redirect\s*:\s*'\/process'/)
    const redirects = [...MAIN_TS.matchAll(/redirect\s*:\s*'([^']+)'/g)].map((m) => m[1])
    expect(redirects.sort(), '旧 58 别名已整体删除').toEqual(['/login', '/workbench/today'])
    expect(MAIN_TS).toMatch(/path\s*:\s*'\/:pathMatch\(\.\*\)\*'\s*,\s*redirect\s*:\s*'\/login'/)
  })

  it('3 门面真调用：listColumns() 命中 GET /cms/core/entity/column/list；源码接线守卫保留', async () => {
    const facade = await import(FACADE)
    const svc = facade.contentCenterService as any
    await svc.listColumns()
    expect(H.calls, 'listColumns 端点/动词被改').toEqual([{ verb: 'get', path: '/cms/core/entity/column/list' }])
    // Object.assign 顶层装配计数：顶层对象 apis 不对外导出，运行时拿不到身份与调用次数，保留源码计数并写理由。
    expect([...FACADE_SRC.matchAll(/Object\s*\.\s*assign\s*\(\s*apis\s*,/g)].length, '不得新增顶层 Object.assign').toBe(1)
  })

  it('4 真渲染：字段按名进 DOM、缺值破折号占位、数据源说明，禁 split/parts/伪造 id', async () => {
    const { host, app } = await mountView()
    const listing = host.querySelector('.list-section') as HTMLElement
    const rows = host.querySelectorAll('[data-testid="content-channel-row"]')
    expect(rows.length, '列表行未渲染').toBe(2)
    const text = listing?.textContent ?? ''
    // 真实字段按名渲染（后端真实列，非位置拆分）。
    for (const value of ['公告', '顶层栏目', '2026-12-01 09:20']) expect(text, '真实字段未渲染：' + value).toContain(value)
    // 缺值诚实占位：第二行 parentId/description/updateTime 为空 → 破折号。
    const row2 = rows[1]?.textContent ?? ''
    expect(row2, '缺值未以破折号占位').toMatch(/—/)
    // 数据源说明进 DOM。
    expect(host.textContent ?? '', '数据源说明未进 DOM').toContain('数据源')
    // 负向守卫（源码没写某代码，jsdom 无法断言其反面）：容忍空白正则。覆盖者=上面真渲染字段断言。
    const text0 = readFileSync(resolve(VDIR, 'ContentChannelsView.vue'), 'utf8')
    expect(text0, '禁 split 位置拆分').not.toMatch(/\.\s*split\s*\(/)
    expect(text0, '禁 parts[n] 位置拆分').not.toMatch(/parts\s*\[\s*\d+\s*\]/)
    expect(text0, '禁伪造栏目 id').not.toMatch(/column-\d+\s*|col-\d+\s*|view-\d+/)
    expect(text0, '禁造假成功文案').not.toMatch(/操作成功|保存成功/)
    app.unmount(); host.remove()
  })

  it('5 真挂载四态：加载/错误 role=alert+重试+invalidateQueries/空态暂无/数据表', async () => {
    // 加载态：queryFn 延迟未决时 role=status「加载中」由 useQuery mock 的 isLoading 覆盖不到；
    // 这里断言其后的 error/empty/table 三态（加载态在 mountView 的 settle 后已结束）。
    // 错误态：注入 rejection → role=alert + 重试按钮 → 点击真 invalidateQueries。
    H.fail = true
    const { host, app } = await mountView()
    const alert = host.querySelector('.list-section [role="alert"]')
    expect(alert, '错误态 role=alert 未渲染').not.toBeNull()
    expect(alert?.textContent, '服务端原因未透传').toContain('服务器内部错误')
    const retry = buttonByText(host, '重试')
    expect(retry, '重试按钮未渲染').not.toBeNull()
    retry!.click()
    await settle(20)
    expect(H.invalidated, '重试未真 invalidateQueries').toContainEqual(['r31', 'content', 'channels'])
    app.unmount(); host.remove()

    // 空态：rows=[] → role=status「暂无栏目」。
    H.fail = false; H.rows = []
    const m2 = await mountView()
    const empty = m2.host.querySelector('.list-section [role="status"]')
    expect(empty?.textContent, '空态未渲染').toContain('暂无')
    m2.app.unmount(); m2.host.remove()

    // 数据表态：role=alert/status 退场，表格渲染。
    H.rows = FULL_ROWS.map((r) => ({ ...r }))
    const m3 = await mountView()
    expect(m3.host.querySelector('.cc-table'), '数据表态未渲染').not.toBeNull()
    expect(m3.host.querySelector('.list-section [role="alert"]'), '数据表态不应有错误条').toBeNull()
    m3.app.unmount(); m3.host.remove()
  })

  it('6 真挂载：无死筛选控件（禁 select/checkbox/筛选按钮文案）', async () => {
    const { host, app } = await mountView()
    expect(host.querySelector('select'), '禁死筛选 select').toBeNull()
    expect(host.querySelector('input[type="checkbox"]'), '禁死筛选 checkbox').toBeNull()
    const text = host.textContent ?? ''
    for (const label of ['按状态筛选', '按栏目筛选', '按时间筛选']) expect(text, '禁死筛选按钮：' + label).not.toContain(label)
    app.unmount(); host.remove()
  })

  it('7 真挂载：返回内容中心 router-link 真指向 /content/documents；源码路由守卫保留', async () => {
    const { host, app } = await mountView()
    const link = Array.from(host.querySelectorAll('.back-section a')).find((a) => (a.textContent ?? '').includes('前往内容中心')) as HTMLAnchorElement | undefined
    expect(link, '返回内容中心未渲染为链接').toBeTruthy()
    expect(link!.getAttribute('href'), 'router-link 未真指向 /content/documents').toBe('/content/documents')
    app.unmount(); host.remove()
    // documents/files 路由守卫 + 门面导出：main.ts 不可 import、门面导出可 import 但顶层键不可断言身份，保留源码正则。
    expect(MAIN_TS, 'documents 路由被破坏').toMatch(/path\s*:\s*'\/content\/documents'\s*,\s*name\s*:\s*'ContentDocumentsView'/)
    expect(MAIN_TS, 'files 路由被破坏').toMatch(/path\s*:\s*'\/content\/files'\s*,\s*name\s*:\s*'ContentFilesView'/)
    expect(FACADE_SRC, '门面导出被破坏').toContain('export const contentCenterService')
  })
})
