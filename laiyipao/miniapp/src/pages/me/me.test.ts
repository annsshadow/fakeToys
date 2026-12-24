// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 我的页（me.vue）组件测试。
 * 覆盖：防线加载（mine/candidates/今日余量/护盾态）、保存防线与护盾开关、
 * 挑战流程的全部守卫（不可挑战 / 无关卡 / 无出战技能）与成功 / 上报失败分支、
 * 快照校验网关（snapshotOk 阻断挑战）、窃取展示文案。
 *
 * runChallenge / validateSnapshot（@/game/defense）是重型本地模拟，
 * 这里 mock 掉只测页面自身逻辑；error 形态的 outcome 与真实实现一致
 * （fail() 恒带 report 与 stats）。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Me from './me.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../test/uni-mock'
import { triggerUniHook } from '../../test/uni-app-stub'
import { mountPage } from '../../test/page'
import { makeConfig, makeLevel, makeSkill } from '../../test/fixtures'
import type { ChallengeOutcome, DefenseView } from '@/game/defense'
import { skillBaseDamageAtLevel, skillRulesFromServer } from '@/game/skill'

// R13 音效开关语义：用可控 mock 钉住"开关 checked=true 表示音效开启"。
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
  // 账号登录（测试环境共用一个账号）新增的 API 面：
  //   hasUsableToken —— 本地是否已有可用令牌（有就别再建游客号）
  //   loadProfile / saveProfile —— 身份摘要（昵称 + 是否游客）
  //   login / saveLastUsername —— 口令登录与用户名回填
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
  // 2026-10-21（P4-7 二轮审计 P2-9）：存防线前**必须**先把构筑加载出来 ——
  // 否则会存一份 `equipment: [] / mastery_nodes: []` 的空快照，
  // 正是 P4-7 要消灭的缺陷。所以这两条现在被页面真正依赖。
  fetchMyEquipment: vi.fn(),
  fetchMastery: vi.fn(),
  updateNickname: vi.fn(),
  // t551：退出登录确认框（POST /me/logout 由页面在确认后调用）。
  logout: vi.fn(),
  // t618：记录/星级加载（此前未 mock，调用抛 TypeError 被空 catch 吞掉）。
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
    validateSnapshot: vi.fn((c: DefenseView) => ({ ok: !String(c.snapshot_hash).startsWith('bad') })),
    // 第 134 轮：isShieldActive 是纯函数，用真实现（护盾时间判定本身就是被测行为）。
    isShieldActive: actual.isShieldActive,
  }
})

const mockApi = vi.mocked(api, true)
const defenseModule = await import('@/game/defense')
const runChallengeMock = vi.mocked(defenseModule.runChallenge)

let um: ReturnType<typeof installUniMock>

function defenseView(over: Partial<DefenseView> = {}): DefenseView {
  return {
    id: 5,
    name: '我的防线',
    owner_name: '对手',
    power: 100,
    element_coverage: 3,
    wins: 1,
    losses: 2,
    snapshot_hash: 'abcdef1234567890',
    snapshot: { skills: [1] },
    can_challenge: true,
    challenge_blocked: '',
    ...over,
  } as DefenseView
}

/** 与真实 runChallenge 的 fail() 同构：error 结果恒带 report 与 stats */
function outcome(over: Partial<ChallengeOutcome> = {}): ChallengeOutcome {
  return {
    won: true,
    report: { seed: '42', won: true, duration_ms: 1000, hp_left_pct: 0, replay_hash: 'aaaabbbb' },
    stats: { kills: 3, leaked: 0, waves: 2, score: 100, durationMs: 1000, hpLeftPct: 0 },
    ...over,
  } as ChallengeOutcome
}

