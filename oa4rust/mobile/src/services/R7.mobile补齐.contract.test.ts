// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * R7 移动端补齐契约：打卡 %20 字面、无验证码登录不破坏、回收站恢复端点、
 * contentCenter 审核三端点、团队/审核页登记与入口、触控目标。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { afterEach, describe, expect, it, vi } from 'vitest'
import * as services from './index'

const src = resolve(import.meta.dirname, '..')
const read = (rel: string): string => readFileSync(resolve(src, rel), 'utf8')

type Captured = { method: string; url: string; data?: unknown }
function capture(): Captured[] {
  const calls: Captured[] = []
  vi.stubGlobal('uni', {
    request: (opts: { method: string; url: string; data?: unknown; success: (r: unknown) => void }) => {
      calls.push({ method: opts.method, url: opts.url, data: opts.data })
      opts.success({ statusCode: 200, data: { success: true, data: [] } })
    },
    uploadFile: (opts: { success?: (r: unknown) => void }) => {
      calls.push({ method: 'UPLOAD', url: '', data: undefined })
      opts.success?.({ statusCode: 200, data: JSON.stringify({ success: true, data: null }) })
    },
    showModal: () => {},
    showToast: () => {},
  })
  return calls
}

describe('R7 移动端补齐契约', () => {
  afterEach(() => { vi.unstubAllGlobals(); vi.restoreAllMocks() })

  it('外勤打卡 URL 使用 %20 编码字面且无裸空格', () => {
    const calls = capture()
    void services.attendanceApi.checkFromOut('checkIn')
    expect(calls[0]?.url).toBe('/api/attendance/assemble/control/v2/mobile/check/%20from/out')
    expect(calls[0]?.url).not.toContain(' from/out')
  })

  it('登录页保留无验证码主链路且验证码为选填增强', () => {
    const login = read('pages/login/login.vue')
    expect(login).toContain('await session.login(credential.value, password.value)')
    expect(login).toContain('captchaOpen.value')
    expect(login).toContain("await session.login(credential.value, password.value, captchaId.value, captchaAnswer.value)")
    expect(login).toContain('aria-label="验证码答案"')
  })

  it('回收站恢复端点为 POST /api/recycle/resume/{id}', async () => {
    const calls = capture()
    await services.recycleApi.resume('r-1')
    expect(calls[0]).toMatchObject({ method: 'POST', url: '/api/recycle/resume/r-1' })
    const recycle = read('pages/recycle/recycle.vue')
    expect(recycle).toContain('await recycleApi.resume(id)')
    expect(recycle).toContain('恢复')
    expect(recycle).toContain('彻底删除')
  })

  it('contentCenter 三端点与桌面审核同口径且已注册 apis', async () => {
    const calls = capture()
    await services.contentCenter.listForReview()
    expect(calls[0]).toMatchObject({ method: 'POST', url: '/api/document/filter/list/1/size/50/manager' })
    await services.contentCenter.approve('d-1')
    expect(calls[1]).toMatchObject({ method: 'PUT', url: '/api/document/publish/d-1' })
    await services.contentCenter.reject('d-1')
    expect(calls[2]).toMatchObject({ method: 'PUT', url: '/api/document/publish/d-1/cancel' })
    expect(services.apis.contentCenter).toBe(services.contentCenter)
  })

  it('团队页与内容审核页已注册且可从我的页到达', () => {
    const pages = read('pages.json')
    expect(pages).toContain('pages/team/team')
    expect(pages).toContain('pages/review/review')
    const mine = read('pages/mine/mine.vue')
    expect(mine).toContain("'/pages/team/team'")
    expect(mine).toContain("'/pages/review/review'")
    expect(read('pages/team/team.vue')).toContain('personByUnitDirect')
    expect(read('pages/review/review.vue')).toContain('rejectReason.value.trim()')
  })

  it('论坛发帖触控目标至少 44px', () => {
    const bbs = read('pages/bbs/bbs.vue')
    const block = bbs.slice(bbs.indexOf('.new-btn {'), bbs.indexOf('.new-btn {') + 300)
    expect(block).toContain('min-height: 44px')
    expect(block).toContain('min-width: 44px')
  })
})
