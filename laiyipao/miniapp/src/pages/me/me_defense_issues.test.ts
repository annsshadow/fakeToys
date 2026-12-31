// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * #594/#595/#597/#598：我的页防线与护盾/挑战竞态。
 * - #594 保存响应缺战绩时不得把已有 4 胜 3 负抹成 0/0；
 * - #595 停留页面跨过 shielded_until 后倒计时、按钮与首次点击参数同步翻转；
 * - #597 首次挑战关卡异步加载期间锁定，避免并发两次上报；
 * - #598 无自身防线时剩余挑战次数按顶层/结算回读计数，不恒显示 3。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Me from './me.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../test/uni-mock'
import { mountPage } from '../../test/page'
import { makeConfig, makeLevel, makeSkill } from '../../test/fixtures'
import type { ChallengeOutcome, DefenseView } from '@/game/defense'

const { isMutedMock, setMutedMock } = vi.hoisted(() => ({
  isMutedMock: vi.fn(),
  setMutedMock: vi.fn(),
}))
vi.mock('@/audio/sfx', () => ({ isMuted: isMutedMock, setMuted: setMutedMock }))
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
  fetchDefenses: vi.fn(),
  saveDefense: vi.fn(),
  challengeDefense: vi.fn(),
  fetchLevel: vi.fn(),
  fetchMyEquipment: vi.fn(),
  fetchMastery: vi.fn(),
  updateNickname: vi.fn(),
  logout: vi.fn(),
  myChallengeHistory: vi.fn(),
  myDefenseChallenges: vi.fn(),
  myBattleHistory: vi.fn(),
  myPurchases: vi.fn(),
  myRedemptions: vi.fn(),
  myOrders: vi.fn(),
  fetchMyStars: vi.fn(),
}))
vi.mock('@/game/defense', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/game/defense')>()
  return {
    runChallenge: vi.fn(),
    validateSnapshot: vi.fn(() => ({ ok: true })),
    isShieldActive: actual.isShieldActive,
  }
})

const mockApi = vi.mocked(api, true)
const defenseModule = await import('@/game/defense')
const runChallengeMock = vi.mocked(defenseModule.runChallenge)

