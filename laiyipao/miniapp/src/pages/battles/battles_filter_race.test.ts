// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * #576/#577/#578：战报筛选与分页竞态。
 * - #576 单一结果筛选下隐藏连续胜负指标与诊断中的连续表述；
 * - #577 切筛选立即失效旧游标，禁止首屏在途/失败时按旧游标翻页；
 * - #578 过期翻页请求失败不得给新筛选挂上重试提示。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Battles from './battles.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../test/uni-mock'
import { mountPage } from '../../test/page'

vi.mock('@/api/client', () => ({
  guestLogin: vi.fn(),
  fetchConfigIfVersion: vi.fn(),
  fetchWallet: vi.fn(),
  fetchMe: vi.fn(),
  fetchLoadout: vi.fn(),
  saveLoadout: vi.fn(),
  setTokenInternal: vi.fn(),
  hasUsableToken: vi.fn(() => false),
  onAuthFailure: vi.fn(() => () => {}),
  loadProfile: vi.fn(() => null),
  saveProfile: vi.fn(),
  login: vi.fn(),
  saveLastUsername: vi.fn(),
  myBattleHistory: vi.fn(),
  myBattleDetail: vi.fn(),
  fetchBattleEfficiency: vi.fn(),
}))

const mockApi = vi.mocked(api, true)

function item(id: number, result: 'win' | 'lose') {
  return {
    id, result, stars: result === 'win' ? 3 : 0, level_id: 4, score: result === 'win' ? 1200 : 100,
    kills: result === 'win' ? 20 : 3, leaked: result === 'win' ? 0 : 12,
    created_at: '2026-11-17T10:00:00Z',
  } as any
}
function deferred<T>() {
  let resolve!: (v: T) => void
  let reject!: (e: unknown) => void
  const promise = new Promise<T>((res, rej) => { resolve = res; reject = rej })
  return { promise, resolve, reject }
}
async function mountBattles() {
  const mounted = mountPage(Battles)
  await flushPromises()
  await flushPromises()
  return mounted
}
function chip(wrapper: ReturnType<typeof mountPage>['wrapper'], label: string) {
  const c = wrapper.findAll('.filter-chip').find((n) => n.text() === label)
  expect(c, '找不到筛选 ' + label).toBeTruthy()
  return c!
}

beforeEach(() => {
  installUniMock()
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  } as any)
  mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: {} as any, serverTimeMs: 0 })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [] } as any)
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} } as any)
  mockApi.myBattleDetail.mockResolvedValue({} as any)
  mockApi.fetchBattleEfficiency.mockResolvedValue(undefined as any)
})
afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('#576 筛选不破坏连续胜负口径', () => {
  it('31负/30胜/29负/28胜：全部显示真实连败1、最长连胜1；切胜利后隐藏连续指标与诊断连胜表述', async () => {
    const all = [item(31, 'lose'), item(30, 'win'), item(29, 'lose'), item(28, 'win')]
    mockApi.myBattleHistory.mockImplementation(async (_limit?: number, _offset?: number, result?: string) => ({
      items: result === 'win' ? [item(30, 'win'), item(28, 'win')]
        : result === 'lose' ? [item(31, 'lose'), item(29, 'lose')] : all,
      next_cursor: 0,
    } as any))
    const { wrapper } = await mountBattles()
    expect(wrapper.find('.streak-note').text()).toContain('当前连败 1 场 · 最长连胜 1')
    expect(wrapper.find('.r3-ai-basis').text()).toContain('当前连败 1 场')

    await chip(wrapper, '胜利').trigger('click')
    await flushPromises()
    expect(wrapper.find('.streak-note').exists()).toBe(false)
    expect(wrapper.find('.r3-ai-basis').text()).not.toContain('连胜')
    expect(wrapper.find('.r3-ai-basis').text()).not.toContain('连败')

    await chip(wrapper, '失败').trigger('click')
    await flushPromises()
    expect(wrapper.find('.streak-note').exists()).toBe(false)
    expect(wrapper.find('.r3-ai-basis').text()).not.toContain('连胜')

    await chip(wrapper, '全部').trigger('click')
    await flushPromises()
    expect(wrapper.find('.streak-note').text()).toContain('当前连败 1 场 · 最长连胜 1')
    wrapper.unmount()
  })
})

