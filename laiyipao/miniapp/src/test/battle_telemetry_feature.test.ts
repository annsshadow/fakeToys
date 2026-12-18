// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 战斗页埋点接线测试（t421）。
 *
 * 与 battle.test.ts 同款 mock 边界，但用 vi.hoisted 的 track spy 捕获 @/utils/telemetry.track，
 * 这样 vi.resetModules() 重新加载 battle.vue 后 spy 仍是同一实例，能跨模块重载断言。
 *
 * 可证伪判据：
 *  - 开局成功 → battle_start 一次，props 只含 level_id（token_id 会被客户端禁用词剥掉，接线不得依赖它）
 *  - 结算成功 → battle_end 一次，result 用服务端权威 win/lose
 *  - 放弃成功 → battle_abandon 一次，reason='user'，且不发 battle_end
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import * as api from '@/api/client'
import { installUniMock } from './uni-mock'
import { triggerUniHook } from './uni-app-stub'
import { mountPage } from './page'
import { makeConfig, makeLevel } from './fixtures'
import { __resetSfxForTest } from '@/audio/sfx'

// hoisted：跨 vi.resetModules() 稳定，battle.vue 每次重新 import telemetry 拿到的都是这个 spy。
const trackState = vi.hoisted(() => {
  const calls: Array<{ name: string; props: Record<string, unknown> }> = []
  const track = (name: string, props: Record<string, unknown>) => {
    calls.push({ name, props })
  }
  return { calls, track }
})

vi.mock('@/utils/telemetry', () => ({
  track: trackState.track,
}))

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
  startBattle: vi.fn(),
  settleBattle: vi.fn(),
  abandonBattle: vi.fn(),
  myBattleHistory: vi.fn(),
  myBattleDetail: vi.fn(),
}))

const TICK = 50

class FakeEngine {
  static instances: FakeEngine[] = []
  phase = 'running'
  stepCount = 0
  cardAtStep = 1
  winAtStep = 2
  endPhase: 'won' | 'lost' = 'won'
  baseHp = 800n
  baseHpMax = 1000n
  waveIndex = 0
  kills = 1
  leaked = 2
  reactionsCount = 3
  cardPicks: number[] = []
  score = 100
  elapsedMs = 0
  cfg = { level: { wave_count: 3 } }
  deck = {
    hand: [
      { id: 'c1', name: '燃烧弹', kind: 'skill', rarity: 'rare', descr: 'd1', element: 'fire' },
      { id: 'c2', name: '铁壁', kind: 'attribute', rarity: 'common', descr: 'd2', element: '' },
      { id: 'c3', name: '毒雾', kind: 'mechanic', rarity: 'epic', descr: 'd3', element: 'ice' },
    ],
    discardsLeft: 2,
  }
  taken: string[] = []
  discarded: string[] = []
  skipped = 0
  events: unknown[] = []
  settleToken = 0
  timeline: Array<{ wave: number; enemy_uid: number; reaction: string; damage: number }> = []
  truncatedFlag = false
  reactionTimeline() { return this.timeline as any }
  reactionTimelineTruncated() { return this.truncatedFlag }
  constructor(options: any) {
    this.options = options
    FakeEngine.instances.push(this)
  }
  options: any
  start() {}
  step() {
    this.stepCount++
    if (this.stepCount >= this.cardAtStep && this.phase === 'running') this.phase = 'card_select'
    if (this.stepCount >= this.winAtStep) this.phase = this.endPhase
    return this.events as any[]
  }
  takeCard(id: string) { this.taken.push(id) }
  discardCard(id: string) { this.discarded.push(id) }
  skipCards() { this.skipped++ }
  settleInput(tokenId: number) {
    this.settleToken = tokenId
    return { kills: 1, leaked: 2, reactions: 3, replay_hash: 'replayhash' }
  }
  replayHash() { return 'fallbackhash' }
}

class FakeRenderer {
  static instances: FakeRenderer[] = []
  canvas: any
  engine: any
  loop: ((dt: number) => void) | null = null
  viewport: [number, number] | null = null
  started = false
  stopped = false
  speed = 1
  paused = false
  constructor(canvas: any, engine: any) {
    this.canvas = canvas
    this.engine = engine
    FakeRenderer.instances.push(this)
  }
  setViewport(w: number, h: number) { this.viewport = [w, h] }
  setSpeed(mult: number) { this.speed = mult }
  start(cb: (dt: number) => void) { this.started = true; this.loop = cb }
  stop() { this.stopped = true; this.paused = false }
  pause() { this.paused = true }
  resume() { this.paused = false }
  handleEvents(_events: unknown[]) {}
}

vi.mock('@/game/engine', () => ({ BattleEngine: FakeEngine, TICK_MS: TICK }))
vi.mock('@/audio/battle-sfx', () => ({ playBattleEvents: vi.fn() }))
vi.mock('@/game/replay', () => ({ equippedFromSnapshot: vi.fn() }))
vi.mock('@/render/canvas', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/render/canvas')>()
  return { ...actual, BattleRenderer: FakeRenderer }
})

