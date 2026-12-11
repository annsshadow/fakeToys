// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * F-P2-1 回归：催办目标解析改用按 work 精确的 GET /processing/get/{id}。
 * 后端 tasks 映射不含 work 字段（端点已按路径 workId 精确查询），
 * 前端不得再按 row.work 过滤；active/processing 优先排序保持。
 * mock 必须忠实后端真实字段，否则为假绿。
 */
import { describe, expect, it, vi } from "vitest"

const S = vi.hoisted(() => ({
  getCalls: [] as string[],
  tasks: [] as Record<string, unknown>[],
}))

vi.mock('@oa4rust/sdk', () => ({
  ApiError: class ApiError extends Error {},
  extractErrorMessage: (r: { message?: string }) => r?.message ?? "",
  useSession: () => undefined,
  api: {
    get: (path: string) => {
      S.getCalls.push(path)
      return Promise.resolve({ type: 'success', data: { tasks: S.tasks }, message: '' })
    },
    post: () => Promise.resolve({ type: 'success', data: {}, message: '' }),
    put: () => Promise.resolve({ type: 'success', data: {}, message: '' }),
    delete: () => Promise.resolve({ type: 'success', data: {}, message: '' }),
  },
}))

describe('F-P2-1 listTaskByWork 按 work 精确端点命中（不受全局列表截断）', () => {
  it('get/{work} 只返回目标 work 的任务（无 work 字段）：按 active 优先且不误过滤', async () => {
    // 后端 get_process 的 tasks 映射字段：id/title/activity/activityToken/person/startTime/endTime/taskStatus，无 work。
    // 端点按路径 workId 精确查询，返回即目标 work 的任务，前端不得再按 row.work 过滤（曾致全空、催办失效）。
    // 背景：旧实现取全局 task/list（LIMIT 200），250 条时目标 work 在末端被截断；新端点无此问题。
    S.tasks = [
      { id: 'late-done', taskStatus: 'completed', start_time: '2026-12-31 09:00:00' },
      { id: 'early-active', taskStatus: 'active', start_time: '2026-01-01 09:00:00' },
    ]
    S.getCalls.length = 0
    const { approvalTaskService: a } = await import('./domainFacades.ts')
    const picked = await a.listTaskByWork('target-work')
    expect(S.getCalls[0]).toBe('/processplatform/service/processing/get/target-work')
    expect(picked.length, '无 work 字段的任务不得被误过滤掉').toBe(2)
    expect((picked[0] as { id: string }).id, 'active/processing 节点必须优先').toBe('early-active')
  })
})
