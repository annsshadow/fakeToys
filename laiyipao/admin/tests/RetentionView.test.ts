// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * RetentionView.vue 测试。
 *
 * 钉住四件事：默认 14 天窗口的请求参数、表格列、未就绪文案（不是 0）、空态与错误态。
 */
import { flushPromises, mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const fetchRetention = vi.hoisted(() => vi.fn())
const messageError = vi.hoisted(() => vi.fn())

vi.mock('@/api', () => ({ fetchRetention }))
vi.mock('element-plus', async (importOriginal) => {
  const mod = await importOriginal<typeof import('element-plus')>()
  return { ...mod, ElMessage: { error: messageError, success: vi.fn() } }
})

import RetentionView from '@/views/RetentionView.vue'

function cohort(overrides: Record<string, unknown> = {}) {
  return {
    firstDay: '2026-12-10',
    users: 8,
    d1: 3,
    d7: 2,
    d1Ready: true,
    d7Ready: true,
    ...overrides,
  }
}

async function mountView() {
  const w = mount(RetentionView, { global: { plugins: [ElementPlus] } })
  await flushPromises()
  return w
}

describe('RetentionView', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    // 北京 2026-12-18 12:00（UTC 04:00）：业务日必须是 12-18。
    vi.setSystemTime(new Date('2026-12-18T04:00:00Z'))
    fetchRetention.mockReset()
    messageError.mockReset()
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  it('默认请求最近 14 个业务日', async () => {
    fetchRetention.mockResolvedValue([])
    await mountView()
    expect(fetchRetention).toHaveBeenCalledTimes(1)
    expect(fetchRetention).toHaveBeenCalledWith({ from: '2026-12-05', to: '2026-12-18' })
  })

  it('渲染首访日/用户数/D1/D7，未就绪显示「未就绪」而不是 0', async () => {
    fetchRetention.mockResolvedValue([
      cohort({ firstDay: '2026-12-10', users: 8, d1: 3, d7: 2 }),
      cohort({ firstDay: '2026-12-17', users: 5, d1: 0, d7: 0, d1Ready: false, d7Ready: false }),
    ])
    const w = await mountView()
    expect(w.text()).toContain('2026-12-10')
    expect(w.text()).toContain('2026-12-17')
    // 只有未就绪那行的 D1/D7 两格带 not-ready，且文案是「未就绪」。
    const notReady = w.findAll('.not-ready')
    expect(notReady).toHaveLength(2)
    for (const cell of notReady) expect(cell.text()).toBe('未就绪')
  })

  it('已就绪的 0 必须显示 0（不能和未就绪混为一谈）', async () => {
    fetchRetention.mockResolvedValue([cohort({ firstDay: '2026-12-11', d1: 0, d7: 0 })])
    const w = await mountView()
    expect(w.findAll('.not-ready')).toHaveLength(0)
    expect(w.text()).toContain('0')
  })

  it('空数据给出可读空态', async () => {
    fetchRetention.mockResolvedValue([])
    const w = await mountView()
    expect(w.text()).toContain('没有留存数据')
    expect(w.text()).toContain('该时间窗内没有任何埋点事件')
  })

  it('加载失败显示错误条并弹提示，旧数据可重试', async () => {
    fetchRetention.mockRejectedValueOnce(new Error('boom')).mockResolvedValueOnce([cohort()])
    const w = await mountView()
    expect(w.text()).toContain('留存数据加载失败：boom')
    expect(messageError).toHaveBeenCalled()
    // 错误条上的「重试」会重新拉取，成功后错误消失、表格有数据。
    const retry = w.findAll('button').find((b) => b.text().includes('重试'))
    expect(retry).toBeTruthy()
    await retry!.trigger('click')
    await flushPromises()
    expect(fetchRetention).toHaveBeenCalledTimes(2)
    expect(w.text()).not.toContain('留存数据加载失败')
    expect(w.text()).toContain('2026-12-10')
  })
})
