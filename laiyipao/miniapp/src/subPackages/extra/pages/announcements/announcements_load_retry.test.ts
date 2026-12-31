// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 公告列表加载失败必须可重试（t971）。
 *
 * 修前 announcements.vue 的失败块只有文案，没有重试入口，
 * 且 catch 不保留失败原因。这里断言「错误卡（role=alert）→ 点重试 →
 * 再请求一次 → 成功后渲染公告列表」。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'

import { installUniMock } from '@/test/uni-mock'

vi.mock('@/api/client', () => ({
  fetchAnnouncements: vi.fn(),
  // 公告页现使用 estimateServerNowMs，store 初始化需要该导出。
  onAuthFailure: vi.fn(() => () => {}),
}))

import * as api from '@/api/client'
import AnnouncementsPage from './announcements.vue'

const mockFetch = vi.mocked(api.fetchAnnouncements, true)

async function mountPage() {
  const wrapper = mount(AnnouncementsPage, {
    global: {
      plugins: [createPinia()],
      stubs: { EnvVersionTag: true },
    },
  })
  await flushPromises()
  await flushPromises()
  return wrapper
}

describe('公告列表加载失败可重试（t971）', () => {
  beforeEach(() => {
    installUniMock()
    vi.clearAllMocks()
  })

  afterEach(() => {
    vi.unstubAllGlobals()
    vi.clearAllMocks()
  })

  it('失败时显示错误卡与原因；点重试再请求一次，成功后渲染公告', async () => {
    mockFetch
      .mockRejectedValueOnce(new Error('服务不可用'))
      .mockResolvedValueOnce({
        items: [
          { id: 1, title: '维护公告', body: '内容', published_at: '2026-12-21T00:00:00Z' },
        ],
      })

    const wrapper = await mountPage()

    const card = wrapper.find('.load-error-card')
    expect(card.exists()).toBe(true)
    expect(card.attributes('role')).toBe('alert')
    expect(card.text()).toContain('公告加载失败')
    expect(card.text()).toContain('服务不可用')

    await card.find('.load-error-retry').trigger('click')
    await flushPromises()
    await flushPromises()

    expect(mockFetch).toHaveBeenCalledTimes(2)
    expect(wrapper.find('.load-error-card').exists()).toBe(false)
    expect(wrapper.find('.ann-title').text()).toBe('维护公告')
  })
})
