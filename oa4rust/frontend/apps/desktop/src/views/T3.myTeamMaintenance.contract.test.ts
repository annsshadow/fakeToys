// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t3 我的团队维护入口契约：后端只有 GET /org/team/members，无任何团队写路由；
 * 前端必须给出可辨的维护入口并说明缺口，不得伪造写成功。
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
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ method: 'get', path, body: undefined })
      if (path === '/org/team/members') return Promise.resolve({ data: { data: H.members } })
      if (path === '/departments/tree') return Promise.resolve({ data: { data: H.depts } })
      return Promise.resolve({ data: [] })
    },
    post: (path: string, body?: unknown) => { H.calls.push({ method: 'post', path, body }); return Promise.resolve({ data: [] }) },
    put: (path: string, body?: unknown) => { H.calls.push({ method: 'put', path, body }); return Promise.resolve({ data: [] }) },
    delete: (path: string) => { H.calls.push({ method: 'delete', path, body: undefined }); return Promise.resolve({ data: [] }) },
  },
  ApiError: class ApiError extends Error { status: number; payload?: unknown; constructor(message: string, status = 0, payload?: unknown) { super(message); this.name = 'ApiError'; this.status = status; this.payload = payload } },
  extractErrorMessage: (response: unknown) => String((response as { message?: unknown } | null)?.message ?? ''),
  useSession: () => ({ state: { value: { user: null } } }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    Promise.resolve().then(async () => { try { data.value = await opts.queryFn() } catch (e) { error.value = e } finally { isLoading.value = false } })
    return { data, error, isLoading, refetch: () => {} }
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
async function settle(rounds = 100): Promise<void> { for (let i = 0; i < rounds; i++) { await Promise.resolve(); await nextTick() } }

beforeEach(() => {
  H.calls.length = 0
  H.members = [{ id: 'p-1', name: '张工', mobile: '13800000000', email: 'zhang@example.test', unitId: 'unit-7', leaderId: 'l-1', teamName: 't-1' }]
  H.depts = [{ id: 'unit-7', name: '研发部' }]
})

describe('t3 我的团队维护入口', () => {
  it('①维护入口可见且不直连 api 字面端点', () => {
    const s = viewSrc()
    expect(s).toContain('data-testid="mt-member-maintenance"')
    expect(s).toContain('to="/org/directory"')
    expect(s).not.toMatch(/api\.(get|post|put|delete)\(/)
  })

  it('②后端只有 GET /org/team/members，门面不提供团队写方法', async () => {
    const { orgPersonService } = await import('../../../../packages/apis/src/domainFacades')
    for (const key of ['createTeamMember', 'updateTeamMember', 'deleteTeamMember', 'addTeamMember', 'removeTeamMember']) expect(orgPersonService).not.toHaveProperty(key)
    H.calls.length = 0
    await orgPersonService.teamMembers()
    expect(H.calls).toEqual([{ method: 'get', path: '/org/team/members', body: undefined }])
  })

  it('③挂载只读：真调成员端点，零非 GET 调用，维护块渲染并说明缺口', async () => {
    const { host, app } = await mountView()
    expect(H.calls.some((c) => c.method === 'get' && c.path === '/org/team/members')).toBe(true)
    expect(H.calls.filter((c) => c.method !== 'get')).toEqual([])
    const block = host.querySelector('[data-testid="mt-member-maintenance"]')
    expect(block).not.toBeNull()
    expect(block?.textContent).toContain('GET /org/team/members')
    app.unmount(); host.remove()
  })
})