const mockApi = vi.mocked(api, true)
const replayModule = await import('@/game/replay')
const equippedFromSnapshotMock = vi.mocked(replayModule.equippedFromSnapshot)

let um: ReturnType<typeof installUniMock>

const EQUIPPED = [
  {
    skillId: 1, name: '燃烧弹', element: 'fire', kind: 'active' as const,
    heatCost: 20n, cooldownMs: 800, pierce: 0, aoeRadius: 60, baseDamage: 100n,
    applyElement: 'fire', applyStacks: 1n, projectileSpeed: 60000, chain: 0, slot: 0,
    cooldownRemaining: 0,
  },
]

const startBattleResp = {
  token_id: 77,
  seed: '12345',
  level: makeLevel(),
  build: { skills: [{ skillId: 1, slot: 0 }], active_slots: 5 },
}

function mockQueryNode(node: any) {
  um.mock.createSelectorQuery.mockImplementation(() => {
    const q: any = {}
    q.in = () => q
    q.select = () => q
    q.fields = (_opts: unknown, cb: (res: any) => void) => {
      cb(node ? { node, width: 375, height: 667 } : null)
      return q
    }
    q.exec = () => {}
    return q
  })
}

async function loadPage() {
  vi.resetModules()
  return (await import('../pages/battle/battle.vue')).default
}

beforeEach(() => {
  um = installUniMock()
  ;(um.mock as any).redirectTo = vi.fn()
  __resetSfxForTest()
  FakeEngine.instances.length = 0
  FakeRenderer.instances.length = 0
  trackState.calls.length = 0
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  })
  mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: makeConfig(), serverTimeMs: 0 })
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 30, keys: 4, tokens: {} })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.startBattle.mockResolvedValue(startBattleResp as any)
  mockApi.abandonBattle.mockResolvedValue({ refunded_energy: 6, abandoned: true } as any)
  mockApi.myBattleHistory.mockResolvedValue({ items: [], next_cursor: 0 } as any)
  mockApi.myBattleDetail.mockResolvedValue({} as any)
  mockApi.settleBattle.mockResolvedValue({
    win: true, stars: 3, score: 555,
    loot: { coin: 10, gem: 20, keys: 2, energy: 3, other: 9 },
    clamped: true, clamp_note: '服务端已裁剪', new_max_stage: 4,
  } as any)
  equippedFromSnapshotMock.mockReturnValue(EQUIPPED as any)
  mockQueryNode({ getContext: () => ({}) })
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

async function setupDone(wrapper: any) {
  triggerUniHook(wrapper.vm, 'onLoad', { level: '3' })
  await flushPromises()
}

describe('battle.vue 战斗埋点接线（t421）', () => {
  it('开局成功触发 battle_start 一次，props 只含 level_id', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)

    expect(mockApi.startBattle).toHaveBeenCalledWith(3)
    const starts = trackState.calls.filter((c) => c.name === 'battle_start')
    expect(starts).toHaveLength(1)
    expect(starts[0]!.props).toEqual({ level_id: '3' })
    // 恢复快照路径不该重复上报：本用例只有一次开局。
  })

  it('结算成功触发 battle_end 一次，result 用服务端权威 win', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    eng.winAtStep = 1
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()

    expect(mockApi.settleBattle).toHaveBeenCalledTimes(1)
    const ends = trackState.calls.filter((c) => c.name === 'battle_end')
    expect(ends).toHaveLength(1)
    expect(ends[0]!.props).toEqual({ level_id: '3', result: 'win' })
    // 一局一次 battle_start + 一次 battle_end
    expect(trackState.calls.filter((c) => c.name === 'battle_start')).toHaveLength(1)
  })

  it('服务端判负触发 battle_end result=lose', async () => {
    mockApi.settleBattle.mockResolvedValueOnce({
      win: false, stars: 0, score: 0,
      loot: { coin: 0, gem: 0, keys: 0, energy: 0, other: 0 },
      clamped: false, clamp_note: '', new_max_stage: 0,
    } as any)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    eng.winAtStep = 1
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()

    const ends = trackState.calls.filter((c) => c.name === 'battle_end')
    expect(ends).toHaveLength(1)
    expect(ends[0]!.props).toEqual({ level_id: '3', result: 'lose' })
  })

  it('放弃成功触发 battle_abandon 一次，不触发 battle_end', async () => {
    um.mock.showModal.mockImplementation((opts: any) => opts.success?.({ confirm: true }))
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    // 别让它自己结算
    FakeEngine.instances[0]!.winAtStep = Number.POSITIVE_INFINITY
    const abandonBtn = wrapper.find('.abandon-btn')
    expect(abandonBtn.exists(), '必须能找到放弃按钮').toBe(true)
    await abandonBtn!.trigger('click')
    await flushPromises()

    expect(mockApi.abandonBattle).toHaveBeenCalledWith(77)
    expect(trackState.calls.filter((c) => c.name === 'battle_abandon')).toHaveLength(1)
    expect(trackState.calls.find((c) => c.name === 'battle_abandon')!.props).toEqual({ reason: 'user' })
    expect(trackState.calls.filter((c) => c.name === 'battle_end')).toHaveLength(0)
  })
})
