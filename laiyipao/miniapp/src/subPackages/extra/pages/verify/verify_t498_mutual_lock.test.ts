// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t498（t496-1/3）：verify.vue 剩余并发与校验口径缺口。
 *
 * 1) 伪造哈希提交在途时点「本地重放并提交」：不得并发发起第二次 verifyReplay
 *    （doFalsify 已与重放互锁，doReplay 反向还缺守卫）；
 * 2) 取复现信息的 battle_id 校验与 submit 同口径（1.5 这类非整数不得发请求）；
 * 3) 点「本次验真记录」回填 battle_id 时撤下上一局的裁定卡。
 *
 * t496-2（切局后旧 submit 响应写回）已在 t492 修复并由 verify_t492_submit_race.test.ts 覆盖。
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

async function fetchInfo(wrapper: any, battleId = '9') {
  const input = wrapper.find('input')
  ;(input.element as HTMLInputElement).value = battleId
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

describe('verify.vue 并发互锁、battle_id 口径与旧卡清理（t498）', () => {
  it('伪造哈希提交在途时点重放：不并发发起第二次 verifyReplay', async () => {
    mockApi.verifyReplay.mockImplementation((() => new Promise((resolve) => {
      releaseVerify = resolve
    })) as any)
    const { wrapper } = mountPage(Verify)
    await flushPromises()
    await fetchInfo(wrapper)

    await clickFalsify(wrapper)
    expect(mockApi.verifyReplay).toHaveBeenCalledTimes(1)

    await clickReplay(wrapper)
    expect(mockApi.verifyReplay).toHaveBeenCalledTimes(1)
  })

  it('取复现信息与提交同口径：非整数 battle_id 不发请求', async () => {
    const { wrapper } = mountPage(Verify)
    await flushPromises()
    await fetchInfo(wrapper, '1.5')
    expect(mockApi.getReplay).not.toHaveBeenCalled()
    expect(wrapper.find('#verify-battle-err').text()).toContain('请输入有效的 battle_id')
  })

  it('点验真记录回填 battle_id 时撤下上一局裁定卡', async () => {
    const { wrapper } = mountPage(Verify)
    await flushPromises()
    await fetchInfo(wrapper)
    await clickFalsify(wrapper)
    await flushPromises()
    expect(wrapper.find('#r17-authority-card').exists()).toBe(true)

    await wrapper.find('.vh-row').trigger('click')
    await flushPromises()
    expect(wrapper.find('#r17-authority-card').exists()).toBe(false)
    expect(wrapper.find('.verdict-box').exists()).toBe(false)
  })

  it('点验真记录回填后自动拉取该局复现信息，不残留上一局数据', async () => {
    const { wrapper } = mountPage(Verify)
    await flushPromises()
    await fetchInfo(wrapper)
    await clickFalsify(wrapper)
    await flushPromises()
    expect(mockApi.getReplay).toHaveBeenCalledTimes(1)

    await wrapper.find('.vh-row').trigger('click')
    await flushPromises()
    expect(mockApi.getReplay).toHaveBeenCalledTimes(2)
    expect(wrapper.text()).toContain('复现信息')
  })
})
