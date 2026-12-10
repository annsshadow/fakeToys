// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R542（t172）人员详情抽屉「账号」列契约：
 *  - 读 person（登录账号），空串回落「—」，不再回落 personDetail.id（裸 UUID 直出）；
 *  - 保留 credential 兼容回落（R73 的 mock 只给 credential）；
 *  - 账号为空时在 dl 之后渲染一条 role=note 的诚实说明，非空时不出现；
 *  - 姓名/部门/手机号/邮箱四行表达式逐字不变。
 * 正向 5 条（含 3 条运行时挂载）+ 变异反证 3 条（断言真实失败输出）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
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
      try { data.value = await opts.queryFn() } catch (e) { error.value = e as any; isError.value = true } finally { isLoading.value = false }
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

const VIEW = resolve(import.meta.dirname, './OrgDirectoryView.vue')
const SRC = readFileSync(VIEW, 'utf8')
const NOTE_TESTID = 'org-person-account-note'
const NOTE_TEXT = '组织人员未关联登录账号；账号由账号体系单独维护。'

function accountLine(src: string): string {
  return src.split('\n').find((line) => line.includes('<dt>账号</dt>')) ?? ''
}

/** 正向守卫：账号行读 person、保留 credential、不回落 id、用 textOrDash 兜底。 */
function checkAccountRow(src: string): void {
  const line = accountLine(src)
  if (!line) throw new Error('账号行缺失')
  if (/personDetail\.id/.test(line)) throw new Error('账号行回落到 personDetail.id')
  if (!line.includes('personDetail.person')) throw new Error('账号行未读 person')
  if (!line.includes('personDetail.credential')) throw new Error('缺少 credential 兼容回落')
  if (!line.includes('textOrDash(')) throw new Error('未使用 textOrDash 兜底')
}

function failureOf(fn: () => void): string {
  try { fn(); return '' } catch (error) { return error instanceof Error ? error.message : String(error) }
}

async function mountView(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./OrgDirectoryView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

function cells(host: HTMLElement): string[] {
  const dl = host.querySelector('[data-testid="org-person-detail"] dl')
  return Array.from(dl?.querySelectorAll('dd') ?? []).map((dd) => dd.textContent?.trim() ?? '')
}

beforeEach(() => { H.query = { person: 'p-42' } })

describe('R542 人员详情抽屉账号列：正向', () => {
  it('①源码：账号行 textOrDash(person ?? credential)，无 id 回落', () => {
    expect(() => checkAccountRow(SRC)).not.toThrow()
    expect(accountLine(SRC)).toContain('{{ textOrDash(personDetail.person ?? personDetail.credential) }}')
    expect(SRC).toContain("import { textOrDash } from '../utils/display'")
  })

  it('②运行时：person 有值 → 显示真实账号，不显示说明', async () => {
    H.person = { id: 'p-42', name: '甲', person: 'zhangsan', unitName: '研发测试部', cell: '000', email: 'a@example.invalid' }
    const { host, app } = await mountView()
    expect(cells(host)[1]).toBe('zhangsan')
    expect(host.querySelector('[data-testid="' + NOTE_TESTID + '"]')).toBeNull()
    app.unmount(); host.remove()
  })

  it('③运行时：person 缺失但 credential 有值（R73 mock 形状）→ 兼容回落 credential，不显示说明', async () => {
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

  it('⑤其余四行表达式逐字未改', async () => {
    for (const line of [
      "            <dt>姓名</dt><dd>{{ String(personDetail.name ?? personDetail.userName ?? '—') }}</dd>",
      "            <dt>部门</dt><dd>{{ String(personDetail.unitName ?? personDetail.unit ?? '—') }}</dd>",
      "            <dt>手机号</dt><dd>{{ String(personDetail.cell ?? personDetail.phone ?? '—') }}</dd>",
      "            <dt>邮箱</dt><dd>{{ String(personDetail.email ?? '—') }}</dd>",
    ]) expect(SRC).toContain(line)
  })
})

describe('R542 变异反证', () => {
  it('⑥改回 personDetail.id 回落 → 判红', () => {
    const line = accountLine(SRC)
    const mutated = SRC.replace(line, line.replace('personDetail.credential)', 'personDetail.credential ?? personDetail.id)'))
    expect(mutated).not.toBe(SRC)
    expect(failureOf(() => checkAccountRow(mutated))).toBe('账号行回落到 personDetail.id')
  })

  it('⑦去掉 credential 兼容回落 → 判红', () => {
    const line = accountLine(SRC)
    const mutated = SRC.replace(line, line.replace(' ?? personDetail.credential', ''))
    expect(mutated).not.toBe(SRC)
    expect(failureOf(() => checkAccountRow(mutated))).toBe('缺少 credential 兼容回落')
  })

  it('⑧去掉 textOrDash（空串仍渲染成空白）→ 判红', () => {
    const line = accountLine(SRC)
    const mutated = SRC.replace(line, line.replace('textOrDash(personDetail.person ?? personDetail.credential)', 'personDetail.person ?? personDetail.credential'))
    expect(mutated).not.toBe(SRC)
    expect(failureOf(() => checkAccountRow(mutated))).toBe('未使用 textOrDash 兜底')
  })
})
