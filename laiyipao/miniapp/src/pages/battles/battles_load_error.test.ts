// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 真实缺陷回归：战报列表接口失败被当成「没有战报」。
 *
 * `battles.vue` 的 `reload()` catch 是空的（注释写「展示空态，不阻塞页面」），
 * 于是网络失败时 items 仍是 []，页面渲染的是
 *   「还没有战报 · 打一局战斗后… · 去关卡页挑一关开打 →」
 * —— 玩家以为自己没有战报，实际上是有但没拉到。同仓的 shop.vue 早就把
 * 「拉不到」与「商城真的空」分开（loadError + 页内提示），本页没有。
 *
 * 判据：失败时必须给出可读原因与重试入口，且不得出现「还没有战报」。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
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
}))

const mockApi = vi.mocked(api, true)

const history = () => [
  {
    id: 1, result: 'win', stars: 3, level_id: 4, score: 1234,
    kills: 20, leaked: 0, created_at: '2026-11-17T10:00:00Z',
  },
]

beforeEach(() => {
  installUniMock()
  // 每个用例都从干净队列开始：mockClear 不清 "Once" 实现队列，
  // 上一用例没用完的值会漏到下一个用例（实测过）。
  mockApi.myBattleHistory.mockReset()
  mockApi.myBattleHistory.mockResolvedValue({ items: [], next_cursor: 0 } as any)
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  } as any)
  mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: {} as any, serverTimeMs: 0 })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [] })
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} })
  mockApi.myBattleDetail.mockResolvedValue({} as any)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('battles.vue 列表加载失败不得伪装成空态', () => {
  it('接口失败：显示可读原因 + alert + 重试，且不显示「还没有战报」', async () => {
    mockApi.myBattleHistory.mockRejectedValueOnce(new Error('网络超时'))
    const { wrapper } = mountPage(Battles)
    await flushPromises()

    const text = wrapper.text()
    expect(text, '拉不到 ≠ 没有战报').not.toContain('还没有战报')
    expect(text, '必须给出可读失败原因').toContain('战报加载失败')
    expect(text, '必须带上真实错误原文，不吞掉').toContain('网络超时')
    expect(wrapper.find('[role="alert"]').exists(), '错误必须是无障碍可读的 alert').toBe(true)
    expect(text, '必须给重试入口').toContain('重试')
  })

  it('点重试后成功：错误消失、战报行出现', async () => {
    mockApi.myBattleHistory
      .mockRejectedValueOnce(new Error('网络超时'))
      .mockResolvedValueOnce({ items: history(), next_cursor: 0 } as any)
    const { wrapper } = mountPage(Battles)
    await flushPromises()

    const retry = wrapper.findAll('.load-error-retry')[0]
    expect(retry, '应渲染 .load-error-retry 重试入口').toBeTruthy()
    await retry!.trigger('click')
    await flushPromises()

    expect(wrapper.text()).not.toContain('战报加载失败')
    expect(wrapper.findAll('.battle-row').length).toBe(1)
  })

  it('接口成功但确实没有战报：仍显示正常空态（错误态不能吞掉真空态）', async () => {
    mockApi.myBattleHistory.mockResolvedValueOnce({ items: [], next_cursor: 0 } as any)
    const { wrapper } = mountPage(Battles)
    await flushPromises()

    expect(wrapper.text()).toContain('还没有战报')
    expect(wrapper.text()).not.toContain('战报加载失败')
  })
})