function defenseView(over: Partial<DefenseView> = {}): DefenseView {
  return {
    id: 5, name: '我的防线', owner_name: '对手', power: 100,
    element_coverage: 3, mastery_done: 0, wins: 4, losses: 3,
    snapshot_hash: 'abcdef1234567890', snapshot: { skills: [1] },
    can_challenge: true, challenge_blocked: '',
    ...over,
  } as DefenseView
}
function outcome(): ChallengeOutcome {
  return {
    won: true,
    report: { seed: '42', won: true, duration_ms: 1000, hp_left_pct: 0, replay_hash: 'aaaabbbb', replay_skills: '' },
    stats: { kills: 3, leaked: 0, waves: 2, score: 100, durationMs: 1000, hpLeftPct: 0 },
  } as unknown as ChallengeOutcome
}
function deferred<T>() {
  let resolve!: (v: T) => void
  let reject!: (e: unknown) => void
  const promise = new Promise<T>((res, rej) => { resolve = res; reject = rej })
  return { promise, resolve, reject }
}
let serverNow = Date.parse('2026-06-01T00:00:00Z')
async function mountMe() {
  const mounted = mountPage(Me, (store) => {
    vi.spyOn(store, 'estimateServerNowMs').mockImplementation(() => serverNow)
  })
  await flushPromises()
  await flushPromises()
  return mounted
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval'] })
  serverNow = Date.parse('2026-06-01T00:00:00Z')
  installUniMock()
  isMutedMock.mockReturnValue(false)
  setMutedMock.mockClear()
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  })
  mockApi.fetchConfigIfVersion.mockResolvedValue({
    status: 'modified',
    config: makeConfig({ levels: [makeLevel()], skills: [makeSkill({ id: 1, apply_element: '' })] }),
    serverTimeMs: 0,
  })
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [1] })
  mockApi.fetchMyEquipment.mockResolvedValue({ items: [{ id: 1, code: 'w', name: '炮', slot: 'weapon', tier: 1, element: 'kinetic', descr: '', base_armor: 0, base_bonus_pct: 50, unlock_level: 1, owned: true, equipped: true, level: 1, star: 1 }] })
  mockApi.fetchMastery.mockResolvedValue({ points: 3, nodes: [11], families: [] })
  mockApi.fetchDefenses.mockResolvedValue({
    mine: defenseView({ shielded_until: '2026-06-01T00:10:00Z', my_attempts_today: 0 } as any),
    candidates: [defenseView({ id: 9, owner_name: '对手' })],
    attempt_limit: 3,
  } as any)
  mockApi.saveDefense.mockResolvedValue({ defense: defenseView({ shielded_until: '2026-06-01T00:10:00Z' } as any) } as any)
  mockApi.challengeDefense.mockResolvedValue({ stolen: {}, my_attempts_today: 1 } as any)
  mockApi.fetchLevel.mockResolvedValue(makeLevel({ id: 1, waves: [{ wave_index: 0, spawns: [] }] }) as any)
  for (const fn of [mockApi.myChallengeHistory, mockApi.myDefenseChallenges, mockApi.myBattleHistory, mockApi.myPurchases, mockApi.myRedemptions, mockApi.myOrders]) {
    fn.mockResolvedValue({ items: [] } as any)
  }
  mockApi.fetchMyStars.mockResolvedValue({ stars: {} } as any)
  runChallengeMock.mockReturnValue(outcome())
})
afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('#594 护盾/保存响应不抹掉已有战绩', () => {
  it('开盾/关盾与保存防线响应缺失 wins/losses 时，当前卡片仍显示 4 胜 3 负', async () => {
    const mine = defenseView({ shielded_until: '2026-06-01T00:10:00Z', wins: 4, losses: 3 } as any)
    mockApi.fetchDefenses.mockResolvedValue({ mine, candidates: [], attempt_limit: 3 } as any)
    // 模拟旧 upsert 只回读 id/shielded_until（wins/losses 零值）
    mockApi.saveDefense.mockResolvedValue({
      defense: { ...mine, wins: 0, losses: 0, shielded_until: null },
    } as any)
    const { wrapper } = await mountMe()
    expect(wrapper.text()).toContain('4 胜 / 3 负')

    ;(wrapper.vm as any).toggleShield()
    await flushPromises()
    expect((wrapper.vm as any).myDefense.wins).toBe(4)
    expect((wrapper.vm as any).myDefense.losses).toBe(3)
    expect(wrapper.text()).toContain('4 胜 / 3 负')

    ;(wrapper.vm as any).saveDefense()
    await flushPromises()
    expect((wrapper.vm as any).myDefense.wins).toBe(4)
    expect(wrapper.text()).toContain('4 胜 / 3 负')
    wrapper.unmount()
  })

  it('服务端响应带回真实战绩时以响应为准', async () => {
    const mine = defenseView({ shielded_until: '', wins: 4, losses: 3 } as any)
    mockApi.fetchDefenses.mockResolvedValue({ mine, candidates: [], attempt_limit: 3 } as any)
    mockApi.saveDefense.mockResolvedValue({
      defense: { ...mine, wins: 5, losses: 3, shielded_until: '2026-06-01T00:10:00Z' },
    } as any)
    const { wrapper } = await mountMe()
    ;(wrapper.vm as any).toggleShield()
    await flushPromises()
    expect((wrapper.vm as any).myDefense.wins).toBe(5)
    expect(wrapper.text()).toContain('5 胜 / 3 负')
    wrapper.unmount()
  })
})

describe('#595 页面停留跨过护盾到期时间', () => {
  it('到期时剩余时间消失、按钮翻转为开启，首次点击发送 shield_hours=24', async () => {
    const { wrapper } = await mountMe()
    const btn = () => wrapper.findAll('[aria-label="关闭 24h 护盾"], [aria-label="开启 24h 护盾"]')[0]
    expect(btn()!.text()).toBe('关闭 24h 护盾')
    expect(btn()!.attributes('aria-pressed')).toBe('true')
    expect((wrapper.vm as any).shieldRemainText).toContain('护盾剩余')

    // 服务端时钟越过 shielded_until（00:10:00Z），页面未触发防线刷新
    serverNow = Date.parse('2026-06-01T00:10:01Z')
    vi.advanceTimersByTime(1000)
    await flushPromises()
    expect((wrapper.vm as any).shieldRemainText).toBe('')
    expect(btn()!.text()).toBe('开启 24h 护盾')
    expect(btn()!.attributes('aria-pressed')).toBe('false')

    await btn()!.trigger('click')
    await flushPromises()
    expect(mockApi.saveDefense).toHaveBeenCalledWith(expect.objectContaining({ shield_hours: 24 }))
    wrapper.unmount()
  })

  it('后台挂起未推进定时器时，点击前仍按当前服务端时间重新校验', async () => {
    const { wrapper } = await mountMe()
    serverNow = Date.parse('2026-06-01T00:11:00Z')
    // 不推进定时器，直接点击
    ;(wrapper.vm as any).toggleShield()
    await flushPromises()
    expect(mockApi.saveDefense).toHaveBeenCalledWith(expect.objectContaining({ shield_hours: 24 }))
    wrapper.unmount()
  })
})

