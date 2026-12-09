// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t2 我的团队维护契约：读走 GET /org/team/members（ActionResult 信封，成员在 data.members），
 * 写走 POST/DELETE /org/team/members、PUT /org/team/leader；
 * 写操作必须二次确认、失败展示后端真实原因、成功后按服务器权威态刷新。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createApp, h, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string; body: unknown }>,
  members: [] as Record<string, unknown>[],
  depts: [] as Record<string, unknown>[],
  writeError: '',
}))

const okEnvelope = (data: unknown) => ({ type: 'success', data })
const errEnvelope = (message: string) => ({ type: 'error', message })

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ method: 'get', path, body: undefined })
      if (path === '/org/team/members') return Promise.resolve(okEnvelope({ members: H.members, attendanceExceptions: [] }))
      if (path === '/departments/tree') return Promise.resolve(okEnvelope(H.depts))
      return Promise.resolve(okEnvelope([]))
    },
    post: (path: string, body?: unknown) => {
      H.calls.push({ method: 'post', path, body })
      return Promise.resolve(H.writeError ? errEnvelope(H.writeError) : okEnvelope({ leaderId: 'l-1', added: 1, skipped: 0 }))
    },
    put: (path: string, body?: unknown) => {
      H.calls.push({ method: 'put', path, body })
      return Promise.resolve(H.writeError ? errEnvelope(H.writeError) : okEnvelope({ previousLeaderId: 'l-1', leaderId: 'p-1', moved: 1 }))
    },
    delete: (path: string, options?: { body?: unknown }) => {
      H.calls.push({ method: 'delete', path, body: options?.body })
      return Promise.resolve(H.writeError ? errEnvelope(H.writeError) : okEnvelope({ leaderId: 'l-1', removed: 1 }))
    },
  },
  ApiError: class ApiError extends Error {
    status: number
    payload?: unknown
    constructor(message: string, status = 0, payload?: unknown) { super(message); this.name = 'ApiError'; this.status = status; this.payload = payload }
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

const VIEW = resolve(import.meta.dirname, './MyTeamView.vue')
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
async function typeInto(host: HTMLElement, selector: string, value: string): Promise<void> {
  const input = host.querySelector(selector) as HTMLInputElement
  input.value = value
  input.dispatchEvent(new Event('input'))
  await settle()
}
const teamGets = () => H.calls.filter((c) => c.method === 'get' && c.path === '/org/team/members').length
const writes = () => H.calls.filter((c) => c.method !== 'get')

beforeEach(() => {
  H.calls.length = 0
  H.writeError = ''
  H.members = [{ id: 'p-1', name: '张工', mobile: '13800000000', email: 'zhang@example.test', unitId: 'unit-7', leaderId: 'l-1', teamName: 't-1' }]
  H.depts = [{ id: 'unit-7', name: '研发部' }]
})

describe('t2 我的团队维护', () => {
  it('①维护入口可见且视图不直连 api 字面端点', () => {
    const s = viewSrc()
    expect(s).toContain('data-testid="mt-member-maintenance"')
    expect(s).toContain('to="/org/directory"')
    expect(s).not.toMatch(/api\.(get|post|put|delete)\(/)
  })

  it('②门面：成员读取仍只 GET，写方法接入已注册路由', async () => {
    const { orgPersonService } = await import('../../../../packages/apis/src/domainFacades')
    expect(typeof orgPersonService.addTeamMembers).toBe('function')
    expect(typeof orgPersonService.removeTeamMembers).toBe('function')
    expect(typeof orgPersonService.setTeamLeader).toBe('function')
    H.calls.length = 0
    await orgPersonService.teamMembers()
    expect(H.calls).toEqual([{ method: 'get', path: '/org/team/members', body: undefined }])
  })

  it('③挂载读取真实信封（data.members）并渲染成员；无写操作时零非 GET 调用', async () => {
    const { host, app } = await mountView()
    expect(H.calls.some((c) => c.method === 'get' && c.path === '/org/team/members')).toBe(true)
    expect(writes()).toEqual([])
    expect(host.textContent).toContain('张工')
    expect(host.textContent).toContain('研发部')
    const block = host.querySelector('[data-testid="mt-member-maintenance"]')
    expect(block).not.toBeNull()
    expect(block?.textContent).toContain('/org/team/members')
    expect(block?.textContent).toContain('/org/team/leader')
    app.unmount(); host.remove()
  })

  it('④加入成员：确认前不发请求；确认后 POST 真调后端并按权威态刷新', async () => {
    const { host, app } = await mountView()
    await typeInto(host, '#mt-add-person', 'p-9')
    byText(host, 'button', '加入团队').click()
    await settle()
    expect(writes()).toEqual([])
    expect(host.querySelector('[data-testid="mt-write-confirm"]')).not.toBeNull()
    const getsBefore = teamGets()
    byText(host.querySelector('[data-testid="mt-write-confirm"]') as HTMLElement, 'button', '确认').click()
    await settle()
    expect(writes()).toEqual([{ method: 'post', path: '/org/team/members', body: { personList: ['p-9'] } }])
    expect(teamGets()).toBeGreaterThan(getsBefore)
    expect(host.querySelector('[data-testid="mt-write-notice"]')?.textContent).toContain('已加入 1 人')
    app.unmount(); host.remove()
  })

  it('⑤移出成员：确认后 DELETE 带 JSON body', async () => {
    const { host, app } = await mountView()
    byText(host, 'button', '移出团队').click()
    await settle()
    expect(writes()).toEqual([])
    byText(host.querySelector('[data-testid="mt-write-confirm"]') as HTMLElement, 'button', '确认').click()
    await settle()
    expect(writes()).toEqual([{ method: 'delete', path: '/org/team/members', body: { personList: ['p-1'] } }])
    app.unmount(); host.remove()
  })

  it('⑥设负责人：确认后 PUT /org/team/leader', async () => {
    const { host, app } = await mountView()
    byText(host, 'button', '设为负责人').click()
    await settle()
    expect(writes()).toEqual([])
    byText(host.querySelector('[data-testid="mt-write-confirm"]') as HTMLElement, 'button', '确认').click()
    await settle()
    expect(writes()).toEqual([{ method: 'put', path: '/org/team/leader', body: { newLeaderId: 'p-1' } }])
    app.unmount(); host.remove()
  })

  it('⑦后端错误：展示真实 message，不伪造成功', async () => {
    H.writeError = '非管理员只能维护自己的团队'
    const { host, app } = await mountView()
    byText(host, 'button', '移出团队').click()
    await settle()
    byText(host.querySelector('[data-testid="mt-write-confirm"]') as HTMLElement, 'button', '确认').click()
    await settle()
    expect(host.querySelector('[data-testid="mt-write-error"]')?.textContent).toContain('非管理员只能维护自己的团队')
    expect(host.querySelector('[data-testid="mt-write-notice"]')).toBeNull()
    app.unmount(); host.remove()
  })

  it('⑧取消确认：不发任何写请求', async () => {
    const { host, app } = await mountView()
    byText(host, 'button', '移出团队').click()
    await settle()
    byText(host.querySelector('[data-testid="mt-write-confirm"]') as HTMLElement, 'button', '取消').click()
    await settle()
    expect(writes()).toEqual([])
    expect(host.querySelector('[data-testid="mt-write-confirm"]')).toBeNull()
    app.unmount(); host.remove()
  })
})
