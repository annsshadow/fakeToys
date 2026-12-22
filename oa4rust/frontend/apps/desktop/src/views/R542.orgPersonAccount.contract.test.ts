// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R542（t172）人员详情抽屉「账号」列契约：
 *  - 读 person（登录账号），空串回落「—」，不再回落 personDetail.id（裸 UUID 直出）；
 *  - 保留 credential 兼容回落（R73 的 mock 只给 credential）；
 *  - 账号为空时在 dl 之后渲染一条 role=note 的诚实说明，非空时不出现；
 *  - 姓名/部门/手机号/邮箱四行照旧走同一套兜底。
 *
 * t767：最后几条源码文本断言也行为化（真挂载 OrgDirectoryView）：
 * - ①（账号行读 person/credential/textOrDash、不回落 id）由 ②③④ 的挂载读数覆盖，删除；
 * - ⑤（其余四行表达式逐字）改为挂载后读 dd 真值；
 * - ⑥⑦⑧ 内存变异元测试删除，覆盖者 = 外部注入证明（本 note §3 实做一条）。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  person: {} as Record<string, unknown>,
  query: { person: 'p-42' } as Record<string, unknown>,
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref(null)
    const isLoading = ref(true)
    const isError = ref(false)
    Promise.resolve().then(async () => {
      try {
        data.value = await opts.queryFn()
      } catch (e) {
        error.value = e as any
        isError.value = true
      } finally {
        isLoading.value = false
      }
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

const NOTE_TESTID = 'org-person-account-note'
const NOTE_TEXT = '组织人员未关联登录账号；账号由账号体系单独维护。'

async function mountView(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./OrgDirectoryView.vue')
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
  for (let i = 0; i < 40; i++) {
    await Promise.resolve()
    await nextTick()
  }
  return { host, app }
}

function cells(host: HTMLElement): string[] {
  const dl = host.querySelector('[data-testid="org-person-detail"] dl')
  return Array.from(dl?.querySelectorAll('dd') ?? []).map((dd) => dd.textContent?.trim() ?? '')
}

beforeEach(() => {
  H.query = { person: 'p-42' }
})

describe('R542 人员详情抽屉账号列：挂载行为', () => {
  it('② person 有值 → 显示真实账号，不显示说明', async () => {
    H.person = { id: 'p-42', name: '甲', person: 'zhangsan', unitName: '研发测试部', cell: '000', email: 'a@example.invalid' }
    const { host, app } = await mountView()
    expect(cells(host)[1]).toBe('zhangsan')
    expect(host.querySelector('[data-testid="' + NOTE_TESTID + '"]')).toBeNull()
    app.unmount()
    host.remove()
  })

  it('③ person 缺失但 credential 有值（R73 mock 形状）→ 兼容回落 credential，不显示说明', async () => {
    H.person = { id: 'p-42', name: '甲', credential: 'acct-0042' }
    const { host, app } = await mountView()
    expect(cells(host)[1]).toBe('acct-0042')
    expect(host.querySelector('[data-testid="' + NOTE_TESTID + '"]')).toBeNull()
    app.unmount()
    host.remove()
  })

  it('④ person 空串且无 credential → 显示「—」而不是 UUID，并出现 role=note 说明', async () => {
    H.person = { id: '87ff3f7b-8c94-49fb-ba40-1458b17d74cc', name: '甲', person: '' }
    const { host, app } = await mountView()
    expect(cells(host)[1]).toBe('—')
    expect(host.textContent ?? '').not.toContain('87ff3f7b-8c94-49fb-ba40-1458b17d74cc')
    const note = host.querySelector('[data-testid="' + NOTE_TESTID + '"]') as HTMLElement
    expect(note).not.toBeNull()
    expect(note.getAttribute('role')).toBe('note')
    expect(note.textContent?.trim()).toBe(NOTE_TEXT)
    expect(host.querySelectorAll('[data-testid="' + NOTE_TESTID + '"]')).toHaveLength(1)
    app.unmount()
    host.remove()
  })

  it('⑤（原源码逐字断言改行为）姓名/账号/部门/手机号/邮箱五行都渲染真值', async () => {
    H.person = {
      id: 'p-42',
      name: '甲',
      person: 'zhangsan',
      unitName: '研发测试部',
      cell: '13800000000',
      email: 'a@example.invalid',
    }
    const { host, app } = await mountView()
    expect(cells(host)).toEqual(['甲', 'zhangsan', '研发测试部', '13800000000', 'a@example.invalid'])
    app.unmount()
    host.remove()
  })
})
