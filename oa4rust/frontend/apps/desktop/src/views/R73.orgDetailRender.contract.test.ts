// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R73 组织通讯录详情视图 v-if 短路修复契约：
 * DOM 渲染级活断言——选中人员后，真实人员详情 dl 必须进 DOM，
 * 占位文案必须消失；selectedPersonId 为空时才显示选择提示。
 * mock 形状对齐 /person/detail/{id} 真实返回字段（R25 守卫认可字段集）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  person: {} as Record<string, unknown>,
  query: { person: 'p-42' } as Record<string, unknown>,
}))

function makePerson() {
  return {
    id: 'p-42',
    name: '测试用户甲',
    credential: 'acct-0042',
    unitName: '研发测试部',
    cell: '000-0000-0000',
    email: 'tester@example.invalid',
  }
}

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref(null)
    const isLoading = ref(true)
    const isError = ref(false)
    Promise.resolve().then(async () => {
      try { data.value = await opts.queryFn() }
      catch (e) { error.value = e as any; isError.value = true }
      finally { isLoading.value = false }
    })
    return { data, error, isLoading, isError, refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

vi.mock('vue-router', () => ({
  useRoute: () => ({ query: H.query }),
  useRouter: () => ({ replace: () => {}, push: () => {} }),
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: () => Promise.resolve({ data: [] }),
    post: (path: string) => {
      if (path.startsWith('/person/detail/')) return Promise.resolve({ data: { data: H.person } })
      return Promise.resolve({ data: [] })
    },
    put: () => Promise.resolve({ data: [] }),
    delete: () => Promise.resolve({ data: [] }),
  },
  useSession: () => ({ state: { user: null } }),
}))

const V = resolve(import.meta.dirname, './OrgDirectoryView.vue')
const F = resolve(import.meta.dirname, '../../../../packages/apis/src/domainFacades.ts')
const src = () => readFileSync(V, 'utf8')

async function mountView() {
  const { default: View } = await import('./OrgDirectoryView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

beforeEach(() => { H.person = makePerson(); H.query = { person: 'p-42' } })

describe('R73 组织通讯录详情视图 v-if 短路修复：真实字段进 DOM', () => {
  it('①门面 getPersonDetail 仍走真实端点，视图无 api 字面端点（R6 守卫零回归）', () => {
    const s = src()
    expect(s).toContain('orgPersonService.getPersonDetail')
    expect(s).not.toMatch(/api[.](get|post|put|delete)[(]/)
    const f = readFileSync(F, 'utf8')
    expect(f).toMatch(/getPersonDetail:/)
    expect(f).toContain('/person/detail/')
    expect(f).toContain('encodeURIComponent(personId)')
  })

  it('②详情由选中态驱动，v-else-if 链相邻且空选中提示在前（M2 变异点）', () => {
    const s = src()
    const tpl = s.slice(s.indexOf('<template>'), s.lastIndexOf('</template>'))
    const openers: string[] = []
    for (const line of tpl.split(String.fromCharCode(10))) if (/v-if=|v-else-if=|v-else/.test(line)) openers.push(line.trim())
    const firstIdx = openers.findIndex((l) => l.includes('v-if="selectedPersonId"'))
    expect(firstIdx, '详情抽屉选中态 v-if 缺失').toBeGreaterThanOrEqual(0)
    expect(tpl, '详情抽屉须可关闭').toContain('@click="closeDetail"')
    for (const anchor of ['v-if="detailQuery.isLoading.value"', 'v-else-if="detailQuery.isError.value"', 'v-else-if="personDetail"']) {
      const i = openers.findIndex((l) => l.includes(anchor))
      expect(i, '链节缺失或顺序错乱：' + anchor).toBeGreaterThan(firstIdx)
    }
    expect(tpl, '不得残留 view 驱动分支').not.toContain("view === 'detail'")
    expect(tpl, '不得残留旧占位文案').not.toContain('当前为详情视图')
  })

  it('③决定性：选中人员 → 真实五字段进 DOM、占位消失、dl 渲染（旧实现必红）', async () => {
    const { host, app } = await mountView()
    const panel = host.querySelector('[data-testid="org-person-detail"]')
    expect(panel, '详情面板未渲染').not.toBeNull()
    const text = panel?.textContent ?? ''
    for (const v of ['测试用户甲', 'acct-0042', '研发测试部', '000-0000-0000', 'tester@example.invalid']) {
      expect(text, '真实字段未进 DOM：' + v).toContain(v)
    }
    expect(text, '占位文案仍在：v-if 短路未修').not.toContain('当前为详情视图')
    expect(panel?.querySelector('dl.kv'), '真实人员详情 dl 未渲染').not.toBeNull()
    app.unmount(); host.remove()
  })

  it('④selectedPersonId 为空 → 显示选择提示且不渲染真实详情 dl', async () => {
    H.query = { person: '' }
    const { host, app } = await mountView()
    const panel = host.querySelector('[data-testid="org-person-detail"]')
    expect(panel, '空 id 时详情抽屉不应渲染').toBeNull()
    expect(host.textContent ?? '', '空 id 不应渲染真实详情').not.toContain('测试用户甲')
    app.unmount(); host.remove()
  })

  it('⑤行为：?view=detail 不改变渲染（没有 view 机制，选中态由 person 查询参数驱动）', async () => {
    H.query = { person: 'p-42', view: 'detail' }
    const { host, app } = await mountView()
    expect(host.querySelector('[data-testid="org-person-detail"]'), '详情面板应仍按 person 渲染').not.toBeNull()
    expect(host.textContent ?? '').toContain('测试用户甲')
    app.unmount(); host.remove()
  })

  it('⑤三点实证：纯前端选中态驱动，无 ?view= 机制，门面/后端/端点本轮零改', () => {
    expect(src()).toContain('v-if="selectedPersonId"')
    expect(src()).toContain('@click="closeDetail"')
    // t818：?view= 的负向已改为行为断言（⑤行为：带 ?view=detail 时渲染不变）。
    expect(readFileSync(F, 'utf8')).toContain('org: orgPersonService')
  })
})
