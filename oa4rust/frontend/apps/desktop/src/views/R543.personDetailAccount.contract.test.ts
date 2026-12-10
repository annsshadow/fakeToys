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
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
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

const VIEW = resolve(import.meta.dirname, './PersonDetailView.vue')
const SRC = readFileSync(VIEW, 'utf8')
const NOTE_TESTID = 'person-account-note'
const NOTE_TEXT = '组织人员未关联登录账号；账号由账号体系单独维护。'

function accountLine(src: string): string {
  return src.split('\n').find((line) => line.includes('<dt>账号</dt>')) ?? ''
}
function noteLine(src: string): string {
  return src.split('\n').find((line) => line.includes(NOTE_TESTID)) ?? ''
}

/** 正向守卫：账号行读 person、保留 credential、不回落 id、用 textOrDash 兜底。 */
function checkAccountRow(src: string): void {
  const line = accountLine(src)
  if (!line) throw new Error('账号行缺失')
  if (/detail\.id/.test(line)) throw new Error('账号行回落到 detail.id')
  if (!line.includes('detail.person')) throw new Error('账号行未读 person')
  if (!line.includes('detail.credential')) throw new Error('缺少 credential 兼容回落')
  if (!line.includes('textOrDash(')) throw new Error('未使用 textOrDash 兜底')
}

/** 正向守卫：说明行只在账号为空时显示。 */
function checkNote(src: string): void {
  const line = noteLine(src)
  if (!line) throw new Error('说明行缺失')
  if (!line.includes('v-if=')) throw new Error('说明行无条件显示')
  if (!line.includes("textOrDash(detail.person ?? detail.credential) === '—'")) throw new Error('说明行未按账号为空判断')
  if (!line.includes('role="note"')) throw new Error('说明行缺少 role=note')
  if (!line.includes(NOTE_TEXT)) throw new Error('说明行文案被改：' + line)
}

function failureOf(fn: () => void): string {
  try { fn(); return '' } catch (error) { return error instanceof Error ? error.message : String(error) }
}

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
  it('①源码：账号行 textOrDash(person ?? credential)，无 id 回落，说明行有条件', () => {
    expect(() => checkAccountRow(SRC)).not.toThrow()
    expect(() => checkNote(SRC)).not.toThrow()
    expect(accountLine(SRC)).toContain('{{ textOrDash(detail.person ?? detail.credential) }}')
  })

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

  it('⑤其余四行表达式逐字未改', () => {
    for (const line of [
      '            <dt>姓名</dt><dd>{{ textOrDash(detail.name ?? detail.userName) }}</dd>',
      '            <dt>部门</dt><dd>{{ textOrDash(detail.unitName ?? detail.unit) }}</dd>',
      '            <dt>手机号</dt><dd>{{ textOrDash(detail.cell ?? detail.phone) }}</dd>',
      '            <dt>邮箱</dt><dd>{{ textOrDash(detail.email) }}</dd>',
    ]) expect(SRC).toContain(line)
  })
})

describe('R543 变异反证', () => {
  it('⑥表达式改回 detail.credential ?? detail.id → 判红', () => {
    const line = accountLine(SRC)
    const mutated = SRC.replace(line, line.replace('textOrDash(detail.person ?? detail.credential)', 'textOrDash(detail.credential ?? detail.id)'))
    expect(mutated).not.toBe(SRC)
    expect(failureOf(() => checkAccountRow(mutated))).toBe('账号行回落到 detail.id')
  })

  it('⑦去掉 textOrDash（空串直出）→ 判红', () => {
    const line = accountLine(SRC)
    const mutated = SRC.replace(line, line.replace('textOrDash(detail.person ?? detail.credential)', 'detail.person ?? detail.credential'))
    expect(mutated).not.toBe(SRC)
    expect(failureOf(() => checkAccountRow(mutated))).toBe('未使用 textOrDash 兜底')
  })

  it('⑧说明行改成无条件显示 → 判红', () => {
    const line = noteLine(SRC)
    const mutated = SRC.replace(line, line.replace(/v-if="[^"]*"/, ''))
    expect(mutated).not.toBe(SRC)
    expect(failureOf(() => checkNote(mutated))).toBe('说明行无条件显示')
  })
})
