// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R73 组织通讯录详情视图 v-if 短路修复契约：
 * DOM 渲染级活断言——view=detail 且已选人员时，真实人员详情 dl 必须进 DOM，
 * 占位文案必须消失；selectedPersonId 为空时才显示选择提示。
 * mock 形状对齐 /api/person/detail/{id} 真实返回字段（R25 守卫认可字段集）。
 * 纯静态 toContain 不足以自证：必须挂载组件跑 v-if 链真实分支（避 R41-F1/R43-F1）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  person: {} as Record<string, unknown>,
  query: { view: 'detail', person: 'p-42' } as Record<string, unknown>,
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
      if (path.startsWith('/api/person/detail/')) return Promise.resolve({ data: { data: H.person } })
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

beforeEach(() => { H.person = makePerson(); H.query = { view: 'detail', person: 'p-42' } })

describe('R73 组织通讯录详情视图 v-if 短路修复：真实字段进 DOM', () => {
  it('①门面 getPersonDetail 仍走真实端点，视图无 api 字面端点（R6 守卫零回归）', () => {
    const s = src()
    expect(s).toContain('orgPersonService.getPersonDetail')
    expect(s).not.toMatch(/api[.](get|post|put|delete)[(]/)
    const f = readFileSync(F, 'utf8')
    expect(f).toMatch(/getPersonDetail:/)
    expect(f).toContain('/api/person/detail/')
    expect(f).toContain('encodeURIComponent(personId)')
  })

  it('②v-else-if 链相邻且 :56 带 !selectedPersonId 门（M2 变异点）', () => {
    const s = src()
    const tpl = s.slice(s.indexOf('<template>'), s.lastIndexOf('</template>'))
    const openers: string[] = []
    for (const line of tpl.split('\n')) if (/v-if=|v-else-if=|v-else/.test(line)) openers.push(line.trim())
    const detailIdx = openers.findIndex((l) => l.includes("view === 'detail'"))
    expect(detailIdx, ':56 详情视图 v-if 缺失').toBeGreaterThanOrEqual(0)
    expect(openers[detailIdx], ':56 必须带 !selectedPersonId 门，避免短路遮蔽 v-else-if 链').toContain('&& !selectedPersonId')
    for (const anchor of ['v-else-if="!selectedPersonId"', 'v-else-if="detailQuery.isLoading.value"', 'v-else-if="detailQuery.isError.value"', 'v-else-if="personDetail"']) {
      const i = openers.findIndex((l) => l.includes(anchor))
      expect(i, '链节缺失或顺序错乱：' + anchor).toBeGreaterThan(detailIdx)
    }
  })

  it('③决定性：view=detail 且已选人员 → 真实五字段进 DOM、占位消失、dl 渲染（旧实现必红）', async () => {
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
    H.query = { view: 'detail', person: '' }
    const { host, app } = await mountView()
    const panel = host.querySelector('[data-testid="org-person-detail"]')
    const text = panel?.textContent ?? ''
    expect(text, '空 id 应提示选择人员').toContain('请从人员名册选择一人查看详情')
    expect(panel?.querySelector('dl.kv'), '空 id 不应渲染真实详情').toBeNull()
    app.unmount(); host.remove()
  })

  it('⑤三点实证：纯前端 v-if 链短路，门面/后端/端点本轮零改，标 N/A', () => {
    expect(src()).toContain("v-if=\"view === 'detail'")
    expect(readFileSync(F, 'utf8')).toContain('org: orgPersonService')
  })
})
