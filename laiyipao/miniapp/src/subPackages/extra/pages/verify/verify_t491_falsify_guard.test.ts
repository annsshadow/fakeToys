// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t491（t483-2）：verify.vue doFalsify 旧结论清理与 replaying/falsifying 并发互斥。
 *
 * 1) 验真通过后点「提交伪造哈希」失败：旧裁定卡与错误提示不能并存；
 * 2) 本地重放提交在途时点伪造哈希：不得发起第二次 verifyReplay。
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

async function fetchInfo(wrapper: any) {
  const input = wrapper.find('input')
  ;(input.element as HTMLInputElement).value = '9'
  await input.trigger('input')
  await wrapper.findAll('.btn').find((b: any) => b.text() === '取复现信息')!.trigger('click')
  await flushPromises()
}

async function clickReplay(wrapper: any) {
  vi.useFakeTimers()
  try {
    await wrapper.findAll('.btn').find((b: any) => b.text().includes('本地重放并提交'))!.trigger('click')
    await vi.advanceTimersByTimeAsync(30)
  } finally {
    vi.useRealTimers()
  }
  await flushPromises()
}

function clickFalsify(wrapper: any) {
  return wrapper.findAll('.btn').find((b: any) => b.text().includes('伪造哈希'))!.trigger('click')
}

describe('verify.vue doFalsify 旧结论清理与并发互斥（t491）', () => {
  it('验真通过后点伪造哈希失败：旧裁定卡与错误提示不并存', async () => {
    const { wrapper } = mountPage(Verify)
    await flushPromises()
    await fetchInfo(wrapper)
    await clickReplay(wrapper)
    expect(wrapper.find('#r17-authority-card').exists()).toBe(true)
    expect(wrapper.text()).toContain('验真通过')

    mockApi.verifyReplay.mockRejectedValueOnce(new Error('伪造哈希验真失败'))
    await clickFalsify(wrapper)
    await flushPromises()
    expect(wrapper.find('#r17-authority-card').exists()).toBe(false)
    expect(wrapper.find('.verdict-box').exists()).toBe(false)
    expect(wrapper.find('#verify-battle-err').text()).toContain('伪造哈希验真失败')
  })

  it('重放提交在途时点伪造哈希：不并发发起第二次 verifyReplay', async () => {
    mockApi.verifyReplay.mockImplementation((() => new Promise((resolve) => {
      releaseVerify = resolve
    })) as any)
    const { wrapper } = mountPage(Verify)
    await flushPromises()
    await fetchInfo(wrapper)
    await clickReplay(wrapper)
    expect(mockApi.verifyReplay).toHaveBeenCalledTimes(1)
    expect(releaseVerify).not.toBeNull()

    await clickFalsify(wrapper)
    await flushPromises()
    expect(mockApi.verifyReplay).toHaveBeenCalledTimes(1)
    expect(wrapper.find('#verify-battle-err').exists()).toBe(false)
  })
})
