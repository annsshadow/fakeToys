// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 战报详情命中缓存重开时，单例辅助面板（R14 建议）必须按当前局重算。
 *
 * 修前 loadDetail 命中 details 缓存直接 return：先展开 A（建议 = 火焰候选），
 * 再展开 B（建议 = 冰霜候选），收起 B 后重开 A，A 的详情下面仍挂着 B 的
 * 「一键替换为 冰霜候选」—— 点下去会拿 B 的建议写 A 的配置。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Battles from './battles.vue'
import * as api from '@/api/client'
import { fetchAdviceAction } from '@/pages/_shared/r14AdviceAction'
import { installUniMock } from '../../test/uni-mock'
import { mountPage } from '../../test/page'

vi.mock('@/api/client', () => ({
  guestLogin: vi.fn(), fetchConfigIfVersion: vi.fn(), fetchWallet: vi.fn(), fetchMe: vi.fn(),
  fetchLoadout: vi.fn(), saveLoadout: vi.fn(), setTokenInternal: vi.fn(),
  hasUsableToken: vi.fn(() => false), onAuthFailure: vi.fn(() => () => {}),
  loadProfile: vi.fn(() => null), saveProfile: vi.fn(), login: vi.fn(), saveLastUsername: vi.fn(),
  myBattleHistory: vi.fn(), myBattleDetail: vi.fn(), request: vi.fn(), saveEquippedEquipment: vi.fn(),
}))
vi.mock('@/pages/_shared/r14AdviceAction', async (importOriginal) => {
  const orig = await importOriginal<typeof import('@/pages/_shared/r14AdviceAction')>()
  return { ...orig, fetchAdviceAction: vi.fn(), applyAdviceAction: vi.fn() }
})

const mockApi = vi.mocked(api, true)
const mockFetch = vi.mocked(fetchAdviceAction, true)

const detail = (id: number, element: string) => ({
  id, level_id: id, result: 'win', stars: 3, score: 100 + id,
  kills: 5, leaked: 0, hp_left: 80, wave_reached: 3, duration_ms: 12000,
  shots: 10, hits: 5, reactions: 1, heat_max: 30,
  elements_used: { [element]: 3 }, reactions_used: {}, terrain_used: [],
  loot: { coin: 10 }, replay_hash: 'hash' + id, created_at: '2026-11-18T00:00:00Z',
})

beforeEach(() => {
  installUniMock()
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  } as any)
  mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: {} as any, serverTimeMs: 0 })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [] })
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} })
  mockApi.myBattleHistory.mockResolvedValue({
    items: [
      { id: 1, result: 'win', stars: 3, level_id: 1, score: 101, kills: 5, leaked: 0, created_at: '2026-11-17T10:00:00Z' },
      { id: 2, result: 'win', stars: 3, level_id: 2, score: 102, kills: 5, leaked: 0, created_at: '2026-11-16T10:00:00Z' },
    ],
  } as any)
  mockApi.myBattleDetail.mockImplementation(((id: number) => Promise.resolve(
    id === 1 ? detail(1, 'fire') : detail(2, 'ice'),
  )) as any)
  mockFetch.mockImplementation(((q: any) => Promise.resolve({
    badge: 'AI', element: q.element, expectedReaction: '',
    basedOn: ['/config: 技能池'], kind: 'skill', candidateId: 21, replacedId: 11,
    candidateName: q.element === 'fire' ? '火焰候选' : '冰霜候选', replacedName: '旧技能',
    params: { kind: 'skill', id: 21, replace: 11 }, previewRoute: '', evidence: [], impact: null,
    status: 'ready', empty: null,
  })) as any)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('battles.vue 详情缓存与单例辅助面板', () => {
  it('A → B → 收起 B → 重开 A：建议面板回到 A 的候选，而不是 B 的', async () => {
    const { wrapper } = mountPage(Battles)
    await flushPromises()
    const rows = wrapper.findAll('.battle-row')
    expect(rows.length).toBe(2)

    await rows[0]!.trigger('click')
    await flushPromises()
    expect(wrapper.find('.r14-advice').text()).toContain('火焰候选')

    await rows[1]!.trigger('click')
    await flushPromises()
    expect(wrapper.find('.r14-advice').text()).toContain('冰霜候选')

    // 收起 B，再重开 A（详情已命中缓存）
    await rows[1]!.trigger('click')
    await flushPromises()
    await rows[0]!.trigger('click')
    await flushPromises()

    expect(wrapper.find('.battle-detail').text()).toContain('hash1')
    expect(wrapper.find('.r14-advice').text()).toContain('火焰候选')
    expect(wrapper.find('.r14-advice').text()).not.toContain('冰霜候选')
  })
})