describe('#597 首次挑战关卡加载期间只提交一次', () => {
  it('关卡缓存为空时快速连点两次同一防线：仅一次 challengeDefense；失败后可重试', async () => {
    const target = defenseView({ id: 9, owner_name: '对手' })
    const levelD = deferred<any>()
    mockApi.fetchLevel.mockReturnValueOnce(levelD.promise)
      .mockResolvedValue(makeLevel({ id: 1, waves: [{ wave_index: 0, spawns: [] }] }) as any)
    const submitD = deferred<any>()
    mockApi.challengeDefense.mockReturnValueOnce(submitD.promise).mockResolvedValue({ stolen: {}, my_attempts_today: 2 } as any)
    const { wrapper } = await mountMe()
    const challengeBtn = () => wrapper.findAll('.cand .btn')[0]

    ;(wrapper.vm as any).challenge(target)
    ;(wrapper.vm as any).challenge(target)
    expect(mockApi.fetchLevel).toHaveBeenCalledTimes(1)
    expect((wrapper.vm as any).simulating).toBe(target.id)

    levelD.resolve(makeLevel({ id: 1, waves: [{ wave_index: 0, spawns: [] }] }))
    await flushPromises()
    vi.advanceTimersByTime(30)
    await flushPromises()
    expect(mockApi.challengeDefense).toHaveBeenCalledTimes(1)

    // 首笔提交在途时再点不同目标也不得重复提交
    ;(wrapper.vm as any).challenge(defenseView({ id: 10, owner_name: '另一对手' }))
    await flushPromises()
    expect(mockApi.challengeDefense).toHaveBeenCalledTimes(1)

    submitD.resolve({ stolen: {}, my_attempts_today: 1 })
    await flushPromises()
    expect((wrapper.vm as any).simulating).toBe(0)
    expect(challengeBtn()!.text()).toBe('挑战')
    wrapper.unmount()
  })

  it('关卡加载失败释放锁，之后可正常重试并提交一次', async () => {
    const target = defenseView({ id: 9 })
    mockApi.fetchLevel
      .mockRejectedValueOnce(new Error('关卡加载失败'))
      .mockResolvedValue(makeLevel({ id: 1, waves: [{ wave_index: 0, spawns: [] }] }) as any)
    const { wrapper } = await mountMe()
    ;(wrapper.vm as any).challenge(target)
    await flushPromises()
    expect((wrapper.vm as any).simulating).toBe(0)
    expect(mockApi.challengeDefense).not.toHaveBeenCalled()

    ;(wrapper.vm as any).challenge(target)
    await flushPromises()
    vi.advanceTimersByTime(30)
    await flushPromises()
    expect(mockApi.challengeDefense).toHaveBeenCalledTimes(1)
    wrapper.unmount()
  })
})

describe('#598 无自身防线时的今日剩余次数', () => {
  it('顶层 attempts_today 优先于 mine：无自身防线且用尽 3 次时显示 0 次', async () => {
    mockApi.fetchDefenses.mockResolvedValue({
      mine: null,
      candidates: [defenseView({ id: 9, can_challenge: false, challenge_blocked: '今日挑战次数已用尽（3/3）' })],
      attempt_limit: 3,
      attempts_today: 3,
    } as any)
    const { wrapper } = await mountMe()
    expect((wrapper.vm as any).attackLeft).toBe(0)
    expect(wrapper.text()).toContain('今日剩余 0 次')
    wrapper.unmount()
  })

  it('对接服务端顶层 attempts_used_today / attempts_remaining_today（无自身防线）', async () => {
    mockApi.fetchDefenses.mockResolvedValue({
      mine: null,
      candidates: [defenseView({ id: 9 })],
      attempt_limit: 3,
      attempts_used_today: 2,
      attempts_remaining_today: 1,
    } as any)
    const { wrapper } = await mountMe()
    expect((wrapper.vm as any).attackLeft).toBe(1)
    expect(wrapper.text()).toContain('今日剩余 1 次')
    wrapper.unmount()
  })

  it('旧接口缺顶层计数时：无 mine 不谎报 3 次，挑战结算回读后更新剩余', async () => {
    const list = () => ({
      mine: null,
      candidates: [defenseView({ id: 9 })],
      attempt_limit: 3,
    })
    mockApi.fetchDefenses.mockImplementation(async () => list() as any)
    const { wrapper } = await mountMe()
    expect((wrapper.vm as any).attackLeft).toBe(null)
    expect(wrapper.text()).toContain('今日剩余 未知 次')

    ;(wrapper.vm as any).challenge(defenseView({ id: 9 }))
    await flushPromises()
    vi.advanceTimersByTime(30)
    await flushPromises()
    expect(mockApi.challengeDefense).toHaveBeenCalledTimes(1)
    expect((wrapper.vm as any).attackLeft).toBe(2)
    expect(wrapper.text()).toContain('今日剩余 2 次')
    wrapper.unmount()
  })
})
