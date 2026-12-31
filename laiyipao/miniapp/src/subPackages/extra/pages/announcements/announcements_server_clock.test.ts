// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * #555：公告时间筛选与本月统计必须按 estimateServerNowMs() 口径，
 * 不能随客户端本地时钟漂移。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { installUniMock } from '@/test/uni-mock'

const SERVER_NOW = Date.parse('2026-11-02T00:00:00Z')
vi.mock('@/api/client', () => ({ fetchAnnouncements: vi.fn() }))
vi.mock('@/store/game', () => ({
  useGameStore: () => ({ estimateServerNowMs: () => SERVER_NOW }),
}))

import * as api from '@/api/client'
import AnnouncementsPage from './announcements.vue'

const mockFetch = vi.mocked(api.fetchAnnouncements, true)

beforeEach(() => {
  installUniMock()
  vi.clearAllMocks()
  process.env.TZ = 'Asia/Shanghai'
})
afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

async function mountPage() {
  const wrapper = mount(AnnouncementsPage, {
    global: { plugins: [createPinia()], stubs: { EnvVersionTag: true } },
  })
  await flushPromises()
  await flushPromises()
  return wrapper
}

describe('#555 公告时间筛选与本月统计按服务端时钟', () => {
  it('本地时钟偏移一个多月时仍按服务端时间筛选 7/30 天并统计本月', async () => {
    // 只伪造 Date，不伪造定时器，确保 flushPromises 正常推进。
    vi.useFakeTimers({ toFake: ['Date'] })
    vi.setSystemTime(new Date('2026-12-15T12:00:00Z')) // 本地时钟快了 1 个多月
    mockFetch.mockResolvedValue({
      items: [
        { id: 1, title: '十一月公告', body: '新', published_at: '2026-11-01T01:00:00Z' }, // 服务端 1 天前，本地 11 月
        { id: 2, title: '七日内公告', body: '新', published_at: '2026-10-28T00:00:00Z' }, // 服务端 5 天前，本地 10 月
        { id: 3, title: '三十日内公告', body: '旧', published_at: '2026-10-10T00:00:00Z' }, // 服务端 23 天前
      ],
    } as any)
    const wrapper = await mountPage()
    // 服务端口径：近 7 日 2 条，本月（2026-11）1 条；本地口径两者都会是 0。
    expect(wrapper.text()).toContain('近 7 日新增 2 条')
    expect(wrapper.text()).toContain('本月更新 1 条')
    expect(wrapper.findAll('.ann-card')).toHaveLength(3)

    const chips = wrapper.findAll('.filter-chip')
    await chips.find((c) => c.text() === '近 30 天')!.trigger('click')
    await flushPromises()
    expect(wrapper.findAll('.ann-card')).toHaveLength(3)

    await chips.find((c) => c.text() === '近 7 天')!.trigger('click')
    await flushPromises()
    expect(wrapper.findAll('.ann-card')).toHaveLength(2)
    expect(wrapper.findAll('.ann-title').map((n) => n.text())).toEqual(['十一月公告', '七日内公告'])
    wrapper.unmount()
  })
})
