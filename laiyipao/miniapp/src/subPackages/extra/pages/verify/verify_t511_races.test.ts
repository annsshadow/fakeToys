// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t511（t504-1/2）：verify.vue 剩余的两处「旧局覆盖新局」竞态。
 *
 * 1) fetchReplay 自身的回写未校验 battle_id：A 局请求在途时切到 B 局，
 *    旧响应仍会把 A 局的复现信息写进 B 局页面；
 * 2) doReplay 的 30ms 延迟窗口内切局：旧局的本地重放仍写 outcome，
 *    并以旧 hash 向新 battle_id 提交 verifyReplay。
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

function replayInfoFor(battleId: number, expectedHash: string) {
  return {
    battle_id: battleId,
    level_id: 3,
    level: { wave_count: 2 },
    seed: '42',
    build: {
      skills: { d: { slot: 0, name: '燃烧弹', element: 'fire' } },
      attacker: { attack: 100, crit_permille: 50, element_coef_permille: 400 },
    },
    created_at: '2026-01-01T00:00:00Z',
    expected_hash: expectedHash,
  }
}

let releaseFetch: ((v: unknown) => void) | null = null

beforeEach(() => {
  installUniMock()
  releaseFetch = null
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a',
    refresh_token: 'r',
    expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  } as any)
  mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: makeConfig(), serverTimeMs: 0 } as any)
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} } as any)
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.getReplay.mockResolvedValue(replayInfoFor(9, 'abcdef0123456789') as any)
  mockApi.verifyReplay.mockResolvedValue({ matched: true, actual_hash: 'abc', expected_hash: 'abcdef0123456789' } as any)
  runReplayMock.mockReturnValue({
    matched: true,
    computedHash: 'abc',
    stats: { kills: 5, leaked: 1, waves: 2, durationMs: 1234 },
  } as any)
})

afterEach(async () => {
  releaseFetch?.(replayInfoFor(9, 'abcdef0123456789'))
  await flushPromises()
  vi.useRealTimers()
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

async function setBattleId(wrapper: any, value: string) {
  const input = wrapper.find('input')
  ;(input.element as HTMLInputElement).value = value
  await input.trigger('input')
}

/** 取复现信息按钮：在途时文案变「获取中…」，按 aria-label 定位。 */
function fetchBtn(wrapper: any) {
  return wrapper.findAll('.btn').find((b: any) => ['取复现信息', '获取中'].includes(b.attributes('aria-label') ?? ''))
}

describe('verify.vue 旧局响应与重放窗口竞态（t511）', () => {
  it('取复现信息在途时切局：旧响应不写进新局页面', async () => {
    mockApi.getReplay.mockImplementation((() => new Promise((resolve) => {
      releaseFetch = resolve
    })) as any)
    const { wrapper } = mountPage(Verify)
    await flushPromises()

    await setBattleId(wrapper, '9')
    await fetchBtn(wrapper)!.trigger('click')
    expect(mockApi.getReplay).toHaveBeenCalledTimes(1)

    // 切到 B 局并重新取信息（上一请求在途）
    await setBattleId(wrapper, '12')
    await fetchBtn(wrapper)!.trigger('click')

    releaseFetch!(replayInfoFor(9, 'abcdef0123456789'))
    releaseFetch = null
    await flushPromises()

    // A 局的复现信息不得出现在 B 局页面（按卡片标题判断，页面说明文案里也有「随机种子」字样）
    const titles = wrapper.findAll('.card-title').map((t: any) => t.text())
    expect(titles).not.toContain('复现信息')
    expect(wrapper.text()).not.toContain('服务端记录的哈希')
  })

  it('重放 30ms 延迟窗口内切局：不写旧局结论、不向新局提交旧 hash', async () => {
    const { wrapper } = mountPage(Verify)
    await flushPromises()
    await setBattleId(wrapper, '9')
    await fetchBtn(wrapper)!.trigger('click')
    await flushPromises()

    vi.useFakeTimers()
    try {
      await wrapper.findAll('.btn').find((b: any) => b.text().includes('本地重放并提交'))!.trigger('click')
      // 30ms 窗口内切局
      await setBattleId(wrapper, '12')
      await vi.advanceTimersByTimeAsync(30)
    } finally {
      vi.useRealTimers()
    }
    await flushPromises()

    expect(mockApi.verifyReplay).not.toHaveBeenCalled()
    expect(wrapper.find('.verdict-box').exists()).toBe(false)
  })
})
