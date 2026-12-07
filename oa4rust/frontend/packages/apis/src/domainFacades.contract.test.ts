// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * R2 F2 回归契约：五领域门面数据绑定。
 * 目标 IA 路由不能是 redirect 空壳——高频领域页数据必须经领域门面取数；
 * 门面以 Object.assign 追加 apis 新键，既有平铺导出/R313/R315 锚点零改动。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const calls: Array<{ verb: string; path: string }> = []

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => { calls.push({ verb: 'get', path }); return Promise.resolve({ data: {} }) },
    post: (path: string, _b?: unknown) => { calls.push({ verb: 'post', path }); return Promise.resolve({ data: {} }) },
    put: (path: string, _b?: unknown) => { calls.push({ verb: 'put', path }); return Promise.resolve({ data: {} }) },
    delete: (path: string) => { calls.push({ verb: 'delete', path }); return Promise.resolve({ data: {} }) },
    upload: (path: string) => { calls.push({ verb: 'post', path }); return Promise.resolve({ data: {} }) },
  },
  useSession: () => ({ state: { user: null } }),
}))

beforeEach(() => { calls.length = 0 })

const SURFACE = '/api/processplatform/assemble/surface'

describe('R2 领域门面 Object.assign 追加契约', () => {
  it('门面以 Object.assign 追加 apis 新键，既有键恒等不变', async () => {
    const facades = await import('./domainFacades.ts')
    const mod = await import('./index.ts')
    const apis = (mod as any).apis
    expect((apis as any).workbench).toBe(facades.workbenchService)
    expect((apis as any).approval).toBe(facades.approvalTaskService)
    expect((apis as any).process).toBe((mod as any).processApi)
    expect((apis as any).auth).toBe((mod as any).authApi)
    expect((apis as any).message).toBe((mod as any).messageApi)
  })
})

describe('R2 工作台/审批门面端点契约', () => {
  it('workbenchService 命中既有真实端点且保持动词', async () => {
    const { workbenchService: w } = await import('./domainFacades.ts')
    await w.countStarted()
    await w.countCompleted()
    await w.unreadCount()
    await w.listMyTodos(1, 20)
    await w.listRecentMessages()
    expect(calls).toEqual([
      { verb: 'get', path: `${SURFACE}/work/count/currentperson` },
      { verb: 'get', path: `${SURFACE}/work/count/completedperson` },
      { verb: 'get', path: '/api/message/unread/count/im' },
      { verb: 'get', path: `${SURFACE}/task/list/my/paging/1/size/20` },
      { verb: 'get', path: '/api/message/assemble/communicate/instant/list/currentperson/count/20/desc' },
    ])
  })

  it('approvalTaskService 主列表三态命中真实端点且保持 GET/GET/POST 形状', async () => {
    const { approvalTaskService: a } = await import('./domainFacades.ts')
    await a.listTodo()
    await a.listDone()
    await a.listStarted()
    expect(calls).toEqual([
      { verb: 'get', path: `${SURFACE}/task/list/my/paging/1/size/20` },
      { verb: 'get', path: `${SURFACE}/taskcompleted/list/my/paging/0/size/20` },
      { verb: 'post', path: `${SURFACE}/work/list/my/paging/1/size/20` },
    ])
  })
})

describe('R2 高频领域页视图改调门面', () => {
  const dash = readFileSync(resolve(import.meta.dirname, '../../../apps/desktop/src/views/Dashboard.vue'), 'utf8')
  const proc = readFileSync(resolve(import.meta.dirname, '../../../apps/desktop/src/views/ProcessWork.vue'), 'utf8')

  it('Dashboard 统计与待办走 workbenchService，不再直连字面端点', () => {
    expect(dash).toContain('domainFacades')
    expect(dash).toContain('workbenchService')
    expect(dash).not.toContain(`api.get('/api/message/unread/count/im')`)
    expect(dash).not.toContain(`api.get('/api/processplatform/assemble/surface/work/count/currentperson')`)
    expect(dash).not.toContain(`api.get('/api/processplatform/assemble/surface/task/list/my/paging/1/size/20')`)
  })

  it('ProcessWork 主列表走 approvalTaskService，不再直连字面端点', () => {
    expect(proc).toContain('domainFacades')
    expect(proc).toContain('approvalTaskService')
    expect(proc).not.toContain(`await api.post('/api/processplatform/assemble/surface/work/list/my/paging/1/size/20')`)
    expect(proc).not.toContain(`await api.get('/api/processplatform/assemble/surface/taskcompleted/list/my/paging/0/size/20')`)
    expect(proc).not.toContain(`await api.get('/api/processplatform/assemble/surface/task/list/my/paging/1/size/20')`)
  })
})
