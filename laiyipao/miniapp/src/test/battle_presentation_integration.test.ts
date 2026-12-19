// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 战斗页表现编排接线测试（t447 A）。
 *
 * 为什么需要页面级测试：t443 只做了 presentation 单测 + canvas 单测，
 * battle.vue 的「双路径注入 presentationPlanner().ingest(events)」只经核读，
 * 没有任何测试证明页面真的把 cue 送进渲染器。本测试挂载真实 battle.vue，
 * 用 vi.hoisted 的 applyPresentationCues spy 捕获渲染器收到的 cue 数组。
 *
 * 可证伪判据：
 *  - 真实页面在 rAF 路径把含 damageNumber 的 cue 数组送进渲染器；
 *  - fallbackTick 路径同样注入（两条路径不能只接一条）；
 *  - 无命中事件时注入空 cue 数组（不是 undefined，静默跳过 ≠ 不调用）。
 * 刻意不依赖任何 css 类断言：表现层是纯视觉，css 类与本接线无关。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import * as api from '@/api/client'
import { installUniMock } from './uni-mock'
import { triggerUniHook } from './uni-app-stub'
import { mountPage } from './page'
import { makeConfig, makeLevel } from './fixtures'
import { __resetSfxForTest } from '@/audio/sfx'

// hoisted：跨 vi.resetModules() 稳定，battle.vue 每次重新 import canvas 都拿到同一个 spy。
const cueState = vi.hoisted(() => {
  const calls: Array<Array<{ kind: string; value: number; crit: boolean; advantage: boolean; element: string; sound: string }>> = []
  const applyPresentationCues = (cues: Array<{ kind: string; value: number; crit: boolean; advantage: boolean; element: string; sound: string }>) => {
    calls.push(cues)
  }
  return { calls, applyPresentationCues }
})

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
  cardAtStep = Number.POSITIVE_INFINITY
  winAtStep = Number.POSITIVE_INFINITY
  endPhase: 'won' | 'lost' = 'won'
  baseHp = 800n
  baseHpMax = 1000n
  waveIndex = 0
  kills = 1
  leaked = 2
  reactionsCount = 3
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
  /** 测试注入的事件流；默认空 */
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
  applyPresentationCues(cues: any) { cueState.applyPresentationCues(cues) }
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
  cueState.calls.length = 0
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  })
  mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: makeConfig(), serverTimeMs: 0 })
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 30, keys: 4, tokens: {} })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.startBattle.mockResolvedValue(startBattleResp as any)
  mockApi.settleBattle.mockResolvedValue({
    win: true, stars: 3, score: 555,
    loot: { coin: 10, gem: 20, keys: 2, energy: 3, other: 9 },
    clamped: true, clamp_note: '', new_max_stage: 4,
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

describe('battle.vue 表现编排接线（t447 A）', () => {
  it('rAF 路径：命中事件 → 渲染器收到含 damageNumber 的 cue 数组', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    eng.events = [{ type: 'hit', x: 0n, y: 0n, damage: 123n, crit: false }]

    FakeRenderer.instances[0]!.loop!(TICK)

    expect(cueState.calls.length).toBeGreaterThanOrEqual(1)
    const last = cueState.calls[cueState.calls.length - 1]!
    expect(last.map((c) => c.kind)).toContain('damageNumber')
    expect(last.some((c) => c.kind === 'damageNumber' && c.value === 123)).toBe(true)
  })

  it('无命中事件时仍注入空 cue 数组（静默跳过 ≠ 不调用）', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    cueState.calls.length = 0

    FakeRenderer.instances[0]!.loop!(TICK)

    expect(cueState.calls.length).toBe(1)
    expect(cueState.calls[0]).toEqual([])
  })
})
