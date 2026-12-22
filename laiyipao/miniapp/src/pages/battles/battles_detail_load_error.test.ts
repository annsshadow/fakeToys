// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t6：battles.vue 战报详情加载失败必须有可见反馈，且一次点击即可重试。
 *
 * 修前：loadDetail 的 catch 是空的（只留注释「保留展开态，可再次点击重试」），
 * 失败后展开区是一块空白；而 toggleDetail 对已展开行只做收起，
 * 玩家要点两下（收起→再展开）才会重新请求，很容易以为这局没有详情。
 * 本用例钉住：失败可见 + 面板内一键重试 + 重试成功后详情落地。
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
  { id: 1, result: 'win', stars: 3, level_id: 4, score: 1234, kills: 20, leaked: 0, created_at: '2026-11-17T10:00:00Z' },
  { id: 2, result: 'lose', stars: 0, level_id: 5, score: 99, kills: 3, leaked: 12, created_at: '2026-11-16T10:00:00Z' },
]

const detail = (id: number) => ({
  id, level_id: id, result: 'win', stars: 3, score: 100 + id,
  kills: 5, leaked: 0, hp_left: 80, wave_reached: 3, duration_ms: 12000,
  shots: id * 10, hits: id * 5, reactions: 1, heat_max: 30,
  elements_used: {}, reactions_used: {}, terrain_used: [], loot: { coin: 10 },
  replay_hash: 'hash' + id, created_at: '2026-11-18T00:00:00Z',
})

beforeEach(() => {
  installUniMock()
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  })
  mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: {} as any, serverTimeMs: 0 })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [] })
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} })
  mockApi.myBattleHistory.mockResolvedValue({ items: history() } as any)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('battles.vue 战报详情加载失败（t6）', () => {
  it('失败：展开区给出可见提示与一键重试，重试成功后展示详情', async () => {
    mockApi.myBattleDetail
      .mockRejectedValueOnce(new Error('network'))
      .mockResolvedValueOnce(detail(1) as any)

    const { wrapper } = mountPage(Battles)
    await flushPromises()
    const rows = wrapper.findAll(".battle-row")
    expect(rows.length).toBe(2)

    await rows[0]!.trigger("click")
    await flushPromises()

    // 失败必须可见：不能是一块空白。
    const panel = wrapper.find(".battle-detail")
    expect(panel.exists()).toBe(true)
    expect(panel.text()).toContain("加载失败")

    // 一键重试：点一次就重新请求（修前要点两下收起再展开）。
    const retry = panel.find(".detail-retry")
    expect(retry.exists()).toBe(true)
    await retry.trigger("click")
    await flushPromises()
    expect(mockApi.myBattleDetail).toHaveBeenCalledTimes(2)
    expect(wrapper.find(".battle-detail").text()).toContain("hash1")
    expect(wrapper.find(".battle-detail").text()).not.toContain("加载失败")
  })

  // t8：t7 遗留 —— 同行开→收→再开使两个请求同时在飞，旧请求先失败、新请求后成功时，
  // 失败态不能永久盖住已经成功落地的详情（修前只能刷新恢复）。
  it('乱序响应：旧请求先失败、新请求后成功，面板必须显示详情而不是失败态', async () => {
    let rejectA!: (e: Error) => void
    let resolveB!: (v: any) => void
    const pendingA = new Promise<any>((_, rej) => { rejectA = rej })
    const pendingB = new Promise<any>((res) => { resolveB = res })
    mockApi.myBattleDetail
      .mockReturnValueOnce(pendingA as any)
      .mockReturnValueOnce(pendingB as any)

    const { wrapper } = mountPage(Battles)
    await flushPromises()
    const row = wrapper.findAll(".battle-row")[0]!

    await row.trigger("click") // 请求 A 在飞
    await flushPromises()
    await row.trigger("click") // 收起
    await flushPromises()
    await row.trigger("click") // 再次展开：请求 B 在飞
    await flushPromises()
    expect(mockApi.myBattleDetail).toHaveBeenCalledTimes(2)

    // 旧请求 A 先失败：B 仍在飞，面板应继续显示加载中，而不是闪出失败态。
    rejectA(new Error("network"))
    await flushPromises()
    expect(wrapper.find(".battle-detail").text()).toContain("加载中")
    expect(wrapper.find(".battle-detail").text()).not.toContain("加载失败")

    // 新请求 B 后成功：详情必须胜出，失败态不得残留。
    resolveB(detail(1))
    await flushPromises()
    const panel = wrapper.find(".battle-detail")
    expect(panel.text()).toContain("hash1")
    expect(panel.text()).not.toContain("加载失败")
  })

  // t22：t17 复核遗留 —— 反向乱序：旧请求先成功、新请求后失败。
  // 旧成功结果必须被丢弃，最终呈现新请求的失败态，且失败态可按 id 一键重试。
  it('乱序响应：旧请求先成功、新请求后失败，最终显示失败态并可重试', async () => {
    let resolveA!: (v: any) => void
    let rejectB!: (e: Error) => void
    const pendingA = new Promise<any>((res) => { resolveA = res })
    const pendingB = new Promise<any>((_, rej) => { rejectB = rej })
    mockApi.myBattleDetail
      .mockReturnValueOnce(pendingA as any)
      .mockReturnValueOnce(pendingB as any)
      .mockResolvedValueOnce(detail(1) as any)

    const { wrapper } = mountPage(Battles)
    await flushPromises()
    const row = wrapper.findAll(".battle-row")[0]!

    await row.trigger("click") // 请求 A 在飞
    await flushPromises()
    await row.trigger("click") // 收起
    await flushPromises()
    await row.trigger("click") // 再次展开：请求 B 在飞
    await flushPromises()
    expect(mockApi.myBattleDetail).toHaveBeenCalledTimes(2)

    // 旧请求 A 先成功：B 仍在飞，旧结果不得写进详情，面板保持加载中。
    resolveA(detail(1))
    await flushPromises()
    const panel = wrapper.find(".battle-detail")
    expect(panel.text()).toContain("加载中")
    expect(panel.text()).not.toContain("hash1")

    // 新请求 B 后失败：最终必须是失败态，而不是旧的成功详情。
    rejectB(new Error("network"))
    await flushPromises()
    expect(panel.text()).toContain("加载失败")
    expect(panel.text()).not.toContain("hash1")

    // 失败态按 id 可一键重试，成功后恢复详情。
    await panel.find(".detail-retry").trigger("click")
    await flushPromises()
    expect(mockApi.myBattleDetail).toHaveBeenCalledTimes(3)
    expect(wrapper.find(".battle-detail").text()).toContain("hash1")
    expect(wrapper.find(".battle-detail").text()).not.toContain("加载失败")
  })
})