beforeEach(() => {
  // T601：只接管定时器，不接管 setImmediate（flushPromises 依赖它）与 Date。
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval'] })
  um = installUniMock()
  isMutedMock.mockReturnValue(false)
  setMutedMock.mockClear()
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a',
    refresh_token: 'r',
    expires_at: '',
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
  // 构筑（装备 + 专精）：默认给一份**非空**的构筑 ——
  // 页面在构筑为空时会中止保存（那是对的）。
  mockApi.fetchMyEquipment.mockResolvedValue({
    items: [
      {
        id: 1,
        code: 'w_p1',
        name: '制式炮管',
        slot: 'weapon',
        tier: 1,
        element: 'kinetic',
        descr: '',
        base_armor: 0,
        base_bonus_pct: 50,
        unlock_level: 1,
        owned: true,
        equipped: true,
        level: 1,
        star: 1,
      },
    ],
  })
  mockApi.fetchMastery.mockResolvedValue({ points: 3, nodes: [11], families: [] })
  mockApi.fetchDefenses.mockResolvedValue({
    mine: defenseView({ shielded_until: '2099-01-02T00:00:00Z', my_attempts_today: 2 } as any),
    candidates: [defenseView()],
    attempt_limit: 5,
  } as any)
  mockApi.saveDefense.mockResolvedValue({ defense: defenseView({ snapshot_hash: 'feedface1234' }) } as any)
  mockApi.challengeDefense.mockResolvedValue({ stolen: { coin: 10, gem: 2, keys: 1, energy: 3, vip: 9 } })
  // 标准战场（第 1 关，含 waves）。第 150 轮起它走 GET /api/v1/levels/:1 按需取 ——
  // /config 的关卡是摘要，没有 waves，而引擎开局必须读它。
  mockApi.fetchLevel.mockResolvedValue(makeLevel({ id: 1, waves: [{ wave_index: 0, spawns: [] }] }) as any)
  // t618：默认全部成功且空表，保证既有用例不受影响；失败分支由单项用例覆写。
  mockApi.myChallengeHistory.mockResolvedValue({ items: [] } as any)
  mockApi.myDefenseChallenges.mockResolvedValue({ items: [] } as any)
  mockApi.myBattleHistory.mockResolvedValue({ items: [] } as any)
  mockApi.myPurchases.mockResolvedValue({ items: [] } as any)
  mockApi.myRedemptions.mockResolvedValue({ items: [] } as any)
  mockApi.myOrders.mockResolvedValue({ items: [] } as any)
  mockApi.fetchMyStars.mockResolvedValue({ stars: {} } as any)
  runChallengeMock.mockReturnValue(outcome())
})

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('me.vue 我的页', () => {
  it('R13 战斗音效开关 checked=true 表示音效开启：默认开启，关闭开关才 setMuted(true)', async () => {
    const { wrapper } = mountPage(Me)
    await flushPromises()

    const sw = wrapper.find('switch')
    expect(sw.attributes('checked')).toBe('true')
    expect((wrapper.vm as any).sfxEnabled).toBe(true)
    expect(setMutedMock).not.toHaveBeenCalled()

    // 用户关闭"战斗音效"开关 → 静音开启（setMuted(true)）
    ;(wrapper.vm as any).onSfxToggle({ detail: { value: false } })
    expect(setMutedMock).toHaveBeenCalledWith(true)
    expect((wrapper.vm as any).sfxEnabled).toBe(false)

    // 用户重新打开开关 → 取消静音（setMuted(false)）
    ;(wrapper.vm as any).onSfxToggle({ detail: { value: true } })
    expect(setMutedMock).toHaveBeenLastCalledWith(false)
    expect((wrapper.vm as any).sfxEnabled).toBe(true)
  })

  it('挂载后加载防线：渲染我的防线、候选列表与今日剩余次数', async () => {
    const { wrapper } = mountPage(Me)
    await flushPromises()
    expect(wrapper.text()).toContain('我的防线')
    expect(wrapper.text()).toContain('3/5') // 元素覆盖
    expect(wrapper.text()).toContain('1 胜 / 2 负')
    expect(wrapper.text()).toContain('可挑战的防线')
    expect(wrapper.text()).toContain('今日剩余 3 次') // attempt_limit 5 - my_attempts_today 2
    expect(wrapper.text()).toContain('关闭 24h 护盾') // shielded_until 未到期（远期）
  })

  it('第 134 轮：已过期但字段仍在的护盾 → 显示「开启」（不是按字段存在误判为开启）', async () => {
    const past = new Date(Date.now() - 48 * 3600_000).toISOString() // 2 天前到期
    // 第 140 轮：护盾现在按「服务端时钟基准」判断。server_time 必须与
    // 「现在」对齐（取真实当前时间），否则基准会早于 past，把过期护盾误判为开启。
    mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: {
      ...makeConfig({ levels: [makeLevel()], skills: [makeSkill({ id: 1, apply_element: '' })] }),
      server_time: new Date().toISOString(),
    }, serverTimeMs: 0 })
    mockApi.fetchDefenses.mockResolvedValue({
      mine: defenseView({ shielded_until: past } as any),
      candidates: [],
      attempt_limit: 3,
    } as any)
    const { wrapper } = mountPage(Me)
    await flushPromises()
    // 护盾其实已失效 → 按钮应是「开启 24h 护盾」（可重新开），而非「关闭」
    expect(wrapper.text()).toContain('开启 24h 护盾')
    expect(wrapper.text()).not.toContain('关闭 24h 护盾')
  })

  it('mine 为空 → "尚未设置防线"；快照不完整的候选不给挑战入口', async () => {
    mockApi.fetchDefenses.mockResolvedValue({
      mine: null,
      candidates: [defenseView({ snapshot_hash: 'badbadbadbad' })],
      attempt_limit: 3,
    } as any)
    const { wrapper } = mountPage(Me)
    await flushPromises()
    expect(wrapper.text()).toContain('尚未设置防线')
    expect(wrapper.text()).not.toContain('开启 24h 护盾')
    expect(wrapper.text()).toContain('快照不完整，无法模拟') // snapshotOk=false 的提示
  })

  it('今日余量下限夹 0（attempt_limit < 已用次数）', async () => {
    mockApi.fetchDefenses.mockResolvedValue({
      mine: defenseView({ my_attempts_today: 5 } as any),
      candidates: [defenseView()],
      attempt_limit: 2,
    } as any)
    const { wrapper } = mountPage(Me)
    await flushPromises()
    expect(wrapper.text()).toContain('今日剩余 0 次') // max(0, 2-5)
  })

  it('防线接口整体失败 → 如实显示原因并可重试（不白屏、不伪装成空）；候选里不可挑战者显示回退文案', async () => {
    mockApi.fetchDefenses.mockRejectedValueOnce(new Error('防线接口挂了'))
    const { wrapper } = mountPage(Me)
    await flushPromises()
    // t252：失败不再静默清空成「没有防线」，而是把原因上屏（battles.vue 同判据）。
    expect(wrapper.text()).toContain('防线加载失败')
    expect(wrapper.text()).toContain('防线接口挂了')
    expect(wrapper.text()).not.toContain('尚未设置防线')
    expect(wrapper.text()).not.toContain('可挑战的防线')

    // 恢复后返回带不可挑战候选的数据：blocked 缺省 → "暂时无法挑战"
    mockApi.fetchDefenses.mockResolvedValue({
      mine: null,
      candidates: [defenseView({ can_challenge: false, challenge_blocked: '' })],
      attempt_limit: 3,
    } as any)
    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()
    expect(wrapper.text()).toContain('暂时无法挑战')
  })

  it('护盾开关失败 → toast 错误信息', async () => {
    // 未开盾状态才有"开启 24h 护盾"按钮
    mockApi.fetchDefenses.mockResolvedValue({
      mine: defenseView({ shielded_until: undefined }),
      candidates: [],
      attempt_limit: 3,
    } as any)
    mockApi.saveDefense.mockRejectedValue(new Error('护盾保存失败'))
    const { wrapper } = mountPage(Me)
    await flushPromises()
    const shieldBtn = wrapper.findAll('.btn').find((b) => b.text().includes('开启 24h 护盾'))!
    await shieldBtn.trigger('click')
    await flushPromises()
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '护盾保存失败', icon: 'none' })
    // 状态未翻转
    expect(wrapper.text()).toContain('开启 24h 护盾')
  })

  it('保存防线成功：上报固定 works、toast 快照哈希并刷新列表', async () => {
    const { wrapper } = mountPage(Me)
    await flushPromises()
    const saveBtn = wrapper.findAll('.btn').find((b) => b.text().includes('保存当前构筑为防线'))!
    await saveBtn.trigger('click')
    await flushPromises()
    expect(mockApi.saveDefense).toHaveBeenCalledWith(
      expect.objectContaining({ name: '我的防线', works: ['slow_belt', 'block_wall', 'tesla_grid'], shield_hours: 0 }),
    )
    expect(um.mock.showToast).toHaveBeenCalledWith(
      expect.objectContaining({ title: expect.stringContaining('feedface') }),
    )
  })

  it('第 131 轮：点「保存防线」上报的 skills == 服务端槽位（非本地缺省 [1,2,3]）', async () => {
    mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [4, 0, 0, 0] } as any)
    const { wrapper } = mountPage(Me)
    await flushPromises()
    const saveBtn = wrapper.findAll('.btn').find((b) => b.text().includes('保存当前构筑为防线'))!
    await saveBtn.trigger('click')
    await flushPromises()
    // 修前这里会是本地缺省 [1,2,3]（技能 2/3 玩家根本没装）；修后必须是服务端 [4]
    expect(mockApi.saveDefense).toHaveBeenCalledWith(
      expect.objectContaining({ skills: [4] }),
    )
  })

  it('保存防线失败 → toast 错误信息', async () => {
    mockApi.saveDefense.mockRejectedValue(new Error('保存失败'))
    const { wrapper } = mountPage(Me)
    await flushPromises()
    const saveBtn = wrapper.findAll('.btn').find((b) => b.text().includes('保存当前构筑为防线'))!
    await saveBtn.trigger('click')
    await flushPromises()
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '保存失败', icon: 'none' })
  })

  it('护盾开关：未开 → shield_hours 24，成功后按钮翻转为关闭', async () => {
    mockApi.fetchDefenses.mockResolvedValue({
      mine: defenseView({ shielded_until: undefined }),
      candidates: [],
      attempt_limit: 3,
      mine_attempts_today: 0,
    } as any)
    // 真实服务端按 shield_hours=24 写入并返回 shielded_until（progression.go:744-748，R133 回读）；
    // 只有返回权威时间，按钮才应翻转为「关闭」。
    mockApi.saveDefense.mockResolvedValue({
      defense: defenseView({ shielded_until: '2999-01-02T00:00:00Z' }),
    } as any)
    const { wrapper } = mountPage(Me)
    await flushPromises()
    const shieldBtn = wrapper.findAll('.btn').find((b) => b.text().includes('开启 24h 护盾'))!
    await shieldBtn.trigger('click')
    await flushPromises()
    expect(mockApi.saveDefense).toHaveBeenCalledWith(
      expect.objectContaining({ shield_hours: 24 }),
    )
    expect(wrapper.text()).toContain('关闭 24h 护盾')
  })

  it('护盾开关键盘可达：Enter 与点击走同一条 toggleShield（t347）', async () => {
    mockApi.fetchDefenses.mockResolvedValue({
      mine: defenseView({ shielded_until: undefined }),
      candidates: [],
      attempt_limit: 3,
      mine_attempts_today: 0,
    } as any)
    mockApi.saveDefense.mockResolvedValue({
      defense: defenseView({ shielded_until: '2999-01-02T00:00:00Z' }),
    } as any)
    const { wrapper } = mountPage(Me)
    await flushPromises()
    const shieldBtn = wrapper.findAll('.btn').find((b) => b.text().includes('开启 24h 护盾'))!
    expect(shieldBtn.attributes('role')).toBe('button')
    expect(shieldBtn.attributes('tabindex')).toBe('0')
    expect(shieldBtn.attributes('aria-pressed')).toBe('false')
    await shieldBtn.trigger('keydown.enter')
    await flushPromises()
    expect(mockApi.saveDefense).toHaveBeenCalledWith(
      expect.objectContaining({ shield_hours: 24 }),
    )
    expect(wrapper.text()).toContain('关闭 24h 护盾')
  })

  it('修改密码取消键盘可达：Enter 关闭表单（t347）', async () => {
    const { wrapper } = mountPage(Me, (st) => {
      st.loggedIn = true
      st.isGuest = false
    })
    await flushPromises()
    const openBtn = wrapper.findAll('.btn').find((b) => b.text().trim() === '修改密码')!
    await openBtn.trigger('click')
    expect(wrapper.find('.pwd-form').exists()).toBe(true)
    const cancel = wrapper.findAll('.pwd-form [role="button"]').find((b) => b.text().includes('取消'))!
    await cancel.trigger('keydown.enter')
    expect(wrapper.find('.pwd-form').exists()).toBe(false)
  })

  it('t533 原生 <button> 键盘可达：「修改密码」按 Enter 进入表单（与点击同一路径）', async () => {
    // uni-app H5 把 <button> 渲染成不可聚焦的 <uni-button> 自定义元素：
    // 只有补 role/tabindex + keydown 复用 @click 表达式，键盘用户才能操作。
    const { wrapper } = mountPage(Me, (st) => {
      st.loggedIn = true
      st.isGuest = false
    })
    await flushPromises()
    const openBtn = wrapper.findAll('.btn').find((b) => b.text().trim() === '修改密码')!
    expect(openBtn.attributes('role')).toBe('button')
    expect(openBtn.attributes('tabindex')).toBe('0')
    await openBtn.trigger('keydown.enter')
    expect(wrapper.find('.pwd-form').exists()).toBe(true)
  })

  it('挑战成功：本地模拟后上报，展示战报与窃取资源、刷新钱包与防线', async () => {
    const { wrapper, store } = mountPage(Me)
    await flushPromises()
    await wrapper.findAll('.cand .btn')[0]!.trigger('click')
    await vi.advanceTimersByTimeAsync(30) // setTimeout(30) 让按钮先进"模拟中"
    await flushPromises()
    expect(runChallengeMock).toHaveBeenCalledWith(
      expect.objectContaining({ id: 5 }),
      expect.objectContaining({ level: expect.objectContaining({ id: 1 }), myEquipped: expect.anything() }),
      expect.any(Number), // 第 140 轮：第三参 = store.estimateServerNowMs() 服务端时钟基准
    )
    expect(mockApi.challengeDefense).toHaveBeenCalledWith(5, {
      seed: '42', // 第 132 轮：字符串上报（修前是 Number('42')=42）
      won: true,
      duration_ms: 1000,
      hp_left_pct: 0,
      replay_hash: 'aaaabbbb',
    })
    expect(wrapper.text()).toContain('攻破防线')
    expect(wrapper.text()).toContain('金币 10 · 钻石 2 · 钥匙 1 · 体力 3 · vip 9')
    expect(store.wallet.coin).toBe(1) // refreshWallet 生效
  })

  it('第 147 轮：挑战者技能底伤按实际等级烘入（防线挑战与 P1 同口径，不恒按 1 级模拟）', async () => {
    // 玩家技能 1 升到 3 级（服务端 build 权威）；config.skill_rules = {max_level:10, coef_permille:100}
    mockApi.fetchMe.mockResolvedValue({
      user_id: 7,
      build: {
        skills: { '1': { id: 1, level: 3 } },
        attacker: {
          attack: 100, crit_permille: 50, crit_multiplier_permille: 1500,
          reaction_mult_permille: 1000, element_cap: 3, reaction_tier: 1,
          element_coef_permille: 1000, heat_cap_permille: 0, armor_permille: 0, mechanic_permille: 0,
        },
      },
      build_rating: null,
      power: 9,
    } as any)
    const { wrapper } = mountPage(Me)
    await flushPromises()
    await wrapper.findAll('.cand .btn')[0]!.trigger('click')
    await vi.advanceTimersByTimeAsync(30)
    await flushPromises()

    const myEq = runChallengeMock.mock.calls[0]![1].myEquipped as any[]
    const s1 = myEq.find((e) => e.skillId === 1)!
    const rules = skillRulesFromServer({ max_level: 10, coef_permille: 100, base_cost: 100 })
    // 3 级 → coef 1200‰ → 100 * 1200 / 1000 = 120（非 1 级裸值 100）
    expect(s1.baseDamage).toBe(skillBaseDamageAtLevel(rules, 100n, 3))
    expect(s1.baseDamage).toBe(120n)
    expect(s1.baseDamage).not.toBe(100n) // 修前会直接拿内容表裸 base_damage（1 级）
  })

  it('第 140 轮：护盾态由服务端时钟估算决定（远未来 server_time → 本地视为未来的护盾按已过期处理）', async () => {
    // beforeEach 的 mine.shielded_until = 2099-01-02（远期）：
    // 按本地 2026 判是「护盾开启」；把服务端时钟设为 2100-01-01（estimate 用它），
    // 2099-01-02 已过期 → 按钮必须是「开启 24h 护盾」。
    // 若 me.vue 回退到裸 Date.now()，这条立刻红。
    mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: {
      ...makeConfig({ levels: [makeLevel()], skills: [makeSkill({ id: 1, apply_element: '' })] }),
      server_time: '2100-01-01T00:00:00Z',
    }, serverTimeMs: 0 })
    const { wrapper } = mountPage(Me)
    await flushPromises()
    expect(wrapper.text()).toContain('开启 24h 护盾')
    expect(wrapper.text()).not.toContain('关闭 24h 护盾')
  })

  it('第 140 轮：挑战模拟把 store 的服务端时钟估算传入 runChallenge（第三参）', async () => {
    const { wrapper } = mountPage(Me)
    await flushPromises()
    await wrapper.findAll('.cand .btn')[0]!.trigger('click')
    await vi.advanceTimersByTimeAsync(30)
    await flushPromises()
    const args = runChallengeMock.mock.calls[0]!
    expect(args.length).toBe(3)
    expect(typeof args[2]).toBe('number')
  })

  it('第 132 轮：大种子按字符串上报，不被 Number() 截断', async () => {
    // 引擎产出的 63-bit 种子（> 2^53）必须以字符串原样上报。
    const bigSeed = '9007199254740993' // 2^53+1，Number() 会舍成 ...992
    runChallengeMock.mockReturnValue(
      outcome({ report: { seed: bigSeed, won: true, duration_ms: 1000, hp_left_pct: 0, replay_hash: 'fff' } as any }),
    )
    mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [1] } as any)
    const { wrapper } = mountPage(Me)
    await flushPromises()
    await wrapper.findAll('.cand .btn')[0]!.trigger('click')
    await vi.advanceTimersByTimeAsync(30)
    await flushPromises()
    expect(mockApi.challengeDefense).toHaveBeenCalledWith(
      5,
      expect.objectContaining({ seed: bigSeed }), // 字符串，且是精确值
    )
  })

  it('模拟报错（outcome.error）→ 只展示战报不上报', async () => {
    runChallengeMock.mockReturnValue(
      outcome({ won: false, error: '对方护盾尚未过期' }),
    )
    const { wrapper } = mountPage(Me)
    await flushPromises()
    await wrapper.findAll('.cand .btn')[0]!.trigger('click')
    await vi.advanceTimersByTimeAsync(30)
    await flushPromises()
    expect(mockApi.challengeDefense).not.toHaveBeenCalled()
    expect(wrapper.text()).toContain('对方护盾尚未过期')
    expect(wrapper.text()).toContain('未能攻破')
  })

  it('t589：上报失败不伪造 0 战报/假 hash，给诚实错误与可重试入口', async () => {
    mockApi.challengeDefense.mockRejectedValueOnce(new Error('上报失败'))
    const { wrapper } = mountPage(Me)
    await flushPromises()
    await wrapper.findAll('.cand .btn')[0]!.trigger('click')
    await vi.advanceTimersByTimeAsync(30)
    await flushPromises()

    // 旧兜底会写 seed '0'、全零 replay_hash、0/0 击杀的假「未能攻破」战报
    expect(wrapper.text()).not.toContain('0000000000000000')
    expect(wrapper.text()).not.toContain('未能攻破')
    expect(wrapper.text()).not.toContain('0 / 0')

    const alert = wrapper.find('[role="alert"]')
    expect(alert.exists()).toBe(true)
    expect(alert.text()).toContain('上报失败')
    const retry = wrapper.find('.challenge-error-retry')
    expect(retry.exists()).toBe(true)

    // 点重试：清掉错误态，重新走 challenge 上报并展示真实战报
    await retry.trigger('click')
    await vi.advanceTimersByTimeAsync(30)
    await flushPromises()
    expect(mockApi.challengeDefense).toHaveBeenCalledTimes(2)
    expect(wrapper.find('.challenge-error-retry').exists()).toBe(false)
    expect(wrapper.text()).toContain('攻破防线')
    expect(wrapper.text()).toContain('aaaabbbb')
  })

  it('t589：已有旧战果时再挑战上报失败，旧战果与假战败都不残留', async () => {
    const { wrapper } = mountPage(Me)
    await flushPromises()
    await wrapper.findAll('.cand .btn')[0]!.trigger('click')
    await vi.advanceTimersByTimeAsync(30)
    await flushPromises()
    expect(wrapper.text()).toContain('aaaabbbb')

    mockApi.challengeDefense.mockRejectedValueOnce(new Error('二次上报超时'))
    await wrapper.findAll('.cand .btn')[0]!.trigger('click')
    await vi.advanceTimersByTimeAsync(30)
    await flushPromises()
    expect(wrapper.text()).toContain('二次上报超时')
    expect(wrapper.text()).not.toContain('aaaabbbb')
    expect(wrapper.text()).not.toContain('0000000000000000')
    expect(wrapper.text()).not.toContain('未能攻破')
  })

  it('挑战守卫：无出战技能 / 无关卡数据 / 不可挑战的候选', async () => {
    // 第 131 轮：「无出战技能」现在由**服务端**返回空槽位来模拟 ——
    // me.vue 挂载时会 loadLoadout()，把 equippedSkillIds 同步成服务端值。
    // 若服务端返回 [4]，本地就不会是空，守卫不会触发。
    mockApi.fetchLoadout.mockResolvedValue({} as any) // 空槽位 → equippedSkillIds=[]
    const { wrapper, store } = mountPage(Me, (s) => {
      s.equippedSkillIds = []
    })
    await flushPromises()
    const btn = () => wrapper.findAll('.cand .btn')[0]!

    // 无出战技能（关卡已加载）
    await btn().trigger('click')
    await vi.advanceTimersByTimeAsync(30)
    await flushPromises()
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '请先到「背包」页装备出战技能', icon: 'none' })

    // ⚠️ 第 150 轮：旧用例里「无关卡数据」（store.config 置空 → 提示
    // 「关卡数据未加载完成」）这条守卫**已不存在**：标准战场改走
    // GET /levels/:1，config 置空不再影响它。留着它就是钉一个假行为。
    // 等价的新断言是「战场一律来自端点」，已由上面那三个用例覆盖。
    store.equippedSkillIds = [1]
    await btn().trigger('click')
    await vi.advanceTimersByTimeAsync(30)
    await flushPromises()
    expect(mockApi.fetchLevel).toHaveBeenCalledTimes(1)
    expect(runChallengeMock).toHaveBeenCalled()

    // can_challenge=false → challenge_blocked 文案（按钮态由 disabled 样式承担，逻辑仍守卫）
    ;(wrapper.vm as any).challenge(defenseView({ can_challenge: false, challenge_blocked: '今天已挑战过' }))
    await flushPromises()
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '今天已挑战过', icon: 'none' })

    // challenge_blocked 缺省 → 回退"暂时无法挑战"
    ;(wrapper.vm as any).challenge(defenseView({ can_challenge: false, challenge_blocked: '' }))
    await flushPromises()
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '暂时无法挑战', icon: 'none' })
  })

  it('展示回退分支：快照缺失 / 哈希缺失 / 账号登录 / 非零 maxStage', async () => {
    mockApi.fetchDefenses.mockResolvedValue({
      mine: null,
      candidates: [defenseView({ owner_name: '', snapshot: undefined, snapshot_hash: '' })],
      attempt_limit: 3,
    } as any)
    // 预置已登录，避免 onMounted 的 login 用游客态覆盖 isGuest
    const { wrapper } = mountPage(Me, (st) => {
      st.loggedIn = true
      st.isGuest = false
      st.maxStage = 7
      st.buildRating = { total: 88 }
    })
    await flushPromises()
    // ⚠️ 原文案是「微信账号」：微信通道未接通，且 isGuest=false 现在还
    // 多了一种来源（账号口令登录）—— 说成「微信账号」是事实不对。
    expect(wrapper.text()).toContain('账号登录')
    expect(wrapper.text()).toContain('第 7 关')
    expect(wrapper.text()).toContain('88') // buildRating?.total 有值 → 走 ?? 左侧
    expect(wrapper.text()).toContain('0 技能') // snapshot?.skills?.length ?? 0
    expect(wrapper.text()).toContain('—') // 空 snapshot_hash 的占位
    expect(wrapper.text()).toContain('玩家 的防线') // owner_name 空 → 回退
  })

  it('防线响应缺 attempt_limit / mine → 均按缺省值计算', async () => {
    mockApi.fetchDefenses.mockResolvedValue({} as any)
    const { wrapper } = mountPage(Me)
    await flushPromises()
    expect(wrapper.text()).toContain('尚未设置防线') // mine 缺省 → null
  })

  it('toggleShield 在无防线时：名称回退 + 未开盾 24h / 已开盾 0h 两侧', async () => {
    mockApi.fetchDefenses.mockResolvedValue({ mine: null, candidates: [], attempt_limit: 3 } as any)
    // 两次 saveDefense 分别返回「已开启」和「已关闭」的权威 shielded_until，
    // 与真实服务端按 shield_hours 回读的语义一致（否则第二次请求不会是 0h）。
    mockApi.saveDefense
      .mockResolvedValueOnce({ defense: defenseView({ shielded_until: '2999-01-02T00:00:00Z' }) } as any)
      .mockResolvedValueOnce({ defense: defenseView({ shielded_until: undefined }) } as any)
    const { wrapper } = mountPage(Me)
    await flushPromises()
    // 第一次：myDefense null → 名称回退；shielded=false → shield_hours 24
    ;(wrapper.vm as any).toggleShield()
    await flushPromises()
    expect(mockApi.saveDefense).toHaveBeenLastCalledWith(
      expect.objectContaining({ shield_hours: 24, name: '我的防线' }),
    )
    // 第二次：上一轮成功后 shielded 已翻转为 true → shield_hours 0
    ;(wrapper.vm as any).toggleShield()
    await flushPromises()
    expect(mockApi.saveDefense).toHaveBeenLastCalledWith(
      expect.objectContaining({ shield_hours: 0 }),
    )
  })

  it('challengeLevel 走 /levels/:id 按需取标准战场，且**不回退**到 config 的关卡', async () => {
    const { wrapper } = mountPage(Me)
    await flushPromises()
    const btn = () => wrapper.findAll('.cand .btn')[0]!

    // 关卡来自 GET /levels/1，而不是 /config 里的摘要
    expect(mockApi.fetchLevel).not.toHaveBeenCalled()
    await btn().trigger('click')
    await vi.advanceTimersByTimeAsync(30)
    await flushPromises()
    expect(mockApi.fetchLevel).toHaveBeenCalledWith(1)
    expect(runChallengeMock).toHaveBeenCalledWith(
      expect.anything(),
      expect.objectContaining({ level: expect.objectContaining({ id: 1 }) }),
      expect.any(Number),
    )

    // ⚠️ 旧实现是「levelMap 未命中 → config.levels[0]」，也就是**换一个关卡**去模拟。
    // I-5 要求双方在同一张图上比构筑，所以这条回退被去掉了。
    // 这里断言它真的去调了端点，而不是悄悄拿摘要/别的关卡顶上。
    expect(mockApi.fetchLevel).toHaveBeenCalledTimes(1)
  })

  it('标准战场拉取失败 → toast 说明原因，且不发起模拟', async () => {
    mockApi.fetchLevel.mockRejectedValue(new Error('关卡数据不可用'))
    const { wrapper } = mountPage(Me)
    await flushPromises()
    await wrapper.findAll('.cand .btn')[0]!.trigger('click')
    await vi.advanceTimersByTimeAsync(30)
    await flushPromises()
    expect(runChallengeMock).not.toHaveBeenCalled()
    expect(um.mock.showToast).toHaveBeenCalledWith({
      title: '关卡数据加载失败：关卡数据不可用',
      icon: 'none',
    })
  })

  it('标准战场在本次会话内只取一次（第二次挑战复用缓存）', async () => {
    const { wrapper } = mountPage(Me)
    await flushPromises()
    const btn = () => wrapper.findAll('.cand .btn')[0]!
    await btn().trigger('click')
    await vi.advanceTimersByTimeAsync(30)
    await flushPromises()
    await btn().trigger('click')
    await vi.advanceTimersByTimeAsync(30)
    await flushPromises()
    expect(mockApi.fetchLevel).toHaveBeenCalledTimes(1)
  })

  it('上报响应缺 stolen → 窃取文案为空', async () => {
    mockApi.challengeDefense.mockResolvedValue({})
    const { wrapper } = mountPage(Me)
    await flushPromises()
    await wrapper.findAll('.cand .btn')[0]!.trigger('click')
    await vi.advanceTimersByTimeAsync(30)
    await flushPromises()
    expect(wrapper.text()).not.toContain('窃取成功')
  })

  it('onShow（已登录）→ 刷新档案与防线', async () => {
    const { wrapper } = mountPage(Me)
    await flushPromises()
    const calls = mockApi.fetchDefenses.mock.calls.length
    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()
    expect(mockApi.fetchDefenses).toHaveBeenCalledTimes(calls + 1)
    expect(mockApi.fetchWallet).toHaveBeenCalled()
  })

  // ── 昵称长度必须按 Unicode 码点计数（与服务端 utf8.RuneCountInString 对齐）────
  // 权威契约：service/player_account.go UpdateNickname 用 utf8.RuneCountInString > 64 拒绝；
  // service/service.go GuestLogin 用 len([]rune(nickname)) > 64 拒绝。两者都是「字/码点」，
  // 不是 JS 的 UTF-16 code unit。一个 emoji 是 1 个码点、却是 2 个 JS code unit。
  it('昵称 64 个 emoji（64 码点 / 128 UTF-16 单元）应可提交（服务端按 rune 放行）', async () => {
    mockApi.updateNickname.mockResolvedValue({ ok: true })
    const { wrapper } = mountPage(Me)
    await flushPromises()
    // 进入改名编辑态
    await wrapper.findAll('.link').find((n) => n.text() === '改名')!.trigger('click')
    await flushPromises()
    const emoji64 = '😀'.repeat(64) // 64 个码点，128 个 UTF-16 code unit
    // 自检夹具：确认输入确实是「64 码点但 128 code unit」的边界
    expect([...emoji64].length).toBe(64)
    expect(emoji64.length).toBe(128)
    await wrapper.find('input.nick-inp').setValue(emoji64)
    await flushPromises()
    await wrapper.findAll('.btn').find((b) => b.text().includes('保存'))!.trigger('click')
    await flushPromises()
    // 服务端会接受这 64 个字，客户端不应抢先拒绝
    expect(mockApi.updateNickname).toHaveBeenCalledWith(emoji64)
    expect(wrapper.text()).not.toContain('昵称最长 64 个字符')
  })

  it('昵称超过 64 个码点仍应被本地拒绝（长度校验没被误删）', async () => {
    const { wrapper } = mountPage(Me)
    await flushPromises()
    await wrapper.findAll('.link').find((n) => n.text() === '改名')!.trigger('click')
    await flushPromises()
    const emoji65 = '😀'.repeat(65) // 65 个码点 > 64，服务端也会拒绝
    expect([...emoji65].length).toBe(65)
    await wrapper.find('input.nick-inp').setValue(emoji65)
    await flushPromises()
    await wrapper.findAll('.btn').find((b) => b.text().includes('保存'))!.trigger('click')
    await flushPromises()
    expect(mockApi.updateNickname).not.toHaveBeenCalled()
    expect(wrapper.text()).toContain('昵称最长 64 个字符')
  })

  // ── t551：退出登录确认框的 keyup 双触发（与 t533 放弃本局同源）──────────
  it('t551 键盘退出：打开确认框的那次 Enter 不得在 keyup 时直接登出', async () => {
    // 平台弹层默认把 Enter 映射到确认按钮：keydown 打开确认框后，
    // 同一次按键的 keyup 若不被吞掉，等于「一按就退出登录」。
    mockApi.logout.mockResolvedValue({ serverNotified: true } as any)
    let pendingConfirm: ((ok: boolean) => void) | null = null
    um.mock.showModal.mockImplementation((opts: any) => {
      pendingConfirm = (ok: boolean) => opts.success?.({ confirm: ok, cancel: !ok })
    })
    const confirmOnKeyup = (e: KeyboardEvent) => {
      if (e.key === 'Enter' && pendingConfirm) {
        const fn = pendingConfirm
        pendingConfirm = null
        fn(true)
      }
    }
    document.addEventListener('keyup', confirmOnKeyup)
    try {
      const { wrapper } = mountPage(Me)
      await flushPromises()
      const logoutBtn = wrapper.findAll('button').find((b) => b.text().includes('退出登录'))!
      await logoutBtn.trigger('keydown', { key: 'Enter' })
      await flushPromises()
      expect(pendingConfirm, '确认框应已打开').not.toBeNull()
      expect(mockApi.logout).not.toHaveBeenCalled()
      // 同一次按键的 keyup 冒泡到弹层全局确认（真实浏览器行为）
      document.body.dispatchEvent(new KeyboardEvent('keyup', { key: 'Enter', bubbles: true }))
      await flushPromises()
      expect(mockApi.logout, '同一次按键的 keyup 不得直接登出').not.toHaveBeenCalled()
      expect(pendingConfirm, '确认框应保持打开，等待用户再次确认').not.toBeNull()
      // 用户再次按 Enter：这次才是真正的确认
      document.body.dispatchEvent(new KeyboardEvent('keyup', { key: 'Enter', bubbles: true }))
      await flushPromises()
      expect(mockApi.logout).toHaveBeenCalledTimes(1)
    } finally {
      document.removeEventListener('keyup', confirmOnKeyup)
    }
  })

  // ── t618：记录/星级加载失败不得伪装「还没有任何记录」或 0 星 ──────────
  it('t618 记录加载失败：上屏 role=alert 错误与重试，不显示假「还没有任何记录」；重试成功后恢复真空气态', async () => {
    mockApi.myChallengeHistory.mockRejectedValue(new Error('网络 503'))
    const { wrapper } = mountPage(Me)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()

    const alert = wrapper.find('[role="alert"].records-load-error')
    expect(alert.exists(), '记录失败必须有可见 role=alert 错误卡').toBe(true)
    expect(alert.text()).toContain('记录加载失败')
    expect(alert.text()).toContain('网络 503')
    expect(wrapper.text()).not.toContain('还没有任何记录')

    const retry = alert.find('.records-load-error-retry')
    expect(retry.exists()).toBe(true)
    // 在途重入守卫：连续两次点击只发一次请求
    const calls = mockApi.myChallengeHistory.mock.calls.length
    let finishRetry!: () => void
    mockApi.myChallengeHistory.mockImplementationOnce(
      () => new Promise((resolve) => { finishRetry = () => resolve({ items: [] }) })
    )
    await retry.trigger('click')
    await retry.trigger('click')
    expect(mockApi.myChallengeHistory).toHaveBeenCalledTimes(calls + 1) // 两次点击只发一次重试
    finishRetry()
    await flushPromises()
    expect(wrapper.find('[role="alert"].records-load-error').exists()).toBe(false)
    // 重试成功后确实无数据，才显示真空气态
    ;(wrapper.vm as any).meTab = 'records'
    await flushPromises()
    expect(wrapper.text()).toContain('还没有任何记录')
  })

  it('t618 累计星级加载失败：不显示假 0 星与 0% 环，给错误与重试；成功后读数恢复', async () => {
    mockApi.fetchMyStars.mockRejectedValue(new Error('星级服务 502'))
    const { wrapper } = mountPage(Me)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()

    const alert = wrapper.find('[role="alert"].records-load-error')
    expect(alert.exists()).toBe(true)
    expect(alert.text()).toContain('累计星级加载失败')
    expect(alert.text()).toContain('星级服务 502')
    expect(wrapper.text()).not.toContain('累计 0/')
    expect(wrapper.text()).not.toContain('累计星级 0 /')
    expect(wrapper.find('.star-ring').exists(), '失败时不得渲染 0% 进度环').toBe(false)

    mockApi.fetchMyStars.mockResolvedValue({ stars: { 1: 2 } } as any)
    await alert.find('.records-load-error-retry').trigger('click')
    await flushPromises()
    expect(wrapper.find('[role="alert"].records-load-error').exists()).toBe(false)
    expect(wrapper.text()).toContain('累计星级 2 / 3（67%）')
    expect(wrapper.find('.star-ring').exists()).toBe(true)
  })
})
