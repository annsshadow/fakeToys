// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * R2 F2 回归契约：五领域门面数据绑定。
 * 目标 IA 路由不能是 redirect 空壳——高频领域页数据必须经领域门面取数；
 * 门面以 Object.assign 追加 apis 新键，既有平铺导出/R313/R315 锚点零改动。
 */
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
  useSession: () => ({ state: { value: { user: { unique: 'current-user' } } } }),
}))

beforeEach(() => { calls.length = 0 })

const SURFACE = '/processplatform/assemble/surface'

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
    await w.listMyTodos(1, 20)
    await w.listRecentMessages()
    expect(calls).toEqual([
      { verb: 'get', path: `${SURFACE}/work/count/currentperson` },
      // 未读数按当前登录人归属统计，不再硬编码消费组 im。
      { verb: 'get', path: `${SURFACE}/task/list/my/paging/1/size/20` },
      { verb: 'get', path: '/message/assemble/communicate/message/inbox/paging/1/size/20' },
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

// t1017：原「高频领域页视图改调门面」的源码文本断言（readFileSync + toContain/not.toMatch）
// 已迁到真挂载行为断言：apps/desktop/src/views/domainFacadesWiring.behavior.test.ts。
// 跨包真挂载需要 desktop 的整套 heavy mock，放在本包会重复造轮子；本文件只保留调用级契约。

