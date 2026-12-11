// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 内容审核退回意见契约：意见非空时走 /cancel/review（后端先写审计再撤回），
 * 为空时保持与桌面端一致的 /cancel；审核页动作错误不得覆盖列表错误态。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { afterEach, describe, expect, it, vi } from 'vitest'
import * as services from './index'

type Captured = { method: string; url: string; data?: unknown }

function capture(): Captured[] {
  const calls: Captured[] = []
  vi.stubGlobal('uni', {
    request: (opts: { method: string; url: string; data?: unknown; success: (r: unknown) => void }) => {
      calls.push({ method: opts.method, url: opts.url, data: opts.data })
      opts.success({ statusCode: 200, data: { success: true, data: [] } })
    },
    showToast: () => {},
  })
  return calls
}

describe('contentCenter 退回意见', () => {
  afterEach(() => {
    vi.unstubAllGlobals()
    vi.restoreAllMocks()
  })

  it('无意见保持 /cancel；有意见（去空白）走 /cancel/review 并提交 opinion', async () => {
    const calls = capture()
    await services.contentCenter.reject('d-1')
    await services.contentCenter.reject('d-1', ' 格式不合规 ')
    expect(calls[0]).toMatchObject({ method: 'PUT', url: '/document/publish/d-1/cancel' })
    expect(calls[1]).toMatchObject({
      method: 'PUT',
      url: '/document/publish/d-1/cancel/review',
      data: { opinion: '格式不合规' },
    })
  })

  it('审核页真正提交必填意见，动作错误与列表加载错误分开', () => {
    const page = readFileSync(resolve(import.meta.dirname, '../pages/review/review.vue'), 'utf8')
    expect(page).toContain('const actionError = ref(')
    expect(page).toContain('await contentCenter.reject(id, reason)')
    expect(page).toContain('v-if="actionError"')
    const rejectStart = page.indexOf('async function reject(')
    const rejectBody = page.slice(rejectStart, page.indexOf('</script>', rejectStart))
    expect(rejectBody).toContain("actionError.value = '退回意见必填'")
    expect(rejectBody).toContain("actionError.value = e instanceof Error ? e.message : '退回失败'")
  })
})
