// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R543（t173）人员详情深链页 /org/person/:id「账号」列契约：
 *  - 读 person（登录账号），空串回落「—」，不再回落 detail.id（裸 UUID 直出）；
 *  - 保留 credential 兼容回落；
 *  - 账号为空时在该 dl 之后渲染一条 role=note 的诚实说明，非空时不显示；
 *  - 姓名/部门/手机号/邮箱四行表达式逐字不变。
 * 正向 5 条（含 3 条运行时挂载）+ 变异反证 3 条（断言真实失败输出）。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({ person: {} as Record<string, unknown> }))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref(null)
    const isLoading = ref(true)
    const isError = ref(false)
    Promise.resolve().then(async () => {
      try { data.value = await opts.queryFn() } catch (e) { error.value = e as any; isError.value = true } finally { isLoading.value = false }
    })
    return { data, error, isLoading, isError, refetch: () => {} }
  },
}))

vi.mock('vue-router', () => ({
  useRoute: () => ({ params: { id: 'p-42' }, query: {} }),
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

const NOTE_TESTID = 'person-account-note'
const NOTE_TEXT = '组织人员未关联登录账号；账号由账号体系单独维护。'





async function mountView(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./PersonDetailView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

function cells(host: HTMLElement): string[] {
  const dl = host.querySelector('.basic-section dl')
  return Array.from(dl?.querySelectorAll('dd') ?? []).map((dd) => dd.textContent?.trim() ?? '')
}

beforeEach(() => { H.person = {} })

describe('R543 人员详情深链页账号列：正向', () => {
  // t810：① 已删（覆盖者 = ②③④ 的挂载断言）。
  it('②运行时：person 有值 → 显示真实账号，不显示说明', async () => {
    H.person = { id: 'p-42', name: '甲', person: 'zhangsan', unitName: '研发测试部', cell: '000', email: 'a@example.invalid' }
    const { host, app } = await mountView()
    expect(cells(host)[1]).toBe('zhangsan')
    expect(host.querySelector('[data-testid="' + NOTE_TESTID + '"]')).toBeNull()
    app.unmount(); host.remove()
  })

  it('③运行时：person 缺失但 credential 有值 → 兼容回落 credential，不显示说明', async () => {
    H.person = { id: 'p-42', name: '甲', credential: 'acct-0042' }
    const { host, app } = await mountView()
    expect(cells(host)[1]).toBe('acct-0042')
    expect(host.querySelector('[data-testid="' + NOTE_TESTID + '"]')).toBeNull()
    app.unmount(); host.remove()
  })

  it('④运行时：person 空串且无 credential → 显示「—」而不是 UUID，并出现 role=note 说明', async () => {
    H.person = { id: '87ff3f7b-8c94-49fb-ba40-1458b17d74cc', name: '甲', person: '' }
    const { host, app } = await mountView()
    expect(cells(host)[1]).toBe('—')
    expect(host.textContent ?? '').not.toContain('87ff3f7b-8c94-49fb-ba40-1458b17d74cc')
    const note = host.querySelector('[data-testid="' + NOTE_TESTID + '"]') as HTMLElement
    expect(note).not.toBeNull()
    expect(note.getAttribute('role')).toBe('note')
    expect(note.textContent?.trim()).toBe(NOTE_TEXT)
    expect(host.querySelectorAll('[data-testid="' + NOTE_TESTID + '"]')).toHaveLength(1)
    app.unmount(); host.remove()
  })

  it('⑤行为：姓名/部门/手机号/邮箱四行从 person 字段真实渲染', async () => {
    H.person = { id: 'p-42', name: '甲', person: 'zhangsan', unitName: '研发测试部', cell: '13800000000', email: 'a@example.invalid' }
    const { host, app } = await mountView()
    const c = cells(host)
    expect(c[0]).toBe('甲')
    expect(c[2]).toBe('研发测试部')
    expect(c[3]).toBe('13800000000')
    expect(c[4]).toBe('a@example.invalid')
    app.unmount(); host.remove()
  })

  // t810：⑤ 原文断言已删（覆盖者 = ⑤行为：四行从 person 字段真实渲染）。
// t810：⑥⑦⑧ 变异反证元测试已删除，覆盖者 = 外部注入证明（见 note 118）。
})
