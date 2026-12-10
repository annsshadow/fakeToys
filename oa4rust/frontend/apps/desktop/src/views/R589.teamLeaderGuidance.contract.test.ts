// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R589：我的团队「设为负责人」的引导契约。
 * 正向：名册概览前提说明；403 / 未映射 / 非本团队 / 重复设置四类错误中文分类且保留后端原文；
 * 未映射时给出通讯录链接；未关联登录账号的成员按钮禁用并带 title。
 * 反证：删 403 分类、去 disabled、删中文说明，各自真实判红后再恢复。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createApp, h, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string; body: unknown }>,
  members: [] as Record<string, unknown>[],
  accounts: [] as Record<string, unknown>[],
  putError: '',
}))

const okEnvelope = (data: unknown) => ({ type: 'success', data })
const errEnvelope = (message: string) => ({ type: 'error', message })

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ method: 'get', path, body: undefined })
      if (path === '/org/team/members') return Promise.resolve(okEnvelope({ members: H.members, attendanceExceptions: [] }))
      if (path === '/departments/tree') return Promise.resolve(okEnvelope([{ id: 'unit-7', name: '研发部' }]))
      if (path === '/person/list/-/next/100') return Promise.resolve(okEnvelope(H.accounts))
      return Promise.resolve(okEnvelope([]))
    },
    post: (path: string, body?: unknown) => {
      H.calls.push({ method: 'post', path, body })
      return Promise.resolve(okEnvelope({ added: 1, skipped: 0 }))
    },
    put: (path: string, body?: unknown) => {
      H.calls.push({ method: 'put', path, body })
      return Promise.resolve(H.putError ? errEnvelope(H.putError) : okEnvelope({ previousLeaderId: 'l-1', leaderId: 'p-1', moved: 1 }))
    },
    delete: (path: string, options?: { body?: unknown }) => {
      H.calls.push({ method: 'delete', path, body: options?.body })
      return Promise.resolve(okEnvelope({ removed: 1 }))
    },
  },
  ApiError: class ApiError extends Error {
    status: number
    constructor(message: string, status = 0) { super(message); this.name = 'ApiError'; this.status = status }
  },
  extractErrorMessage: (response: unknown) => {
    const r = response as { type?: unknown; message?: unknown } | null
    return r?.type === 'error' ? String(r.message ?? '') : ''
  },
  useSession: () => ({ state: { value: { user: null } } }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const run = async () => {
      isLoading.value = true
      try { data.value = await opts.queryFn(); error.value = null } catch (e) { error.value = e } finally { isLoading.value = false }
    }
    void Promise.resolve().then(run)
    return { data, error, isLoading, refetch: run }
  },
}))

const VIEW = resolve(import.meta.dirname, 'MyTeamView.vue')
function viewSrc(): string { return readFileSync(VIEW, 'utf8') }

