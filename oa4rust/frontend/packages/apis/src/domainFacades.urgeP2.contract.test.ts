// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * F-P2-1 回归：催办目标解析改用按 work 精确的 GET /processing/get/{id}，
 * 即使误拿到全局 250 条 task（目标 work 在末端），仍精确命中并按 active/processing 优先。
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

describe('F-P2-1 listTaskByWork 精确 work 命中不受全局列表截断', () => {
  it('全局 250 条里目标 work 在末端：仍精确命中并优先 active 节点', async () => {
    const global: Record<string, unknown>[] = Array.from({ length: 250 }, (_, i) => ({
      id: `g-${i}`,
      work: `other-${i}`,
      taskStatus: 'completed',
      start_time: `2026-12-${String((i % 28) + 1).padStart(2, "0")} 09:00:00`,
    }))
    global.push({ id: 'early-active', work: 'target-work', taskStatus: 'active', start_time: '2026-01-01 09:00:00' })
    global.push({ id: 'late-done', work: 'target-work', taskStatus: 'completed', start_time: '2026-12-31 09:00:00' })
    S.tasks = global
    S.getCalls.length = 0
    const { approvalTaskService: a } = await import('./domainFacades.ts')
    const picked = await a.listTaskByWork('target-work')
    expect(S.getCalls[0]).toBe('/processplatform/service/processing/get/target-work')
    expect(picked.length).toBe(2)
    expect((picked[0] as { id: string }).id).toBe('early-active')
  })
})
