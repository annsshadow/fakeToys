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

describe('R2 高频领域页视图改调门面', () => {
  const today = readFileSync(resolve(import.meta.dirname, '../../../apps/desktop/src/views/WorkbenchToday.vue'), 'utf8')
  const started = readFileSync(resolve(import.meta.dirname, '../../../apps/desktop/src/views/StartedWorkView.vue'), 'utf8')

  // 视图接线断言：跨包真挂载需 heavy mock，且门面端点/动词已由 it2/it3 调用级覆盖；
  // 保留源码断言，但把「不得直连字面端点」的精确字符串改为容忍空白/引号的正则（note 171 收口）。
  it('WorkbenchToday 统计与待办走 workbenchService，不再直连字面端点', () => {
    expect(today).toContain('domainFacades')
    expect(today).toContain('workbenchService')
    expect(today, '视图不得直连任何固定消费组未读端点').not.toMatch(/api\.get\(['\`]\/message\/unread\/count\//)
    expect(today).not.toMatch(/api\s*\.\s*get\s*\(\s*['"`]\/processplatform\/assemble\/surface\/work\/count\/currentperson/)
    expect(today).not.toMatch(/api\s*\.\s*get\s*\(\s*['"`]\/processplatform\/assemble\/surface\/task\/list\/my\/paging\/1\/size\/20/)
  })

  it('StartedWorkView 主列表走 approvalTaskService，不再直连字面端点', () => {
    expect(started).toContain('domainFacades')
    expect(started).toContain('approvalTaskService')
    expect(started).not.toMatch(/await\s+api\s*\.\s*post\s*\(\s*['"`]\/processplatform\/assemble\/surface\/work\/list\/my\/paging\/1\/size\/20/)
    expect(started).not.toMatch(/await\s+api\s*\.\s*get\s*\(\s*['"`]\/processplatform\/assemble\/surface\/taskcompleted\/list\/my\/paging\/0\/size\/20/)
    expect(started).not.toMatch(/await\s+api\s*\.\s*get\s*\(\s*['"`]\/processplatform\/assemble\/surface\/task\/list\/my\/paging\/1\/size\/20/)
  })
})
