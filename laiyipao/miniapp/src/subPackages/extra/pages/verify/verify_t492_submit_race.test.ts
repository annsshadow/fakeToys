// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t492（t483-3）：verify.vue submit 跨局响应竞态。
 *
 * submit() 没有请求序号、与 fetchReplay() 也不互斥：A 局的 verifyReplay 在途时
 * 玩家切到 B 局并重新取复现信息，A 的旧响应回来会把 A 的裁定卡/记录覆盖到 B 局页面上。
 * 期望：切局（fetchReplay 入口）后旧提交的响应被丢弃，不写 result、不写本次验真记录。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Verify from './verify.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../../../test/uni-mock'
import { mountPage } from '../../../../test/page'
import { makeConfig } from '../../../../test/fixtures'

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
  getReplay: vi.fn(),
  verifyReplay: vi.fn(),
}))

vi.mock('@/game/replay', () => ({
  replay: vi.fn(),
  prettyHash: vi.fn((h: string) => `pretty(${h})`),
  prettyDuration: vi.fn((ms: number) => `${ms}ms`),
}))

const mockApi = vi.mocked(api, true)
const replayModule = await import('@/game/replay')
const runReplayMock = vi.mocked(replayModule, true).replay as unknown as ReturnType<typeof vi.fn>

const replayInfoFixture = {
  battle_id: 9,
  level_id: 3,
  level: { wave_count: 2 },
  seed: '42',
  build: {
    skills: { d: { slot: 0, name: '燃烧弹', element: 'fire' } },
    attacker: { attack: 100, crit_permille: 50, element_coef_permille: 400 },
  },
  created_at: '2026-01-01T00:00:00Z',
  expected_hash: 'abcdef0123456789',
}

let releaseVerify: ((v: unknown) => void) | null = null

beforeEach(() => {
  installUniMock()
  releaseVerify = null
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a',
    refresh_token: 'r',
    expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  } as any)
  mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: makeConfig(), serverTimeMs: 0 } as any)
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} } as any)
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.getReplay.mockResolvedValue(replayInfoFixture as any)
  mockApi.verifyReplay.mockResolvedValue({ matched: true, actual_hash: 'abc', expected_hash: 'abcdef0123456789' } as any)
  runReplayMock.mockReturnValue({
    matched: true,
    computedHash: 'abc',
    stats: { kills: 5, leaked: 1, waves: 2, durationMs: 1234 },
  } as any)
})

afterEach(async () => {
  releaseVerify?.({ matched: true, actual_hash: 'abc', expected_hash: 'abcdef0123456789' })
  await flushPromises()
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

async function fetchInfo(wrapper: any, id: string) {
  const input = wrapper.find('input')
  ;(input.element as HTMLInputElement).value = id
  await input.trigger('input')
  await wrapper.findAll('.btn').find((b: any) => b.text() === '取复现信息')!.trigger('click')
  await flushPromises()
}

describe('verify.vue submit 跨局响应竞态（t492）', () => {
  it('A 局提交挂起时切到 B 局取复现信息：A 的响应不覆盖新页面', async () => {
    mockApi.verifyReplay.mockImplementation((() => new Promise((resolve) => {
      releaseVerify = resolve
    })) as any)
    const { wrapper } = mountPage(Verify)
    await flushPromises()
    await fetchInfo(wrapper, '9')

    // A 局：本地重放并提交（verifyReplay 挂起）
    vi.useFakeTimers()
    try {
      await wrapper.findAll('.btn').find((b: any) => b.text().includes('本地重放并提交'))!.trigger('click')
      await vi.advanceTimersByTimeAsync(30)
    } finally {
      vi.useRealTimers()
    }
    await flushPromises()
    expect(mockApi.verifyReplay).toHaveBeenCalledTimes(1)
    expect(releaseVerify).not.toBeNull()

    // 切到 B 局并重新取复现信息
    await fetchInfo(wrapper, '12')
    expect(mockApi.getReplay).toHaveBeenLastCalledWith(12)

    // A 局的旧响应此刻才回来
    releaseVerify?.({ matched: true, actual_hash: 'abc', expected_hash: 'abcdef0123456789' })
    releaseVerify = null
    await flushPromises()

    expect(wrapper.find('#r17-authority-card').exists()).toBe(false)
    expect((wrapper.vm as any).verifyHistory.some((h: any) => h.id === 9)).toBe(false)
  })
})