async function mountView() {
  const { default: View } = await import('./MyTeamView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  await settle()
  return { host, app }
}
async function settle(rounds = 200): Promise<void> { for (let i = 0; i < rounds; i++) { await Promise.resolve(); await nextTick() } }
function byText(host: HTMLElement, selector: string, text: string): HTMLElement {
  const el = [...host.querySelectorAll(selector)].find((n) => (n.textContent ?? '').includes(text))
  if (!el) throw new Error('未找到 ' + selector + ' "' + text + '"')
  return el as HTMLElement
}
function leaderButtons(host: HTMLElement): HTMLButtonElement[] {
  return [...host.querySelectorAll('button')].filter((b) => (b.textContent ?? '').includes('设为负责人')) as HTMLButtonElement[]
}
async function setLeaderError(message: string): Promise<{ host: HTMLElement; app: any }> {
  H.putError = message
  const mounted = await mountView()
  byText(mounted.host, 'button', '设为负责人').click()
  await settle()
  byText(mounted.host.querySelector('[data-testid="mt-write-confirm"]') as HTMLElement, 'button', '确认').click()
  await settle()
  return mounted
}
function errorText(host: HTMLElement): string { return host.querySelector('[data-testid="mt-write-error"]')?.textContent ?? '' }

function leaderErrorSource(source: string): string {
  const start = source.indexOf('function leaderErrorText(')
  const end = start < 0 ? -1 : source.indexOf('\n}', start)
  if (start < 0 || end < 0) throw new Error('未找到 leaderErrorText')
  return source.slice(start, end + 2)
}
function evalLeaderError(source: string): (error: unknown) => string {
  const body = leaderErrorSource(source)
    .replace('(error: unknown): string', '(error)')
    .replace(' as { status?: number } | null', '')
  return new Function('error', body + '\nreturn leaderErrorText(error)') as (error: unknown) => string
}

beforeEach(() => {
  H.calls.length = 0
  H.putError = ''
  H.members = [
    { id: 'p-1', name: '张工', mobile: '13800000000', email: 'zhang@example.test', unitId: 'unit-7', leaderId: 'l-1', teamName: 't-1' },
    { id: 'p-2', name: '李四', mobile: '13900000000', email: 'li@example.test', unitId: 'unit-7', leaderId: 'l-1', teamName: 't-1' },
  ]
  H.accounts = [{ id: 'a-1', uniqueId: 'u-1', name: 'zhang', mobile: '13800000000', email: 'zhang@example.test', locked: false }]
})

describe('R589 我的团队负责人引导', () => {
  it('①名册概览含负责人前提说明', async () => {
    const { host, app } = await mountView()
    expect(host.textContent).toContain('设为负责人的前提是：该成员已关联登录账号，且你本人是本团队负责人或管理员。')
    app.unmount(); host.remove()
  })

  it('②403 / ExceptionAccessDenied：中文引导 + 后端原文', async () => {
    const { host, app } = await setLeaderError('forbidden')
    expect(errorText(host)).toContain('你当前不是团队负责人，无法转移负责人；只有本团队负责人可以操作。')
    expect(errorText(host)).toContain('forbidden')
    app.unmount(); host.remove()
  })

  it('③未映射登录账号：中文引导 + 原文 + 通讯录链接', async () => {
    const raw = 'newLeaderId p-1 cannot be mapped to auth_person.unique_id by mobile/email; pass auth_person.unique_id'
    const { host, app } = await setLeaderError(raw)
    expect(errorText(host)).toContain('该成员未关联登录账号，无法成为负责人；请先到通讯录人员详情里「关联登录账号」。')
    expect(errorText(host)).toContain('cannot be mapped to auth_person.unique_id')
    expect(host.querySelector('[data-testid="mt-write-directory-link"] a')?.getAttribute('href')).toBe('/org/directory')
    app.unmount(); host.remove()
  })

  it('④非本团队：中文引导且保留原文', async () => {
    const { host, app } = await setLeaderError('newLeaderId p-1 must be a member of the team')
    expect(errorText(host)).toContain('该成员不在本团队，请先加入团队再设为负责人。')
    expect(errorText(host)).toContain('must be a member of the team')
    app.unmount(); host.remove()
  })

  it('⑤重复设置：中文引导', async () => {
    const { host, app } = await setLeaderError('newLeaderId p-1 must differ from leaderId')
    expect(errorText(host)).toContain('该成员已经是负责人，无需重复设置。')
    app.unmount(); host.remove()
  })

  it('⑥其余错误：保留「操作失败：<原文>」不吞错', async () => {
    const { host, app } = await setLeaderError('boom')
    expect(errorText(host)).toContain('操作失败：boom')
    app.unmount(); host.remove()
  })

  it('⑦未关联登录账号的成员：按钮 disabled 且带 title；已关联可点', async () => {
    const { host, app } = await mountView()
    const [linked, unlinked] = leaderButtons(host)
    expect(linked.disabled).toBe(false)
    expect(unlinked.disabled).toBe(true)
    expect(unlinked.getAttribute('title')).toBe('该成员未关联登录账号，无法成为负责人')
    app.unmount(); host.remove()
  })

  it('⑧既有锚点与文案逐字保留', () => {
    const s = viewSrc()
    for (const anchor of ['mt-member-maintenance', 'mt-write-confirm', 'mt-write-error', 'mt-write-notice', 'id="mt-add-person"', '加入团队', '设为负责人', '移出团队', '前往通讯录维护人员', '前往账号管理']) {
      expect(s, '缺少锚点：' + anchor).toContain(anchor)
    }
  })

  it('反证①：删掉 403 分类文案后，英文 forbidden 不再被翻译', () => {
    const HINT = '你当前不是团队负责人，无法转移负责人；只有本团队负责人可以操作。'
    const guard = (source: string) => evalLeaderError(source)(new Error('forbidden')) === HINT ? '' : '① 403 分类未生效'
    expect(guard(viewSrc())).toBe('')
    expect(guard(viewSrc().replace(HINT, ''))).toBe('① 403 分类未生效')
  })

  it('反证②：去掉 disabled 后，未关联成员仍可点', () => {
    const guard = (source: string) => source.includes(':disabled="writeBusy || !isLinked(row)"') ? '' : '② 未关联成员的「设为负责人」未禁用'
    expect(guard(viewSrc())).toBe('')
    expect(guard(viewSrc().replace(':disabled="writeBusy || !isLinked(row)"', ':disabled="writeBusy"'))).toBe('② 未关联成员的「设为负责人」未禁用')
  })

  it('反证③：删掉中文前提说明', () => {
    const guard = (source: string) => source.includes('设为负责人的前提是：该成员已关联登录账号，且你本人是本团队负责人或管理员。') ? '' : '③ 名册概览缺少负责人前提说明'
    expect(guard(viewSrc())).toBe('')
    expect(guard(viewSrc().replace('设为负责人的前提是：该成员已关联登录账号，且你本人是本团队负责人或管理员。', ''))).toBe('③ 名册概览缺少负责人前提说明')
  })
})
