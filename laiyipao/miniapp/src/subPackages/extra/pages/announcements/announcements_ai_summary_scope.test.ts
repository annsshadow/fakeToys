// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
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
  const pinia = createPinia()
  const wrapper = mount(AnnouncementsPage, {
    global: {
      plugins: [pinia],
      stubs: { EnvVersionTag: true },
    },
  })
  await flushPromises()
  await flushPromises()
  return wrapper
}

const items = [
  { id: 1, title: '十二月最新公告', body: '版本 v9', published_at: '2026-12-23T10:00:00Z' },
  { id: 2, title: '十二月三日公告', body: '近七日内', published_at: '2026-12-20T10:00:00Z' },
  { id: 3, title: '十二月五日公告', body: '超过七日', published_at: '2026-12-05T10:00:00Z' },
  { id: 4, title: '十一月老公告', body: '旧版本 v8', published_at: '2026-11-10T10:00:00Z' },
]

describe('t490：AI 公告摘要口径不受筛选/搜索影响', () => {
  const savedTZ = process.env.TZ

  beforeEach(() => {
    process.env.TZ = 'Asia/Shanghai'
    // 固定日历，避免近 7 天与「本月」边界随运行日期漂移。
    vi.useFakeTimers()
    vi.setSystemTime(new Date('2026-12-23T12:00:00Z'))
    installUniMock()
    vi.clearAllMocks()
    mockFetch.mockResolvedValue({ items })
  })

  afterEach(() => {
    vi.useRealTimers()
    if (savedTZ === undefined) delete process.env.TZ
    else process.env.TZ = savedTZ
    vi.unstubAllGlobals()
    vi.clearAllMocks()
  })

  it('点「近 7 天」筛选后，本月更新数与最新标题仍按全部公告口径一致', async () => {
    const wrapper = await mountPage()
    expect(wrapper.find('.r3-ai-conclusion').text()).toBe('本月更新 3 条，最新：十二月最新公告')

    const chip = wrapper.findAll('.filter-chip').find((c) => c.text() === '近 7 天')!
    await chip.trigger('click')

    expect(wrapper.findAll('.ann-card')).toHaveLength(2)
    expect(wrapper.find('.r3-ai-conclusion').text()).toBe('本月更新 3 条，最新：十二月最新公告')
    expect(wrapper.find('.r3-ai-basis').text()).toContain('公告列表 · 近 30 天')
  })

  it('搜索仅命中旧月份或零命中时，不出现「本月更新 0/1 条，最新：十二月最新公告」自相矛盾', async () => {
    const wrapper = await mountPage()
    const search = wrapper.find('.search-inp')

    await search.setValue('十一月老公告')
    expect(wrapper.find('.r3-ai-conclusion').text()).toBe('本月更新 3 条，最新：十二月最新公告')

    await search.setValue('不存在的关键词')
    expect(wrapper.find('.search-empty-text').exists()).toBe(true)
    expect(wrapper.find('.r3-ai-conclusion').text()).toBe('本月更新 3 条，最新：十二月最新公告')
  })
})