describe('#577 切筛选后旧游标立即失效', () => {
  it('新首屏延迟期间无加载更多入口且不发带旧游标的请求；恢复后只含新筛选记录', async () => {
    const allItems = Array.from({ length: 20 }, (_, i) => item(100 - i, i % 2 === 0 ? 'win' : 'lose'))
    const winD = deferred<{ items: any[]; next_cursor: number }>()
    mockApi.myBattleHistory
      .mockResolvedValueOnce({ items: allItems, next_cursor: 81 } as any)
      .mockReturnValueOnce(winD.promise)
      .mockResolvedValue({ items: [item(79, 'win'), item(77, 'win')], next_cursor: 0 } as any)
    const { wrapper } = await mountBattles()
    expect(wrapper.find('.load-more').exists()).toBe(true)

    await chip(wrapper, '胜利').trigger('click')
    await flushPromises()
    expect(wrapper.find('.load-more').exists(), '新筛选首屏成功前不得保留旧翻页入口').toBe(false)
    // 直接调用翻页入口也必须被拦住
    ;(wrapper.vm as any).loadMore()
    await flushPromises()
    expect(mockApi.myBattleHistory).toHaveBeenCalledTimes(2)
    for (const call of mockApi.myBattleHistory.mock.calls) {
      expect(call[3], '不得发出带旧游标 81 的请求').not.toBe(81)
    }

    winD.resolve({ items: Array.from({ length: 12 }, (_, i) => item(90 - i * 2, 'win')), next_cursor: 61 })
    await flushPromises()
    expect(wrapper.findAll('.battle-row')).toHaveLength(12)
    expect(wrapper.vm.loading).toBe(false)
    expect(wrapper.find('.load-more').exists()).toBe(true)
    wrapper.unmount()
  })

  it('新首屏失败只留当前筛选的首页重试，旧游标不会跳过前面的胜场', async () => {
    const allItems = Array.from({ length: 20 }, (_, i) => item(100 - i, i % 2 === 0 ? 'win' : 'lose'))
    const winD = deferred<{ items: any[]; next_cursor: number }>()
    mockApi.myBattleHistory
      .mockResolvedValueOnce({ items: allItems, next_cursor: 81 } as any)
      .mockReturnValueOnce(winD.promise)
      .mockResolvedValueOnce({ items: [item(95, 'win'), item(93, 'win')], next_cursor: 0 } as any)
    const { wrapper } = await mountBattles()

    await chip(wrapper, '胜利').trigger('click')
    await flushPromises()
    winD.reject(new Error('离线'))
    await flushPromises()
    expect(wrapper.find('.load-more').exists()).toBe(false)
    expect(wrapper.findAll('.battle-row')).toHaveLength(0)
    const retry = wrapper.find('.load-error-retry')
    expect(retry.exists(), '首屏失败应提供当前筛选的首页重试入口').toBe(true)

    await retry.trigger('click')
    await flushPromises()
    expect(mockApi.myBattleHistory).toHaveBeenCalledTimes(3)
    for (const call of mockApi.myBattleHistory.mock.calls) {
      expect(call[3]).not.toBe(81)
    }
    expect(wrapper.findAll('.battle-row').map((r) => r.text())).toContainEqual(expect.stringContaining('第 4 关'))
    expect(wrapper.vm.loading).toBe(false)
    wrapper.unmount()
  })
})

describe('#578 过期翻页请求失败不污染新筛选', () => {
  it('旧全部翻页晚 reject 后，新胜利筛选仍显示正常加载更多；当前筛选翻页失败才显示重试', async () => {
    const allItems = Array.from({ length: 20 }, (_, i) => item(100 - i, i % 2 === 0 ? 'win' : 'lose'))
    const oldMore = deferred<{ items: any[]; next_cursor: number }>()
    mockApi.myBattleHistory
      .mockResolvedValueOnce({ items: allItems, next_cursor: 81 } as any)
      .mockReturnValueOnce(oldMore.promise) // 全部 → 加载更多（cursor=81）
      .mockResolvedValueOnce({ items: Array.from({ length: 20 }, (_, i) => item(80 - i, 'win')), next_cursor: 61 } as any)
    const { wrapper } = await mountBattles()
    expect(wrapper.find('.load-more').exists()).toBe(true)
    await wrapper.find('.load-more').trigger('click')
    await flushPromises()
    expect(mockApi.myBattleHistory).toHaveBeenCalledTimes(2)
    expect(mockApi.myBattleHistory.mock.calls[1][3]).toBe(81)

    await chip(wrapper, '胜利').trigger('click')
    await flushPromises()
    expect(wrapper.findAll('.battle-row')).toHaveLength(20)
    expect(wrapper.find('.load-more').text()).toContain('加载更多')
    expect(wrapper.find('.load-more').text()).not.toContain('失败')

    oldMore.reject(new Error('超时'))
    await flushPromises()
    expect(wrapper.find('.load-more').text()).toContain('加载更多')
    expect(wrapper.find('.load-more').text()).not.toContain('加载更多失败')
    expect(wrapper.findAll('.battle-row')).toHaveLength(20)

    // 当前筛选自己的翻页失败才显示重试提示
    mockApi.myBattleHistory.mockRejectedValueOnce(new Error('当前筛选网络错'))
    await wrapper.find('.load-more').trigger('click')
    await flushPromises()
    expect(wrapper.find('.load-more').text()).toContain('加载更多失败')
    wrapper.unmount()
  })
})
