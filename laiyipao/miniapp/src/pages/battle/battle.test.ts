// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 战斗页（battle.vue）组件测试 —— 只测页面自身逻辑。
 *
 * mock 边界：
 *  - @/game/engine → FakeEngine（战斗内核由 game/ 的专项测试覆盖）
 *  - @/game/replay → equippedFromSnapshot（构造拼装已由 replay 侧测试覆盖）
 *  - @/render/canvas → FakeRenderer（渲染层由 canvas.test.ts 覆盖）
 *
 * 页面自身要验证的关键行为：
 *  - 必须等登录完成再申请开局凭证（否则可能带上一个账号的 token）
 *  - 技能槽位以服务端 build 为准（equippedFromSnapshot，绝不本地拼）
 *  - canvas 获取：H5 的 <uni-canvas> 没有 getContext，必须向下找真实 canvas
 *  - 拿不到 canvas → 定时器降级，战斗逻辑照常推进
 *  - 结算的幂等（settled 单飞）与失败兜底
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { flushPromises } from '@vue/test-utils'
import * as api from '@/api/client'
import { installUniMock } from '../../test/uni-mock'
import { triggerUniHook } from '../../test/uni-app-stub'
import { mountPage } from '../../test/page'
import { makeConfig, makeLevel } from '../../test/fixtures'
import { __resetSfxForTest } from '@/audio/sfx'
import { energyGateFeedback } from '@/pages/stage/energyGateFeed'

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
  startBattle: vi.fn(),
  settleBattle: vi.fn(),
  abandonBattle: vi.fn(),
  myBattleHistory: vi.fn(),
  myBattleDetail: vi.fn(),
}))

const TICK = 50

class FakeEngine {
  static instances: FakeEngine[] = []
  /** t311：下一次构造抛错（模拟引擎初始化异常路径），用完自动复位 */
  static throwOnConstruct = false
  options: any
  phase = 'running'
  stepCount = 0
  /** 第 N 次 step 进入选牌（模拟真实引擎波次结束发牌） */
  cardAtStep = 1
  /** 第 N 次 step 转 won（驱动结算流程）；Infinity 表示不结束 */
  winAtStep = 2
  /** 终局相位：默认 won，可切 lost 驱动"防线失守"展示分支 */
  endPhase: 'won' | 'lost' = 'won'
  baseHp = 800n
  baseHpMax = 1000n
  waveIndex = 0
  kills = 1
  leaked = 2
  reactionsCount = 3
  /** R9 选卡反馈：权威 card_picks（由引擎公开数组透传） */
  cardPicks: number[] = []
  score = 100
  elapsedMs = 0
  cfg: {
    level: {
      wave_count: number
      star_targets?: number[]
      waves?: Array<{ wave_index: number; spawns: Array<{ enemy_id: number; count: number; interval: number; delay: number }> }>
    }
  } = { level: { wave_count: 3 } }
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
  /** step() 返回的事件（音效接线的判据：页面必须把它们交给 playBattleEvents） */
  events: unknown[] = []
  settleToken = 0
  /** R28 归因：只读 timeline 旁路（测试按步设置，模拟引擎 engine.reactionTimeline()） */
  timeline: Array<{ wave: number; enemy_uid: number; reaction: string; damage: number }> = []
  truncatedFlag = false
  reactionTimeline() { return this.timeline as any }
  reactionTimelineTruncated() { return this.truncatedFlag }

  constructor(options: any) {
    if (FakeEngine.throwOnConstruct) {
      FakeEngine.throwOnConstruct = false
      throw new Error('引擎初始化失败')
    }
    this.options = options
    FakeEngine.instances.push(this)
  }
  start() {}
  step() {
    this.stepCount++
    // 与真实引擎一致：phase 在 step() 内部以原始对象身份被改写
    if (this.stepCount >= this.cardAtStep && this.phase === 'running') {
      this.phase = 'card_select'
    }
    if (this.stepCount >= this.winAtStep) this.phase = this.endPhase
    return this.events as any[]
  }
  takeCard(id: string) {
    this.taken.push(id)
  }
  discardCard(id: string) {
    this.discarded.push(id)
  }
  skipCards() {
    this.skipped++
  }
  settleInput(tokenId: number) {
    this.settleToken = tokenId
    return { kills: 1, leaked: 2, reactions: 3, replay_hash: 'replayhash' }
  }
  replayHash() {
    return 'fallbackhash'
  }
}

class FakeRenderer {
  static instances: FakeRenderer[] = []
  canvas: any
  engine: any
  loop: ((dt: number) => void) | null = null
  viewport: [number, number] | null = null
  started = false
  stopped = false
  /** 当前倍速（真实渲染器会按它重建逻辑时钟） */
  speed = 1
  /** 暂停态（2026-10-23）。真实渲染器会停掉两条时钟，替身只记状态。 */
  paused = false
  constructor(canvas: any, engine: any) {
    this.canvas = canvas
    this.engine = engine
    FakeRenderer.instances.push(this)
  }
  setViewport(w: number, h: number) {
    this.viewport = [w, h]
  }
  setSpeed(mult: number) {
    this.speed = mult
  }
  start(cb: (dt: number) => void) {
    this.started = true
    this.loop = cb
  }
  stop() {
    this.stopped = true
    this.paused = false
  }
  pause() {
    this.paused = true
  }
  resume() {
    this.paused = false
  }
  /** 真实渲染器有此方法（onShow 对账用）；替身补齐以覆盖该分支。 */
  isPaused() {
    return this.paused
  }
  handleEvents(_events: unknown[]) {}
}

vi.mock('@/game/engine', () => ({ BattleEngine: FakeEngine, TICK_MS: TICK }))
// 音效映射本身由 audio/battle-sfx.test.ts 覆盖；这里只守「页面有没有接线」。
vi.mock('@/audio/battle-sfx', () => ({ playBattleEvents: vi.fn() }))
vi.mock('@/game/replay', () => ({ equippedFromSnapshot: vi.fn() }))
// 渲染层只替掉 BattleRenderer（渲染细节由 canvas.test.ts 覆盖），
// 倍速换算（BATTLE_SPEED_STEPS / normalizeSpeed / logicIntervalMs）**用真货** ——
// 在这里再抄一份公式，等于让「页面按 6.25ms 建时钟」变成自证，
// 真实换算写错了也测不出来。
vi.mock('@/render/canvas', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/render/canvas')>()
  return { ...actual, BattleRenderer: FakeRenderer }
})

const mockApi = vi.mocked(api, true)
const battleSfxModule = await import('@/audio/battle-sfx')
const playBattleEventsMock = vi.mocked(battleSfxModule.playBattleEvents)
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

/** fields 回调收到的 node（页面会就地设置 width/height，供 dpr 断言） */
let lastNode: any = null

/**
 * createSelectorQuery 链式 mock，按真实平台形状搭：
 * SelectorQuery 只有 in()/select()/exec()，fields()/boundingClientRect() 在 select() 返回的 NodesRef 上。
 * （旧 mock 把 fields 直接挂在 query 上，掩盖了「在 SelectorQuery 上校验 fields」的真机回归。）
 */
function mockQueryChain(opts: {
  node?: any
  size?: { width?: number; height?: number }
  onFields?: (cb: (res: any) => void) => void
  boundingRect?: Record<string, any>
}) {
  um.mock.createSelectorQuery.mockImplementation(() => {
    const query: any = {
      in: () => query,
      select: (selector: string) => ({
        fields: (_o: unknown, cb: (res: any) => void) => {
          if (opts.onFields) opts.onFields(cb)
          else cb(opts.node ? { node: opts.node, ...(opts.size || {}) } : null)
          return query
        },
        boundingClientRect: (cb: (res: any) => void) => {
          cb(opts.boundingRect?.[selector] ?? null)
          return query
        },
      }),
      exec: () => {},
    }
    return query
  })
}

/** createSelectorQuery 链式 mock：fields 回调给 node（或 null），尺寸由页面 syncCanvasSize 决定 */
function mockQueryNode(node: any) {
  lastNode = node
  mockQueryChain({ node })
}

/** 每个用例动态导入页面：battle.vue 的 settled 是模块级状态，必须隔离 */
async function loadPage() {
  vi.resetModules()
  return (await import('./battle.vue')).default
}

beforeEach(() => {
  // T601：只接管定时器，不接管 setImmediate（flushPromises 依赖它）与 Date。
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval'] })
  um = installUniMock()
  ;(um.mock as any).redirectTo = vi.fn()
  __resetSfxForTest() // 音效解锁态是模块级单例
  FakeEngine.instances.length = 0
  FakeEngine.throwOnConstruct = false
  FakeRenderer.instances.length = 0
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a',
    refresh_token: 'r',
    expires_at: '',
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
    win: true,
    stars: 3,
    score: 555,
    loot: { coin: 10, gem: 20, keys: 2, energy: 3, other: 9 },
    clamped: true,
    clamp_note: '服务端已裁剪',
    new_max_stage: 4,
  } as any)
  equippedFromSnapshotMock.mockReturnValue(EQUIPPED as any)
  mockQueryNode({ getContext: () => ({}) })
})

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

async function setupDone(wrapper: any) {
  triggerUniHook(wrapper.vm, 'onLoad', { level: '3' })
  await flushPromises()
}

/** t361：焦点归属测试需把挂载根节点放进 document.body，否则 jsdom 的 focus() 不生效。 */
function attachForFocus(wrapper: any): () => void {
  const root = wrapper.element as HTMLElement
  document.body.appendChild(root)
  return () => {
    wrapper.unmount()
    root.remove()
  }
}

describe('battle.vue 战斗页', () => {
  it('开局成功：先登录再申请凭证，引擎参数全部来自服务端，渲染器走帧循环', async () => {
    const Battle = await loadPage()
    const { wrapper, store } = mountPage(Battle)
    await setupDone(wrapper)

    expect(mockApi.guestLogin).toHaveBeenCalled()
    expect(mockApi.startBattle).toHaveBeenCalledWith(3)
    // 槽位以服务端 build 为准（equippedFromSnapshot，绝不本地拼）
    expect(equippedFromSnapshotMock).toHaveBeenCalledWith(startBattleResp.build, store.skillMap)
    expect(store.equippedSkillIds).toEqual([1])

    const eng = FakeEngine.instances[0]!
    expect(eng.options.seed).toBe(12345n) // 字符串 seed → BigInt
    expect(eng.options.level).toBe(startBattleResp.level)
    expect(eng.options.activeSlots).toBe(5)
    expect(eng.options.attacker).toBeDefined()
    // 第 133 轮：分数规则必须由 battle.vue 从服务端 config 传入（不再是引擎缺省）。
    // 若接线退化（不再传 scoreRules），这里是 undefined → 红。
    expect(eng.options.scoreRules).toBeDefined()

    const renderer = FakeRenderer.instances[0]!
    expect(renderer.started).toBe(true)
    // jsdom 量不到舞台，走 fallbackStageBox：667 - min(240, 36vh) - 8 = 419
    expect(renderer.viewport).toEqual([375, 419]) // 视口用 CSS 像素
    // canvas 按 dpr 放大（pixelRatio 2 × 375）
    expect(lastNode.width).toBe(750)
    expect(lastNode.height).toBe(838)
    expect(wrapper.text()).toContain('波次 1 / 3')
    expect(wrapper.text()).toContain('800 / 1000')
  })

  it('H5 的 uni-canvas 包装元素：无 getContext 时向下找真实 canvas', async () => {
    const inner = { getContext: () => ({}) }
    mockQueryNode({ querySelector: (sel: string) => (sel === 'canvas' ? inner : null) })
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    expect(FakeRenderer.instances.length).toBe(1)
  })

  it('SelectorQuery 只有 select()（真实 H5 形状）：不得因缺少 fields 而退回无渲染模式', async () => {
    const node: any = { getContext: () => ({}) }
    mockQueryChain({ node })
    const query = um.mock.createSelectorQuery()
    // 真实 uni-h5：SelectorQuery 没有 fields/boundingClientRect，它们属于 select() 返回的 NodesRef。
    expect(typeof (query as any).select).toBe('function')
    expect((query as any).fields).toBeUndefined()
    expect((query as any).boundingClientRect).toBeUndefined()

    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    expect(FakeRenderer.instances.length).toBe(1)
    expect(wrapper.text()).not.toContain('画布暂不可用')
  })

  it('第 137 轮：onUnload 之后 getCanvas 才 resolve，渲染器不在已卸载页面启动（防泄漏）', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)

    // 可控的 canvas 查询：fields 回调先挂起，直到测试手动 resolve。
    let resolveNode: (res: any) => void = () => {}
    mockQueryChain({ onFields: (cb) => { resolveNode = cb } })

    // 触发 onLoad → setup() 跑过 login/startBattle，停在 await getCanvas()
    triggerUniHook(wrapper.vm, 'onLoad', { level: '3' })
    await flushPromises()
    expect(FakeEngine.instances.length).toBe(1) // 引擎已建（在 getCanvas 之前）

    // getCanvas 仍挂起时退出页面（onUnload 时 renderer 还是 null，无从可停）
    triggerUniHook(wrapper.vm, 'onUnload')
    await flushPromises()

    // 此刻才让 getCanvas resolve（模拟「晚到的 canvas 节点」）
    resolveNode({ node: { getContext: () => ({}) }, width: 375, height: 667 })
    await flushPromises()

    // 修前：getCanvas 完成后会 new BattleRenderer + r.start() → 已卸载页面上泄漏。
    // 修后：pageUnloaded=true → setup 直接 return，渲染器绝不创建。
    expect(FakeRenderer.instances.length).toBe(0)
  })

  it('未装备任何技能 → 提示去背包配置，不建引擎', async () => {
    equippedFromSnapshotMock.mockReturnValue([] as any)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    expect(wrapper.text()).toContain('未装备任何技能')
    expect(FakeEngine.instances.length).toBe(0)
    // 引擎未建立 → HUD 占位文案（engine 为 null 的计算属性分支）
    expect(wrapper.text()).toContain('波次 —')
    expect(wrapper.text()).toContain('—')
    expect(wrapper.text()).toContain('击杀 0')
  })

  it('startBattle 失败 → startError 展示；登录失败同理', async () => {
    mockApi.startBattle.mockRejectedValue(new Error('体力不足'))
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    expect(wrapper.text()).toContain('无法开始战斗')
    expect(wrapper.text()).toContain('体力不足')

    // 登录失败：startError 取 loginError
    mockApi.startBattle.mockClear()
    mockApi.guestLogin.mockRejectedValue(new Error('登录失败'))
    const Battle2 = await loadPage()
    const { wrapper: w2 } = mountPage(Battle2)
    triggerUniHook(w2.vm, 'onLoad', { level: '3' })
    await flushPromises()
    expect(w2.text()).toContain('登录失败')
  })

  it('M2 启动失败给重试：点击后重新申请开局，而不是只能退出', async () => {
    mockApi.startBattle.mockRejectedValueOnce(new Error('体力不足'))
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    expect(wrapper.text()).toContain('无法开始战斗')
    const before = mockApi.startBattle.mock.calls.length
    mockApi.startBattle.mockResolvedValueOnce(startBattleResp as any)
    const retry = wrapper.findAll('.btn').find((b: any) => b.text().includes('重试'))
    expect(retry, '启动失败弹层必须有「重试」按钮').toBeTruthy()
    await retry!.trigger('click')
    await flushPromises()
    expect(mockApi.startBattle.mock.calls.length).toBe(before + 1)
    wrapper.unmount()
  })

  it('拿不到 canvas → 定时器降级推进，won 后自动结算并清理', async () => {
    mockQueryNode(null)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    // 没有 canvas 时战斗逻辑照跑，只是没有渲染层
    expect(FakeRenderer.instances.length).toBe(0)

    // 定时器推进 → 引擎 won → settle
    await vi.advanceTimersByTimeAsync(TICK * 5)
    await flushPromises()
    expect(mockApi.settleBattle).toHaveBeenCalledTimes(1)
    expect(wrapper.text()).toContain('通关')
    expect(FakeRenderer.instances.length).toBe(0)

    // onUnload：停渲染器、清定时器（不再继续 step）
    const eng = FakeEngine.instances[0]!
    triggerUniHook(wrapper.vm, 'onUnload')
    const steps = eng.stepCount
    await vi.advanceTimersByTimeAsync(TICK * 3)
    expect(eng.stepCount).toBe(steps)
  })

  it('R10 §1I.2：结算卡只在两次真实结算时给差值，缺历史显示诚实空态', async () => {
    mockQueryNode(null)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    await vi.advanceTimersByTimeAsync(TICK * 5)
    await flushPromises()
    expect(wrapper.text()).toContain('AI · 养成前后（同一关可信差值）')
    expect(wrapper.text()).toContain('还缺养成前那局战报，先打一局同关')
    expect(wrapper.text()).not.toContain('提升 +')
  })
  it('帧循环驱动 won → 结算成功：结果卡、奖励、new_max_stage、停帧', async () => {
    const Battle = await loadPage()
    const { wrapper, store } = mountPage(Battle)
    await setupDone(wrapper)

    const eng = FakeEngine.instances[0]!
    const renderer = FakeRenderer.instances[0]!
    renderer.loop!(TICK)
    renderer.loop!(TICK) // 第 2 步 won → settle
    await flushPromises()

    expect(eng.settleToken).toBe(77) // tokenId 传给结算
    expect(mockApi.settleBattle).toHaveBeenCalledTimes(1)
    expect(renderer.stopped).toBe(true)
    expect(store.maxStage).toBe(4) // new_max_stage
    expect(wrapper.text()).toContain('通关')
    expect(wrapper.text()).toContain('服务端已裁剪')
    expect(wrapper.text()).toContain('金币 +10')
    expect(wrapper.text()).toContain('钻石 +20')
    expect(wrapper.text()).toContain('钥匙 +2')
    expect(wrapper.text()).toContain('体力 +3')
    expect(wrapper.text()).toContain('other +9') // 未知货币键 → 原文
    expect(wrapper.text()).toContain('replayhash')

    // settled 单飞：再次 won 不重复结算
    renderer.loop!(TICK)
    await flushPromises()
    expect(mockApi.settleBattle).toHaveBeenCalledTimes(1)

    // 返回关卡按钮（t553：栈里确有上一页时仍走 navigateBack）
    vi.stubGlobal('getCurrentPages', vi.fn(() => [{}, {}]))
    await wrapper.findAll('.btn').find((b: any) => b.text().includes('返回关卡'))!.trigger('click')
    expect(um.mock.navigateBack).toHaveBeenCalledTimes(1)
  })

  it('t535 ③ 结算星级入场动画：stars-big 按星级挂 rating-gain-N，逐星错峰入场', async () => {
    mockQueryNode(null)
    mockApi.settleBattle.mockResolvedValue({ win: true, stars: 3, score: 555, loot: {}, new_max_stage: 0 } as any)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    await vi.advanceTimersByTimeAsync(TICK * 5)
    await flushPromises()

    expect(mockApi.settleBattle).toHaveBeenCalledTimes(1)
    const stars = wrapper.find('.stars-big')
    expect(stars.exists()).toBe(true)
    expect(stars.classes()).toContain('rating-gain-3') // 三星才有最高一档节奏
    const starEls = wrapper.findAll('.star-big')
    expect(starEls.length).toBe(3)
    const styleOf = (i: number) => starEls[i]!.attributes('style') ?? ''
    expect(styleOf(0)).toMatch(/animation-delay:\s*0ms/)
    expect(styleOf(1)).toMatch(/animation-delay:\s*70ms/)
    expect(styleOf(2)).toMatch(/animation-delay:\s*140ms/)
  })

  it('t535 ③ 系统开了 reduced-motion：结算星级不出动画（rating-static + 零延迟）', async () => {
    mockQueryNode(null)
    // uni 的 storage 值是字符串；页面只认严格 true，这里按真实调用形态喂进去。
    um.mock.setStorageSync('lyp_reduced_motion', true as any)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    await vi.advanceTimersByTimeAsync(TICK * 5)
    await flushPromises()

    const stars = wrapper.find('.stars-big')
    expect(stars.exists()).toBe(true)
    expect(stars.classes()).toContain('rating-static')
    expect(stars.classes()).not.toContain('rating-gain-3')
    for (const el of wrapper.findAll('.star-big')) {
      expect(el.attributes('style') ?? '').toMatch(/animation-delay:\s*0ms/)
    }
  })

  it('结算接口失败 + 战斗失败 → 兜底战报（防线失守 + 错误信息 + 本地哈希）', async () => {
    mockApi.settleBattle.mockRejectedValue(new Error('结算失败'))
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    FakeEngine.instances[0]!.endPhase = 'lost' // 防线被攻破
    FakeRenderer.instances[0]!.loop!(TICK)
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()
    expect(wrapper.text()).toContain('防线失守') // win = eng.phase === 'won' → false
    expect(wrapper.text()).toContain('结算失败')
    expect(wrapper.text()).toContain('fallbackhash')
  })

  it('结算失败后仍可放弃退体力：兜底卡提供放弃入口，点击走 abandon 退体力链路', async () => {
    mockApi.settleBattle.mockRejectedValue(new Error('服务器忙'))
    um.mock.showModal.mockImplementation((opts: any) => opts.success?.({ confirm: true }))
    const Battle = await loadPage()
    const { wrapper, store } = mountPage(Battle)
    const refreshWalletSpy = vi.spyOn(store, 'refreshWallet').mockResolvedValue(undefined)
    await setupDone(wrapper)
    FakeEngine.instances[0]!.winAtStep = 1
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()

    expect(wrapper.text()).toContain('服务器忙')
    // 结算失败 ⇒ 服务端未标记 used_at ⇒ 仍可放弃退体力；兜底卡必须保留入口
    const abandonBtn = wrapper.findAll('.btn').find((b: any) => b.text().includes('放弃'))
    expect(abandonBtn, '结算失败兜底卡必须保留退体力入口').toBeTruthy()
    await abandonBtn!.trigger('click')
    await flushPromises()
    expect(mockApi.abandonBattle).toHaveBeenCalledWith(77)
    expect(refreshWalletSpy).toHaveBeenCalled()
    await vi.advanceTimersByTimeAsync(850)
  })

  it('放弃成功后立即收起结算兜底面板：800ms 跳转窗口内不得二次放弃（t498 可用性审计）', async () => {
    // 缺口：结算失败 → 兜底战报 → 点「放弃并退回体力」成功后，abandon() 只清了 token
    // 快照，没清 settleResult。结算面板（v-if=settleResult）与两个放弃入口
    // （依赖 settleResult.error）在 800ms navigateBack 窗口内全部残留；玩家再点一次
    // → 第二次 abandonBattle（token 已 used）→ 服务端 409 → 弹一个莫名其妙的错误 toast。
    // 语义上也错：已经放弃这局，却仍显示「战绩未入账」的兜底战报。
    mockApi.settleBattle.mockRejectedValue(new Error('服务器忙'))
    um.mock.showModal.mockImplementation((opts: any) => opts.success?.({ confirm: true }))
    const Battle = await loadPage()
    const { wrapper, store } = mountPage(Battle)
    vi.spyOn(store, 'refreshWallet').mockResolvedValue(undefined)
    await setupDone(wrapper)
    FakeEngine.instances[0]!.winAtStep = 1
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()

    // 结算失败兜底战报可见，且带「放弃并退回体力」入口
    expect(wrapper.text()).toContain('服务器忙')
    const abandonBtn = wrapper.findAll('.btn').find((b: any) => b.text().includes('放弃并退回体力'))
    expect(abandonBtn, '结算失败兜底卡必须保留退体力入口').toBeTruthy()
    await abandonBtn!.trigger('click')
    await flushPromises()
    expect(mockApi.abandonBattle).toHaveBeenCalledTimes(1)

    // 放弃成功 ⇒ 这局作废：兜底战报与二次放弃入口必须立即消失，
    // 否则跳转窗口内可再点一次 → 重复 abandonBattle。
    expect(wrapper.text(), '放弃后不该再显示「服务器忙」兜底战报').not.toContain('服务器忙')
    expect(
      wrapper.findAll('.btn').some((b: any) => b.text().includes('放弃并退回体力')),
      '放弃后不该再保留二次放弃入口',
    ).toBe(false)
    await vi.advanceTimersByTimeAsync(850)
  })

  it('t620：放弃确认在途双击只弹一次框、只发一次请求；服务端拒后可再次发起', async () => {
    // 审计（t620：提交类操作防重复）：abandon 的 abandoning 守卫若挪到
    // showModal 之后，双击会弹两个确认框、两次 resolve → 两次 abandonBattle；
    // 第二发撞服务端 battle_tokens.used_at 已置 → 409「这局已经结束了」，
    // 玩家看到的是一个莫名其妙的错误。这里把第一个确认框与第一发请求都挂起，
    // 在「框还没关」与「请求在途」两段窗口各点一次，断言只弹一次框、
    // 只发一次请求；服务端拒绝并复位守卫后，第二次发起才被允许。
    mockQueryNode(null)
    let releaseAbandon: ((ok: boolean) => void) | null = null
    mockApi.abandonBattle.mockImplementation(
      (() =>
        new Promise((res, rej) => {
          releaseAbandon = (ok: boolean) =>
            ok ? res({ refunded_energy: 6, abandoned: true } as any) : rej(new Error('这局已经结束了'))
        })) as any
    )
    const Battle = await loadPage()
    const { wrapper, store } = mountPage(Battle)
    vi.spyOn(store, 'refreshWallet').mockResolvedValue(undefined)
    await setupDone(wrapper)

    const pending: Array<(ok: boolean) => void> = []
    um.mock.showModal.mockImplementation((opts: any) => {
      pending.push((ok: boolean) => opts.success?.({ confirm: ok, cancel: !ok }))
    })
    const abandonBtn = () => wrapper.findAll('.abandon-btn')[0]!

    await abandonBtn().trigger('click')
    await abandonBtn().trigger('click') // 确认框还挂着，双击的第二下
    expect(um.mock.showModal, '双击不得弹出第二个确认框').toHaveBeenCalledTimes(1)
    expect(mockApi.abandonBattle).not.toHaveBeenCalled()

    pending[0]!(true)
    await flushPromises()
    expect(mockApi.abandonBattle).toHaveBeenCalledTimes(1)

    await abandonBtn().trigger('click') // 第一发请求仍在途
    expect(um.mock.showModal, '请求在途时不得再弹确认框').toHaveBeenCalledTimes(1)
    expect(mockApi.abandonBattle).toHaveBeenCalledTimes(1)

    // 首发被服务端明确拒绝：文案必须原样上屏，守卫在 finally 复位
    releaseAbandon!(false)
    await flushPromises()
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '这局已经结束了', icon: 'none' })

    // 守卫已复位 → 玩家第二次发起是允许的（不是被永久锁死）
    await abandonBtn().trigger('click')
    expect(um.mock.showModal).toHaveBeenCalledTimes(2)
    pending[1]!(true)
    await flushPromises()
    expect(mockApi.abandonBattle).toHaveBeenCalledTimes(2)

    releaseAbandon!(true)
    await flushPromises()
    // 放弃成功 ⇒ 退出入口消失，兜底窗口内无可再点的按钮
    expect(wrapper.findAll('.abandon-btn')).toHaveLength(0)
    await vi.advanceTimersByTimeAsync(850)
  })

  it('t533 键盘放弃：打开确认框的那次 Enter 不得在 keyup 时直接确认', async () => {
    // 平台弹层默认把 Enter 映射到确认按钮：keydown 打开确认框后，
    // 同一次按键的 keyup 若不被吞掉，等于「一按就放弃」。
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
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
      await wrapper.find('.abandon-btn').trigger('keydown.enter')
      await flushPromises()
      expect(pendingConfirm, '确认框应已打开').not.toBeNull()
      expect(mockApi.abandonBattle).not.toHaveBeenCalled()
      // 同一次按键的 keyup 冒泡到弹层全局确认（真实浏览器行为）
      document.body.dispatchEvent(new KeyboardEvent('keyup', { key: 'Enter', bubbles: true }))
      await flushPromises()
      expect(mockApi.abandonBattle, '同一次按键的 keyup 不得直接放弃').not.toHaveBeenCalled()
      expect(pendingConfirm, '确认框应保持打开，等待用户再次确认').not.toBeNull()
      // 用户再次按 Enter：这次才是真正的确认
      document.body.dispatchEvent(new KeyboardEvent('keyup', { key: 'Enter', bubbles: true }))
      await flushPromises()
      expect(mockApi.abandonBattle).toHaveBeenCalledWith(77)
      await vi.advanceTimersByTimeAsync(850)
    } finally {
      document.removeEventListener('keyup', confirmOnKeyup)
    }
  })

  it('0 星且分数未达 1 星门槛时，下一步应指向 1 星而不是空喊冲 3 星', async () => {
    // 2026-11-22 R5 真浏览器实测：第 1 关结算 stars=0 / score=11646，
    // 1★ 门槛 11941，页面却说「再稳一点，冲 3 星拿满钥匙」。
    // 玩家连 1 星都没拿到就被催 3 星，是拿不到可执行信息的误导文案。
    mockApi.settleBattle.mockResolvedValue({
      win: true,
      stars: 0,
      score: 11646,
      loot: {},
      new_max_stage: 0,
    } as any)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    eng.cfg.level.star_targets = [11941, 16916, 19503]
    eng.winAtStep = 1
    eng.settleInput = () => ({ kills: 39, leaked: 0, reactions: 91, replay_hash: 'zero-star' })
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()

    const text = wrapper.text()
    expect(text).toContain('1 星')
    expect(text).toContain('11941')
    expect(text).toContain('295')
    expect(text, '尚未拿到 1 星时不能空喊冲 3 星').not.toContain('冲 3 星')
  })

  it('R12 失败结算给出失守波次与可执行改进动作（不用空泛提示冒充复盘）', async () => {
    // 2026-11-23 真浏览器：第 40 关弱构筑 8 波只推进到 7 波，
    // 23 杀 / 24 漏 / 0 反应，结算卡只写「下一局可换元素搭配对比收益」。
    mockApi.settleBattle.mockResolvedValue({
      win: false, stars: 0, score: 11812, loot: { coin: 660 }, new_max_stage: 0,
    } as any)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    eng.endPhase = 'lost'
    eng.winAtStep = 1
    eng.waveIndex = 6
    eng.cfg.level.wave_count = 8
    eng.cardPicks = Array.from({ length: 6 }, () => -1)
    eng.settleInput = () => ({
      kills: 23, leaked: 24, reactions: 0,
      card_picks: Array.from({ length: 6 }, () => -1),
      replay_hash: 'r12-defeat',
    })
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()

    const review = wrapper.find('.settle-defeat-review')
    expect(review.exists()).toBe(true)
    expect(review.text()).toContain('第 7/8 波失守')
    expect(review.text()).toContain('漏怪 24/47')
    expect(review.text()).toContain('跳过选卡 6 波')
    expect(review.text()).toContain('下一局')
    expect(review.text()).toContain('第二种元素')
  })

  it('R8 战斗 HUD 实时显示免钳分倒计时并在临近锚点时提示（来自关卡波次与战斗时钟）', async () => {
    // 2026-11-22 真浏览器：第 1 关 75s 结算时分数被钳到 19708，
    // 但战斗全程没有任何提示；玩家只能事后在结算卡看到上限。
    // 服务端是「快于锚点按比例裁分」，所以这是免钳分倒计时，不是保分窗口。
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const liveEngine = (wrapper.vm as any).engine as any
    expect(liveEngine, '页面必须把 engine 暴露给模板').toBeTruthy()
    liveEngine.cfg.level.waves = Array.from({ length: 5 }, (_, i) => ({
      wave_index: i,
      spawns: [{ enemy_id: 1, count: 6, interval: 200, delay: 0 }],
    }))
    liveEngine.elapsedMs = 10_000
    await flushPromises()
    expect(wrapper.text()).toContain('钳分中 · 距满分 35s')
    expect(wrapper.text(), '锚点前仍在钳分区，不能说成保分窗口').not.toContain('保分窗口')
    expect(wrapper.find('.time-budget').classes(), '安全期不得预警').not.toContain('warn')

    liveEngine.elapsedMs = 40_000
    await flushPromises()
    expect(wrapper.text()).toContain('即将免钳分')
    expect(wrapper.find('.time-budget').classes()).toContain('warn')

    liveEngine.elapsedMs = 46_000
    await flushPromises()
    expect(wrapper.text()).toContain('已免钳分')
    expect(wrapper.find('.time-budget').classes()).toContain('clamped')
  })

  it('R7 战斗 HUD 实时显示距下一星差额（门槛来自关卡配置，随分数更新）', async () => {
    // 2026-11-22 R7 实测：关卡目标只在选关页与结算卡出现，战斗中不知道还差多少分。
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    // VTU 会把 setup 的 ref 解包，wrapper.vm.engine 就是响应式的引擎代理；
    // 直接改它才能验证「随得分变化更新」，改 FakeEngine 的原始对象不会触发渲染。
    const liveEngine = (wrapper.vm as any).engine as any
    expect(liveEngine, '页面必须把 engine 暴露给模板').toBeTruthy()
    liveEngine.cfg.level.star_targets = [11941, 16916, 19503]
    liveEngine.score = 10000
    await flushPromises()
    expect(wrapper.text()).toContain('距 1 星 1941')
    liveEngine.score = 12000
    await flushPromises()
    const text = wrapper.text()
    expect(text).toContain('距 2 星 4916')
    expect(text, '跨过 1 星门槛后不应继续显示 1 星差额').not.toContain('距 1 星')
  })

  it('R7 结算归因把超时长钳分上限、实得分、星级门槛和漏怪数串成可执行建议', async () => {
    // 2026-11-22 R7 实测：第 1 关 74s 结算 10909 分，1★ 门槛 11941，
    // 页面只分散显示原始 clamp_note 与分数，玩家不知道「为什么没星、该改什么」。
    mockApi.settleBattle.mockResolvedValue({
      win: true,
      stars: 0,
      score: 10909,
      loot: {},
      new_max_stage: 0,
      clamped: true,
      clamp_note: '得分超时长额度：19726 → 10909（74s 内上限，满分需 60s）',
    } as any)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    eng.cfg.level.star_targets = [11941, 16916, 19503]
    eng.winAtStep = 1
    eng.settleInput = () => ({ kills: 39, leaked: 0, reactions: 91, replay_hash: 'r7-attribution' })
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()

    const text = wrapper.text()
    expect(text).toContain('74s 内得分上限 19726')
    expect(text).toContain('实得 10909')
    expect(text).toContain('1 星门槛 11941')
    expect(text).toContain('还差 1032')
    expect(text).toContain('漏怪 0')
    expect(text).toContain('缩短清波时间')
  })

  it('R7 结算归因没有钳分数据时不得编造超时长上限', async () => {
    mockApi.settleBattle.mockResolvedValue({
      win: true,
      stars: 0,
      score: 11646,
      loot: {},
      new_max_stage: 0,
      clamped: false,
    } as any)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    eng.cfg.level.star_targets = [11941, 16916, 19503]
    eng.winAtStep = 1
    eng.settleInput = () => ({ kills: 39, leaked: 0, reactions: 91, replay_hash: 'r7-no-cap' })
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()

    const text = wrapper.text()
    expect(text).toContain('实得 11646')
    expect(text).toContain('1 星门槛 11941')
    expect(text, '服务端没给 clamp_note 时不能编造得分上限').not.toContain('得分上限')
  })

  it('反应偏少时的下一步建议必须诚实说明攻击力权重上限，不得说关系不大', async () => {
    // 2026-11-21 R4 真浏览器实测：结算建议写「反应伤害不吃攻击力加成」；
    // t63 §1F 进一步钉住：damage.ts 反应攻击侧最高 300‰，「关系不大」同样是说谎，
    // 会让玩家误洗攻击词条。必须说清元素侧为主、攻击力也有贡献且上限 30%。
    mockApi.settleBattle.mockResolvedValue({
      win: true,
      stars: 1,
      score: 100,
      loot: {},
      new_max_stage: 0,
    } as any)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    eng.winAtStep = 1
    eng.settleInput = () => ({ kills: 1, leaked: 0, reactions: 1, replay_hash: 'lowrx' })
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()

    expect(wrapper.text()).toContain('多凑一种元素触发反应链')
    expect(wrapper.text(), '不能把有 30% 贡献说成完全不吃').not.toContain('不吃攻击力加成')
    expect(wrapper.text(), 't63 §1F：30% 不是「关系不大」').not.toContain('关系不大')
    expect(wrapper.text()).toContain('面板攻击力也有贡献')
    expect(wrapper.text()).toContain('30%')
  })

  it('结算被服务端拒绝 → 结果卡不冒充通关，也不展示虚构的星级/奖励/战报入口', async () => {
    // 真实实测（2026-11-21，第 1 关通关）：服务端重算 replay_skills 拒绝后，
    // 页面仍显示「通关」+ 0 星 + C 评级 + 原始报错串，玩家完全不知道战绩没入账。
    mockApi.settleBattle.mockRejectedValue(
      new Error('replay_skills 与构筑不符\n上报 0:1:100:1:20\n重算 0:1:282:1:20'),
    )
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    FakeEngine.instances[0]!.winAtStep = 1
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()

    const text = wrapper.text()
    expect(text).toContain('战绩未入账')
    expect(text, '结算被拒时绝不能冒充通关').not.toContain('通关')
    expect(text).toContain('本地战绩')
    expect(text).toContain('构筑')
    expect(wrapper.find('.grade-badge').exists(), '失败时不该展示 C 评级').toBe(false)
    expect(wrapper.find('.stars-big').exists(), '失败时不该展示 0 星').toBe(false)
    expect(wrapper.find('.reward-row').exists(), '失败时不该展示奖励').toBe(false)
    expect(text, '没有 battle_id 时不该有战报入口').not.toContain('查看本局战报')
    expect(text, '原始错误串仍要保留，便于排障').toContain('0:1:282:1:20')
    expect(
      wrapper.findAll('.btn').some((b: any) => b.text().includes('放弃并退回体力')),
      '仍必须能退体力',
    ).toBe(true)
  })

  it('t384 结算首次 404：同 token 原地重报成功，不重取凭证、不重复扣体力', async () => {
    mockApi.settleBattle
      .mockRejectedValueOnce(
        Object.assign(new Error('not found'), { status: 404, code: 'not_found' }),
      )
      .mockResolvedValueOnce({
        win: true,
        stars: 3,
        score: 777,
        loot: { coin: 12 },
        clamped: false,
      } as any)

    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    eng.winAtStep = 1
    FakeRenderer.instances[0]!.loop!(TICK)
    await vi.advanceTimersByTimeAsync(60) // 等 404 后的同 token 重报
    await flushPromises()

    // t384：404 绝不重取凭证 → startBattle 只有开局那 1 次（体力只扣一次）
    expect(mockApi.startBattle, '404 不得重取凭证（startBattle 会二次扣体力）').toHaveBeenCalledTimes(1)
    expect(mockApi.settleBattle).toHaveBeenCalledTimes(2)
    // 重报沿用同一 token / 同一 payload
    expect(mockApi.settleBattle.mock.calls[1]![0]).toEqual(mockApi.settleBattle.mock.calls[0]![0])
    // 结果卡正常展示（这一局入账），奖励只发一次，不落「战绩未入账」
    expect(wrapper.text()).toContain('通关')
    expect(wrapper.text()).toContain('金币 +12')
    expect(wrapper.text()).not.toContain('战绩未入账')
    expect(um.storage.has('lyp_battle_token_snapshot'), '结算成功后清快照').toBe(false)
  })

  it('t384 重报仍 404 → 不重取凭证、无新扣费可退，落兜底战报', async () => {
    mockApi.settleBattle.mockRejectedValue(
      Object.assign(new Error('not found'), { status: 404, code: 'not_found' }),
    )
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    FakeEngine.instances[0]!.winAtStep = 1
    FakeRenderer.instances[0]!.loop!(TICK)
    await vi.advanceTimersByTimeAsync(60)
    await flushPromises()

    // 只有开局 1 次；404 后原地重报 1 次，合计 2 次，绝不重取凭证
    expect(mockApi.startBattle).toHaveBeenCalledTimes(1)
    expect(mockApi.settleBattle).toHaveBeenCalledTimes(2)
    // 快照仍是原 token 的「战斗中」：没有被改成新 token 的 pending（无二次扣费）
    const snap = JSON.parse(um.storage.get('lyp_battle_token_snapshot')!)
    expect(snap.token_id).toBe(77)
    expect(snap.pending).toBe(false)
    expect(wrapper.text()).toContain('not found')
  })

  it('R151 非 404 的结算失败不触发重取凭证（不能把真错误当成令牌丢失）', async () => {
    mockApi.settleBattle.mockRejectedValue(
      Object.assign(new Error('校验失败'), { status: 422, code: 'unprocessable' }),
    )
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    FakeEngine.instances[0]!.winAtStep = 1
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()

    expect(mockApi.startBattle).toHaveBeenCalledTimes(1) // 只有开局
    expect(mockApi.settleBattle).toHaveBeenCalledTimes(1)
    expect(wrapper.text()).toContain('校验失败')
  })

  // ===== t500 结算失败恢复：非 404 瞬时错误退避重试 + 导航单飞（note 046）=====
  const settle503 = () => Object.assign(new Error('依赖暂不可用'), { status: 503, code: 'service_unavailable' })
  const settleNetwork = () => Object.assign(new Error('无法连接服务器'), { status: 0, code: 'network_error' })
  const settle500 = () => Object.assign(new Error('内部错误'), { status: 500, code: 'internal_error' })

  async function settleOnceWithEngine(winAt = 1) {
    const Battle = await loadPage()
    const mounted = mountPage(Battle)
    await setupDone(mounted.wrapper)
    FakeEngine.instances[0]!.winAtStep = winAt
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()
    return mounted
  }

  it('t500 结算 503 瞬时错误：退避后重报同一 token 成功，不重取凭证、不重复扣体力', async () => {
    mockApi.settleBattle
      .mockRejectedValueOnce(settle503())
      .mockResolvedValueOnce({
        win: true, stars: 3, score: 777, loot: { coin: 12 }, clamped: false,
      } as any)
    await settleOnceWithEngine()
    await vi.advanceTimersByTimeAsync(60) // 等退避后的重报
    await flushPromises()

    // 重报 = 2 次结算；但 startBattle 只有开局 1 次（503 不重取凭证 → 不重复扣体力）
    expect(mockApi.settleBattle).toHaveBeenCalledTimes(2)
    expect(mockApi.startBattle).toHaveBeenCalledTimes(1)
    // 退避重报用同一 payload（同一 token），不重取凭证 → 不重复扣体力
    expect(mockApi.settleBattle.mock.calls[1]![0]).toEqual(mockApi.settleBattle.mock.calls[0]![0])
  })

  it('t500 结算网络错误(status 0)：同样退避重报一次', async () => {
    mockApi.settleBattle
      .mockRejectedValueOnce(settleNetwork())
      .mockResolvedValueOnce({
        win: true, stars: 2, score: 600, loot: {}, clamped: false,
      } as any)
    const { wrapper } = await settleOnceWithEngine()
    await vi.advanceTimersByTimeAsync(60)
    await flushPromises()

    expect(mockApi.settleBattle).toHaveBeenCalledTimes(2)
    expect(mockApi.startBattle).toHaveBeenCalledTimes(1)
    expect(wrapper.text()).toContain('通关') // 重报成功 → 真实结算展示，不伪造
  })

  it('t500 退避重报仍失败：落可重试兜底 + 明确文案 + 重试入口（不得伪造成功）', async () => {
    mockApi.settleBattle.mockRejectedValue(settle500())
    const { wrapper } = await settleOnceWithEngine()
    await vi.advanceTimersByTimeAsync(60)
    await flushPromises()

    expect(mockApi.settleBattle).toHaveBeenCalledTimes(2) // 首报 + 退避重报
    expect(wrapper.text()).toContain('未入账')
    expect(wrapper.text()).toContain('内部错误')
    // 失败卡必须给出「重试上报」入口，而不是让玩家白白损失体力
    const retryBtn = wrapper.findAll('.btn').find((b: any) => b.text().includes('重试上报'))
    expect(retryBtn, '瞬时错误失败后应提供重试上报入口').toBeTruthy()
    // 点重试 → 再走一次结算流程（仍可退避），不重取凭证
    mockApi.settleBattle.mockRejectedValueOnce(settle500()).mockResolvedValueOnce({
      win: true, stars: 1, score: 400, loot: {}, clamped: false,
    } as any)
    await retryBtn!.trigger('click')
    await vi.advanceTimersByTimeAsync(60)
    await flushPromises()
    expect(mockApi.startBattle, '重试上报不得重复申请凭证（不重复扣体力）').toHaveBeenCalledTimes(1)
    expect(wrapper.text()).toContain('通关')
  })

  it('t500 导航按钮单飞：连点战报/返回关卡不重复跳转', async () => {
    mockApi.settleBattle.mockResolvedValue({
      win: true, stars: 3, score: 555, battle_id: 99, loot: {}, clamped: false,
    } as any)
    const { wrapper } = await settleOnceWithEngine()
    const reportBtn = wrapper.findAll('.btn').find((b: any) => b.text().includes('查看本局战报'))
    expect(reportBtn, '成功结算应有战报入口').toBeTruthy()
    await reportBtn!.trigger('click')
    await reportBtn!.trigger('click')
    expect(um.mock.navigateTo).toHaveBeenCalledTimes(1) // 单飞：第二次点被拦

    // 等导航单飞窗口过后，再测另一个按钮（避免被上一次的 navBusy 连坐）
    await vi.advanceTimersByTimeAsync(650)
    vi.stubGlobal('getCurrentPages', vi.fn(() => [{}, {}]))
    const backBtn = wrapper.findAll('.btn').find((b: any) => b.text().includes('返回关卡'))
    await backBtn!.trigger('click')
    await backBtn!.trigger('click')
    expect(um.mock.navigateBack).toHaveBeenCalledTimes(1)
  })

  // ===== t553：无上一页（H5 刷新/深链）时「返回关卡」不得是死按钮 =====
  it('t553 栈长 1 时「返回关卡」改为 reLaunch 到关卡页', async () => {
    // H5 的 navigateBack 就是 router.go(-1)：栈长 1 时没有目标，点击毫无反应。
    vi.stubGlobal('getCurrentPages', vi.fn(() => [{}]))
    mockApi.settleBattle.mockResolvedValue({
      win: true, stars: 3, score: 555, battle_id: 99, loot: {}, clamped: false,
    } as any)
    const { wrapper } = await settleOnceWithEngine()
    const backBtn = wrapper.findAll('.btn').find((b: any) => b.text().includes('返回关卡'))
    expect(backBtn, '成功结算应有返回关卡入口').toBeTruthy()
    await backBtn!.trigger('click')
    expect(um.mock.navigateBack, '无上一页时不得调用无目标的 navigateBack').not.toHaveBeenCalled()
    expect(um.mock.reLaunch).toHaveBeenCalledWith({ url: '/pages/stage/stage' })
  })

  it('t553 栈长 1 时放弃成功后的跳转同样回关卡页', async () => {
    vi.stubGlobal('getCurrentPages', vi.fn(() => [{}]))
    mockApi.settleBattle.mockRejectedValue(new Error('服务器忙'))
    um.mock.showModal.mockImplementation((opts: any) => opts.success?.({ confirm: true }))
    const Battle = await loadPage()
    const { wrapper, store } = mountPage(Battle)
    vi.spyOn(store, 'refreshWallet').mockResolvedValue(undefined)
    await setupDone(wrapper)
    FakeEngine.instances[0]!.winAtStep = 1
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()
    const abandonBtn = wrapper.findAll('.btn').find((b: any) => b.text().includes('放弃并退回体力'))
    await abandonBtn!.trigger('click')
    await flushPromises()
    expect(mockApi.abandonBattle).toHaveBeenCalledTimes(1)
    await vi.advanceTimersByTimeAsync(850)
    expect(um.mock.navigateBack, '无上一页时放弃成功也不得 navigateBack').not.toHaveBeenCalled()
    expect(um.mock.reLaunch).toHaveBeenCalledWith({ url: '/pages/stage/stage' })
  })

  // ===== t504 结算 429：Retry-After 倒计时禁用重试（note 047）=====
  const settle429 = () => Object.assign(new Error('请求过于频繁'), { status: 429, code: 'rate_limited' })

  it('t504 结算 429：不自动重试（仅 1 次请求）+ 倒计时文案 + 重试按钮禁用', async () => {
    vi.useFakeTimers()
    try {
      mockApi.settleBattle.mockRejectedValue(settle429())
      const Battle = await loadPage()
      const mounted = mountPage(Battle)
      await setupDone(mounted.wrapper)
      FakeEngine.instances[0]!.winAtStep = 1
      FakeRenderer.instances[0]!.loop!(TICK)
      await vi.advanceTimersByTimeAsync(0)

      // 429 绝不自动退避重报：只有开局那 1 次结算请求
      expect(mockApi.settleBattle).toHaveBeenCalledTimes(1)
      expect(mockApi.startBattle).toHaveBeenCalledTimes(1)
      // 失败卡给出倒计时文案（服务端默认 60s）
      expect(mounted.wrapper.text(), '429 应展示 Retry-After 倒计时文案').toContain('秒后重试')
      // 重试按钮存在但倒计时期间禁用
      const retryBtn = mounted.wrapper.findAll('.btn').find((b: any) => b.text().includes('重试上报'))
      expect(retryBtn, '429 应提供受倒计时约束的重试入口').toBeTruthy()
      expect(retryBtn!.classes(), '倒计时期间重试按钮必须禁用').toContain('disabled')

      // 倒计时期间点击不得重报
      await retryBtn!.trigger('click')
      await vi.advanceTimersByTimeAsync(0)
      expect(mockApi.settleBattle, '倒计时未结束点击不得重试').toHaveBeenCalledTimes(1)
    } finally {
      vi.useRealTimers()
    }
  })

  it('t504 结算 429：倒计时结束后重试按钮解禁，手动点击才重报', async () => {
    vi.useFakeTimers()
    try {
      mockApi.settleBattle.mockRejectedValue(settle429())
      const Battle = await loadPage()
      const mounted = mountPage(Battle)
      await setupDone(mounted.wrapper)
      FakeEngine.instances[0]!.winAtStep = 1
      FakeRenderer.instances[0]!.loop!(TICK)
      await vi.advanceTimersByTimeAsync(0)

      // 推进到倒计时结束（服务端默认 60s）
      await vi.advanceTimersByTimeAsync(60_000)
      await vi.advanceTimersByTimeAsync(0)
      const retryBtn = mounted.wrapper.findAll('.btn').find((b: any) => b.text().includes('重试上报'))
      expect(retryBtn, '倒计时结束后重试入口应仍在').toBeTruthy()
      expect(retryBtn!.classes(), '倒计时结束后重试按钮应解禁').not.toContain('disabled')

      // 解禁后点击 → 才重报一次（且成功则展示真实结算）
      mockApi.settleBattle.mockResolvedValueOnce({
        win: true, stars: 2, score: 600, loot: {}, clamped: false,
      } as any)
      await retryBtn!.trigger('click')
      await vi.advanceTimersByTimeAsync(0)
      expect(mockApi.settleBattle).toHaveBeenCalledTimes(2)
      expect(mounted.wrapper.text()).toContain('通关') // 真实成功才展示，不伪造
    } finally {
      vi.useRealTimers()
    }
  })

  // ===== t508：结算 429 优先用服务端 Retry-After（note 048）=====
  // 服务端下发 retryAfterSec=15（client 层 ApiError 从 Retry-After 头解析而来），
  // 倒计时必须按 15s 走，不再固定默认 60s。
  const settle429With = (sec: number) =>
    Object.assign(new Error('请求过于频繁'), { status: 429, code: 'rate_limited', retryAfterSec: sec })

  it('t508 结算 429：用服务端 Retry-After=15s 倒计时（非默认 60s）', async () => {
    vi.useFakeTimers()
    try {
      mockApi.settleBattle.mockRejectedValue(settle429With(15))
      const Battle = await loadPage()
      const mounted = mountPage(Battle)
      await setupDone(mounted.wrapper)
      FakeEngine.instances[0]!.winAtStep = 1
      FakeRenderer.instances[0]!.loop!(TICK)
      await vi.advanceTimersByTimeAsync(0)

      // 文案应显示服务端下发的 15 秒，而非默认 60 秒
      expect(mounted.wrapper.text(), '应显示服务端 Retry-After 的 15 秒').toContain('15 秒后重试')
      expect(mounted.wrapper.text(), '不应再是默认 60 秒').not.toContain('60 秒后重试')
      const retryBtn = mounted.wrapper.findAll('.btn').find((b: any) => b.text().includes('重试上报'))
      expect(retryBtn!.classes(), '倒计时期间禁用').toContain('disabled')

      // 推进 15s 后解禁（而非 60s）
      await vi.advanceTimersByTimeAsync(15_000)
      await vi.advanceTimersByTimeAsync(0)
      const retryBtn2 = mounted.wrapper.findAll('.btn').find((b: any) => b.text().includes('重试上报'))
      expect(retryBtn2!.classes(), '服务端 15s 后应解禁').not.toContain('disabled')
      expect(mockApi.settleBattle, '429 全程不自动重报').toHaveBeenCalledTimes(1)
    } finally {
      vi.useRealTimers()
    }
  })

  it('t508 结算 429：Retry-After 缺失时回退默认 60s（t504 行为不变）', async () => {
    vi.useFakeTimers()
    try {
      mockApi.settleBattle.mockRejectedValue(settle429())
      const Battle = await loadPage()
      const mounted = mountPage(Battle)
      await setupDone(mounted.wrapper)
      FakeEngine.instances[0]!.winAtStep = 1
      FakeRenderer.instances[0]!.loop!(TICK)
      await vi.advanceTimersByTimeAsync(0)

      expect(mounted.wrapper.text(), '无 Retry-After 时应回退 60 秒').toContain('60 秒后重试')
    } finally {
      vi.useRealTimers()
    }
  })

  // ===== t511：倒计时改截止时间派生，后台节流回来不偏多（note 049）=====
  // 旧实现 rateLimitRemaining 每秒递减；小程序 onHide 后 setInterval 被节流/暂停，
  // 回前台时剩余秒数停在离开时的值（偏多），按钮被多锁。新实现用 expiresAt 派生，
  // onShow 立即按墙钟重算。用 setSystemTime 推进墙钟但不触发定时器以模拟后台节流。
  it('t511 结算 429：后台节流后 onShow 按墙钟重算剩余秒数（旧实现偏多）', async () => {
    vi.useFakeTimers()
    try {
      vi.setSystemTime(new Date('2026-01-01T00:00:00Z'))
      mockApi.settleBattle.mockRejectedValue(settle429With(15))
      const Battle = await loadPage()
      const mounted = mountPage(Battle)
      await setupDone(mounted.wrapper)
      FakeEngine.instances[0]!.winAtStep = 1
      FakeRenderer.instances[0]!.loop!(TICK)
      await vi.advanceTimersByTimeAsync(0)

      expect(mounted.wrapper.text(), '起始显示 15 秒').toContain('15 秒后重试')

      // 模拟后台 5s：墙钟前进但 setInterval 被节流不触发
      vi.setSystemTime(new Date('2026-01-01T00:00:05Z'))
      triggerUniHook(mounted.wrapper.vm, 'onShow')
      await vi.advanceTimersByTimeAsync(0)

      expect(mounted.wrapper.text(), '回前台应按墙钟重算为 10 秒，而非停在 15 秒').toContain('10 秒后重试')
      expect(mounted.wrapper.text(), '不应仍显示 15 秒').not.toContain('15 秒后重试')
    } finally {
      vi.useRealTimers()
    }
  })

  it('t511 结算 429：后台超过整个窗口回前台立即解禁（旧实现仍锁）', async () => {
    vi.useFakeTimers()
    try {
      vi.setSystemTime(new Date('2026-01-01T00:00:00Z'))
      mockApi.settleBattle.mockRejectedValue(settle429With(15))
      const Battle = await loadPage()
      const mounted = mountPage(Battle)
      await setupDone(mounted.wrapper)
      FakeEngine.instances[0]!.winAtStep = 1
      FakeRenderer.instances[0]!.loop!(TICK)
      await vi.advanceTimersByTimeAsync(0)

      const btn = mounted.wrapper.findAll('.btn').find((b: any) => b.text().includes('重试上报'))
      expect(btn!.classes(), '起始倒计时期间禁用').toContain('disabled')

      // 后台 20s（超过 15s 窗口），墙钟前进但定时器不触发
      vi.setSystemTime(new Date('2026-01-01T00:00:20Z'))
      triggerUniHook(mounted.wrapper.vm, 'onShow')
      await vi.advanceTimersByTimeAsync(0)

      const btn2 = mounted.wrapper.findAll('.btn').find((b: any) => b.text().includes('重试上报'))
      expect(btn2!.classes(), '回前台窗口已过应立即解禁').not.toContain('disabled')
      expect(mounted.wrapper.text(), '解禁后不应仍显示 15 秒').not.toContain('15 秒后重试')
    } finally {
      vi.useRealTimers()
    }
  })

  // ===== t513：倒计时 timer 随 onHide/onShow 暂停/重启，不叠加（note 050）=====
  // 旧实现 onHide 只做 doPause（停引擎降级循环），不清 rateLimitTimer；onShow
  // 只 recalc 不重启。t511 已让剩余值按墙钟派生正确，但 timer 生命周期没管。
  // 用 vi.getTimerCount() 观察相对数量：429 启动后多 1 个倒计时 timer。
  it('t513 结算 429：onHide 清倒计时 timer（保留墙钟剩余），onShow 重启（旧实现 onHide 不清）', async () => {
    vi.useFakeTimers()
    try {
      vi.setSystemTime(new Date('2026-01-01T00:00:00Z'))
      mockApi.settleBattle.mockRejectedValue(settle429With(15))
      const Battle = await loadPage()
      const mounted = mountPage(Battle)
      await setupDone(mounted.wrapper)
      FakeEngine.instances[0]!.winAtStep = 1
      FakeRenderer.instances[0]!.loop!(TICK)
      await vi.advanceTimersByTimeAsync(0)

      expect(mounted.wrapper.text(), '起始显示 15 秒').toContain('15 秒后重试')
      const withCountdown = vi.getTimerCount()

      // onHide：应清掉倒计时 timer，但保留 expiresAt（墙钟剩余不重置）
      triggerUniHook(mounted.wrapper.vm, 'onHide')
      expect(vi.getTimerCount(), 'onHide 应清掉 429 倒计时 timer（旧实现仍留着）').toBe(withCountdown - 1)

      // 后台墙钟 +5s（timer 已清，不会触发）；onShow 应重算 + 重启 1 个
      vi.setSystemTime(new Date('2026-01-01T00:00:05Z'))
      triggerUniHook(mounted.wrapper.vm, 'onShow')
      await vi.advanceTimersByTimeAsync(0)
      expect(mounted.wrapper.text(), '回前台按墙钟重算为 10 秒').toContain('10 秒后重试')
      expect(vi.getTimerCount(), 'onShow 应重启恰好 1 个 timer').toBe(withCountdown)
    } finally {
      vi.useRealTimers()
    }
  })

  it('t513 结算 429：反复 onHide/onShow 不叠加 timer，窗口过后不再重启', async () => {
    vi.useFakeTimers()
    try {
      vi.setSystemTime(new Date('2026-01-01T00:00:00Z'))
      mockApi.settleBattle.mockRejectedValue(settle429With(15))
      const Battle = await loadPage()
      const mounted = mountPage(Battle)
      await setupDone(mounted.wrapper)
      FakeEngine.instances[0]!.winAtStep = 1
      FakeRenderer.instances[0]!.loop!(TICK)
      await vi.advanceTimersByTimeAsync(0)

      const withCountdown = vi.getTimerCount()

      // 连续 3 轮切换：每轮 onHide 清、onShow 重启恰好 1 个，绝不叠加
      for (let i = 0; i < 3; i++) {
        triggerUniHook(mounted.wrapper.vm, 'onHide')
        expect(vi.getTimerCount(), `第 ${i + 1} 轮 onHide 后 timer 应清`).toBe(withCountdown - 1)
        triggerUniHook(mounted.wrapper.vm, 'onShow')
        expect(vi.getTimerCount(), `第 ${i + 1} 轮 onShow 后 timer 恰好 1 个，不叠加`).toBe(withCountdown)
      }

      // 墙钟超过窗口：onShow 重算归零后不再重启 timer
      vi.setSystemTime(new Date('2026-01-01T00:00:20Z'))
      triggerUniHook(mounted.wrapper.vm, 'onHide')
      triggerUniHook(mounted.wrapper.vm, 'onShow')
      await vi.advanceTimersByTimeAsync(0) // 让 Vue 刷新 DOM 后再断言按钮
      expect(vi.getTimerCount(), '倒计时结束后 onShow 不应再重启 timer').toBe(withCountdown - 1)
      const btn = mounted.wrapper.findAll('.btn').find((b: any) => b.text().includes('重试上报'))
      expect(btn!.classes(), '窗口已过应解禁').not.toContain('disabled')
    } finally {
      vi.useRealTimers()
    }
  })

  it('选牌界面：phase=card_select 时渲染手牌，取卡 / 弃卡 / 跳过', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    eng.winAtStep = Infinity // 不让本局打到终局
    // phase 由 step() 内部改写（与真实引擎一致）—— 此前引擎的原始对象写入
    // 不触发响应式，选牌界面永远出不来（triggerRef 修复后本用例才可能通过）
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()
    // 选牌引导（口语化说明）：标题 + 「点卡上的「弃」…还能回 1 点热量」的提示行
    expect(wrapper.text()).toContain('这一波给你 3 张卡，点一张就装备上')
    expect(wrapper.text()).toContain('点卡上的「弃」丢掉，还能回 1 点热量')
    // kindLabel 三种分支
    expect(wrapper.text()).toContain('技能')
    expect(wrapper.text()).toContain('属性')
    expect(wrapper.text()).toContain('机制')

    const cards = wrapper.findAll('.hand-card')
    expect(cards.length).toBe(3)
    await cards[0]!.trigger('click')
    expect(eng.taken).toEqual(['c1'])
    await cards[1]!.find('.dim').trigger('click') // 弃
    expect(eng.discarded).toEqual(['c2'])

    await wrapper.findAll('.btn').find((b: any) => b.text().includes('直接下一波'))!.trigger('click')
    expect(eng.skipped).toBe(1)
  })

  it('节点既无 getContext 也无 querySelector → 视为拿不到 canvas，回退降级', async () => {
    mockQueryNode({}) // 既不是 canvas，也不是 uni-canvas 包装
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    expect(FakeRenderer.instances.length).toBe(0)
  })

  it('getCanvas 细节：pixelRatio 缺省为 1、fields 未返回尺寸时回退页面尺寸', async () => {
    um.mock.getSystemInfoSync.mockImplementation((() => ({
      platform: 'devtools',
      pixelRatio: 0, // falsy → dpr 回退 1（|| 1 分支）
      windowWidth: 375,
      windowHeight: 667,
    })) as any)
    const node: any = { getContext: () => ({}) }
    // fields 回调不带 width/height → 页面回退 fallbackStageBox 后设置 canvasW/canvasH
    mockQueryChain({ node })
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    expect(node.width).toBe(375) // 375 * dpr 1
    expect(node.height).toBe(419)
    expect(FakeRenderer.instances[0]!.viewport).toEqual([375, 419])
  })

  it('矮视口量不到舞台时：画布按 44vh/200px 信息条上限回退，不被顶栏吃光', async () => {
    um.mock.getSystemInfoSync.mockImplementation((() => ({
      platform: 'devtools',
      pixelRatio: 2,
      windowWidth: 844,
      windowHeight: 390,
    })) as any)
    const node: any = { getContext: () => ({}) }
    mockQueryChain({ node })
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    // 390 - min(200, 0.44*390=171.6) - 8 = 210.4 → 210；宽限到内容列 560
    expect(FakeRenderer.instances[0]!.viewport).toEqual([560, 210])
    expect(node.width).toBe(1120)
    expect(node.height).toBe(420)
  })

  it('登录失败信息为空 → startError 回退固定文案（|| 右侧分支）', async () => {
    mockApi.guestLogin.mockRejectedValue(new Error(''))
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    triggerUniHook(wrapper.vm, 'onLoad', { level: '3' })
    await flushPromises()
    expect(wrapper.text()).toContain('登录失败')
  })

  it('引擎未建立时直呼选牌操作 → 早退（!engine.value 守卫）', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    ;(wrapper.vm as any).takeCard('c1')
    ;(wrapper.vm as any).discardCard('c1')
    ;(wrapper.vm as any).skipCards()
    await flushPromises()
    // 没有引擎、没有崩溃、没有选牌界面
    expect(wrapper.text()).not.toContain('这一波给你 3 张卡')
  })

  it('onLoad 无 query → 默认第 1 关；onUnload 时渲染器为 null 也安全', async () => {
    mockQueryNode(null)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    triggerUniHook(wrapper.vm, 'onLoad') // query undefined → levelId 1
    await flushPromises()
    expect(mockApi.startBattle).toHaveBeenCalledWith(1)
    triggerUniHook(wrapper.vm, 'onUnload') // renderer.value 为 null 的分支
  })

  it('onUnload：停止渲染器', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const renderer = FakeRenderer.instances[0]!
    expect(renderer.stopped).toBe(false)
    triggerUniHook(wrapper.vm, 'onUnload')
    expect(renderer.stopped).toBe(true)
  })
})

describe('battle.vue 暂停（2026-10-23）', () => {
  // 加暂停的动因是「切后台回来战斗已经推进了一段」：
  // 逻辑时钟是 setInterval，与页面可见性无关（当初为后台也能跑逻辑刻意做的），
  // 于是「切后台会怎样」取决于平台对后台定时器的处置 —— 未定义。
  //
  // 断言分三层：
  //   1. UI：按钮能暂停，遮罩出现，点继续能恢复；
  //   2. 引擎：暂停期间**一次 step 都没有**（多一道守卫，不只依赖定时器停掉）；
  //   3. 切后台：onHide 自动暂停，onShow **不自动恢复**。

  it('点暂停 → 渲染器 pause、遮罩出现；点继续 → resume、遮罩消失', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const renderer = FakeRenderer.instances[0]!
    expect(renderer.paused).toBe(false)

    await wrapper.find('.pause-btn').trigger('click')
    expect(renderer.paused).toBe(true)
    expect(wrapper.find('.pause-overlay').exists()).toBe(true)
    expect(wrapper.text()).toContain('已暂停')
    // 暂停时「暂停」按钮自己消失（避免重复点）
    expect(wrapper.find('.pause-btn').exists()).toBe(false)

    await wrapper.find('.pause-go').trigger('click')
    expect(renderer.paused).toBe(false)
    expect(wrapper.find('.pause-overlay').exists()).toBe(false)
  })

  it('暂停期间即使有人调了帧回调，引擎也不推进（不依赖定时器真的停掉）', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    const renderer = FakeRenderer.instances[0]!

    // 先跑一步确认链路通
    renderer.loop!(TICK)
    const before = eng.stepCount
    expect(before).toBeGreaterThan(0)

    await wrapper.find('.pause-btn').trigger('click')
    // 模拟「平台在暂停后仍补发了一次帧回调」：这是真实存在的场景
    renderer.loop!(TICK)
    renderer.loop!(TICK)
    expect(eng.stepCount).toBe(before) // 一步都不能走

    await wrapper.find('.pause-go').trigger('click')
    renderer.loop!(TICK)
    expect(eng.stepCount).toBe(before + 1) // 恢复后正常推进
  })

  it('onHide 自动暂停；onShow 不自动恢复（仍需玩家点继续）', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const renderer = FakeRenderer.instances[0]!

    triggerUniHook(wrapper.vm, 'onHide')
    await flushPromises() // 钩子是同步的，DOM 重渲染是异步的
    expect(renderer.paused).toBe(true)
    expect(wrapper.find('.pause-overlay').exists()).toBe(true)
    // 遮罩上说明「是切后台导致的」，而不是无来由地暂停
    expect(wrapper.text()).toContain('切到后台时自动暂停了')

    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()
    // 关键：回来**不自动继续** —— 自动继续会让玩家发现自己离开的几秒里
    // 防线被打掉一半，那是比「等你点继续」糟糕得多的体感
    expect(renderer.paused).toBe(true)
    expect(wrapper.find('.pause-overlay').exists()).toBe(true)

    await wrapper.find('.pause-go').trigger('click')
    expect(renderer.paused).toBe(false)
  })

  it('手动暂停后切后台 → 保持暂停，暂停原因不被覆盖为「切后台」', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const renderer = FakeRenderer.instances[0]!

    await wrapper.find('.pause-btn').trigger('click')
    expect(renderer.paused).toBe(true)
    expect(wrapper.text()).not.toContain('切到后台时自动暂停了')

    triggerUniHook(wrapper.vm, 'onHide')
    await flushPromises()
    // 已经在暂停中：原因仍是玩家自己点的，遮罩文案不该被改写
    expect(renderer.paused).toBe(true)
    expect(wrapper.text()).not.toContain('切到后台时自动暂停了')
  })

  it('无 canvas 降级路径：暂停停掉本页定时器，点继续后恢复推进', async () => {
    // 这条走的是 `renderer === null` 的分支：`doPause` 里 clearInterval(timerId)、
    // `doResume` 里 startFallbackLoop()。删掉前者，定时器仍在空转；
    // 删掉后者，页面会永远停在「已暂停」遮罩上 —— 而 4 条 FakeRenderer 用例都发现不了。
    mockQueryNode(null)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    eng.winAtStep = Infinity // 别让它自己结束，否则表就停了

    await vi.advanceTimersByTimeAsync(TICK * 4)
    const before = eng.stepCount
    expect(before).toBeGreaterThan(0)

    triggerUniHook(wrapper.vm, 'onHide')
    await flushPromises()
    await vi.advanceTimersByTimeAsync(TICK * 4)
    expect(eng.stepCount).toBe(before) // 定时器已停，一步都不走

    await wrapper.find('.pause-go').trigger('click')
    await vi.advanceTimersByTimeAsync(TICK * 4)
    expect(eng.stepCount).toBeGreaterThan(before) // 恢复后继续
  })

  it('已结算后切后台不暂停（没什么可暂停的）', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    const renderer = FakeRenderer.instances[0]!
    // 推到 won 触发结算
    eng.winAtStep = 1
    renderer.loop!(TICK)
    await flushPromises()
    expect(mockApi.settleBattle).toHaveBeenCalled()

    triggerUniHook(wrapper.vm, 'onHide')
    await flushPromises()
    expect(renderer.paused).toBe(false)
    expect(wrapper.find('.pause-overlay').exists()).toBe(false)
  })

  it('t361 暂停遮罩焦点闭环与状态播报：暂停移入继续战斗，恢复归还暂停按钮', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    const detach = attachForFocus(wrapper)
    try {
      await setupDone(wrapper)
      const pauseBtn = wrapper.find('.pause-btn').element as HTMLElement
      pauseBtn.focus()
      expect(document.activeElement).toBe(pauseBtn)

      await wrapper.find('.pause-btn').trigger('click')
      await flushPromises()
      const overlay = wrapper.find('.pause-overlay')
      expect(overlay.attributes('role'), '暂停状态须可被读屏播报').toBe('status')
      expect(overlay.attributes('aria-live')).toBe('polite')
      expect(document.activeElement, '暂停后焦点须移入继续战斗，不能掉到 body')
        .toBe(wrapper.find('.pause-go').element)

      await wrapper.find('.pause-go').trigger('click')
      await flushPromises()
      expect(document.activeElement, '恢复后焦点须归还暂停按钮')
        .toBe(wrapper.find('.pause-btn').element)
    } finally {
      detach()
    }
  })

  it('t361 暂停遮罩支持 ESC 恢复战斗', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const renderer = FakeRenderer.instances[0]!

    await wrapper.find('.pause-btn').trigger('click')
    expect(wrapper.find('.pause-overlay').exists()).toBe(true)
    expect(renderer.paused).toBe(true)

    await wrapper.find('.pause-overlay').trigger('keydown', { key: 'Escape' })
    expect(wrapper.find('.pause-overlay').exists()).toBe(false)
    expect(renderer.paused).toBe(false)
  })

  it('t361 图例代暂停不抢焦点，关闭图例仍归还 help-chip', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    const detach = attachForFocus(wrapper)
    try {
      await setupDone(wrapper)
      ;(wrapper.find('.help-chip').element as HTMLElement).focus()
      await wrapper.find('.help-chip').trigger('click')
      await flushPromises()
      expect(wrapper.find('.pause-overlay').exists()).toBe(true)
      expect(document.activeElement, '图例打开时暂停遮罩不得抢走焦点')
        .toBe(wrapper.find('.legend-close').element)

      await wrapper.find('.legend-close').trigger('click')
      await flushPromises()
      expect(document.activeElement, '图例关闭仍须归还 help-chip')
        .toBe(wrapper.find('.help-chip').element)
    } finally {
      detach()
    }
  })
})

describe('battle.vue 战场图例（2026-11-17）', () => {
  it('帮助 chip 开合图例遮罩；图例覆盖热量/技能槽/全部反应名', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)

    expect(wrapper.find('.legend-overlay').exists()).toBe(false)
    await wrapper.find('.help-chip').trigger('click')
    expect(wrapper.find('.legend-overlay').exists()).toBe(true)
    const legendText = wrapper.find('.legend-box').text()
    // 三块核心解释必须都在：热量档位、技能槽读法、反应链（全部 7 条）
    expect(legendText).toContain('热量条')
    expect(legendText).toContain('技能槽')
    expect(legendText).toContain('蒸汽爆发')
    expect(legendText).toContain('破甲击退')
    expect(legendText).toContain('腐蚀扩散')
    // t63 §1F：图例也不能把攻击侧最高 300‰ 说成「关系不大」，会误导洗词条。
    expect(legendText, 't63 §1F：30% 不是「关系不大」').not.toContain('关系不大')
    expect(legendText).toContain('面板攻击力也有贡献')
    expect(legendText).toContain('30%')
    // 点遮罩空白处关闭
    await wrapper.find('.legend-overlay').trigger('click')
    expect(wrapper.find('.legend-overlay').exists()).toBe(false)
  })

  it('图例关闭按钮与再点帮助 chip 都能收起', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    await wrapper.find('.help-chip').trigger('click')
    await wrapper.find('.legend-close').trigger('click')
    expect(wrapper.find('.legend-overlay').exists()).toBe(false)
    await wrapper.find('.help-chip').trigger('click')
    expect(wrapper.find('.legend-overlay').exists()).toBe(true)
    await wrapper.find('.help-chip').trigger('click')
    expect(wrapper.find('.legend-overlay').exists()).toBe(false)
  })

  it('R3 打开图例会暂停战斗，关闭后自动继续；手动暂停不被图例误恢复', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    const renderer = FakeRenderer.instances[0]!
    eng.winAtStep = Infinity
    renderer.loop!(TICK)
    const before = eng.stepCount
    expect(before).toBeGreaterThan(0)
    expect(renderer.paused).toBe(false)

    // 玩家在战斗中途打开图例读说明：整块遮罩挡住画布，战斗时间不该继续流逝。
    await wrapper.find('.help-chip').trigger('click')
    expect(wrapper.find('.legend-overlay').exists()).toBe(true)
    expect(renderer.paused).toBe(true)
    renderer.loop!(TICK)
    renderer.loop!(TICK)
    expect(eng.stepCount).toBe(before)

    // 关掉图例就该回到战斗，不该再让玩家多点一次「继续战斗」。
    await wrapper.find('.legend-close').trigger('click')
    expect(wrapper.find('.legend-overlay').exists()).toBe(false)
    expect(renderer.paused).toBe(false)
    renderer.loop!(TICK)
    expect(eng.stepCount).toBe(before + 1)

    // 手动暂停时打开图例：关闭后仍保持暂停，不能替玩家擅自恢复。
    await wrapper.find('.pause-btn').trigger('click')
    expect(renderer.paused).toBe(true)
    await wrapper.find('.help-chip').trigger('click')
    expect(wrapper.find('.legend-overlay').exists()).toBe(true)
    await wrapper.find('.legend-close').trigger('click')
    expect(renderer.paused).toBe(true)
  })
})

describe('battle.vue 音效接线（2026-10-23）', () => {
  // 映射规则由 audio/battle-sfx.test.ts 覆盖。这里只守一件更基础的事：
  // 页面**真的把事件交给了音效层**。
  // 不守这条的话，最可能的失效是「音效模块写好了、测试全绿、页面没接」——
  // 而那正是本仓库「有写无读」那类缺陷。

  it('每帧的事件都交给 playBattleEvents', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    const renderer = FakeRenderer.instances[0]!

    eng.events = [{ type: 'fire', slot: 0, skillId: 1 }]
    renderer.loop!(TICK)
    expect(playBattleEventsMock).toHaveBeenCalledWith([{ type: 'fire', slot: 0, skillId: 1 }])
  })

  it('静音开关：点一下写入存储并换图标，再点一下取消', async () => {
    // 2026-11-17 v2：图标从 emoji 换成 SVG（Icon 组件），可断言的形态
    // 从文本内容改为 aria-label —— 意图不变：状态可见、随点击切换、落存储。
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)

    const chip = wrapper.find('.mute-chip')
    expect(chip.attributes('aria-label')).toBe('静音')
    await chip.trigger('click')
    expect(wrapper.find('.mute-chip').attributes('aria-label')).toBe('取消静音')
    expect(um.mock.setStorageSync).toHaveBeenCalledWith('lyp_sfx_muted', '1')

    await wrapper.find('.mute-chip').trigger('click')
    expect(wrapper.find('.mute-chip').attributes('aria-label')).toBe('静音')
    expect(um.mock.setStorageSync).toHaveBeenLastCalledWith('lyp_sfx_muted', '0')
  })
})

describe('battle.vue 分享（2026-10-23）', () => {
  it('未结算 → 通用文案，不出现分数（此时分数还没有权威值）', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const payload = triggerUniHook(wrapper.vm, 'onShareAppMessage', { from: 'menu' }) as {
      title: string
      path: string
    }
    expect(payload.title).toBe('来一炮 · 塔防 + 元素反应')
    expect(payload.title).not.toContain('分')
    expect(payload.path).toBe('/pages/index/index')
  })

  it('已结算 → 标题带关卡/星级/分数', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    eng.winAtStep = 1
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()
    const payload = triggerUniHook(wrapper.vm, 'onShareAppMessage', { from: 'menu' }) as {
      title: string
    }
    expect(payload.title).toContain('第 3 关')
    expect(payload.title).toContain('3 星')
    expect(payload.title).toContain('555 分')
  })

  it('结算**在途** → 退回通用文案（此窗口 settleResult 还是 null，stars/score 取 ?? 0）', async () => {
    // `settled.value = true` 在 settle() 第一行，而 settleResult 要等
    // await settleBattle 返回后才赋值。弱网下这个窗口可达数秒 ——
    // 此时若按「settled 已置位」判断，分享出去就是「第 3 关 0 星 · 0 分」。
    let resolveSettle: (v: any) => void = () => {}
    mockApi.settleBattle.mockImplementation(
      () => new Promise((r) => (resolveSettle = r)) as any,
    )
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    eng.winAtStep = 1
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises() // 结算请求已发出但未返回

    const payload = triggerUniHook(wrapper.vm, 'onShareAppMessage', { from: 'menu' }) as {
      title: string
    }
    expect(payload.title).toBe('来一炮 · 塔防 + 元素反应')
    expect(payload.title).not.toContain('0 星')
    expect(payload.title).not.toContain('0 分')

    // 放行，避免挂起的 Promise 泄漏到后续用例
    resolveSettle({ win: true, stars: 3, score: 555, loot: {} })
    await flushPromises()
  })

  it('结算失败 → 退回通用文案（失败时 stars 恒为 0，那更假）', async () => {
    mockApi.settleBattle.mockRejectedValue(new Error('结算失败'))
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    eng.winAtStep = 1
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()
    const payload = triggerUniHook(wrapper.vm, 'onShareAppMessage', { from: 'menu' }) as {
      title: string
    }
    expect(payload.title).toBe('来一炮 · 塔防 + 元素反应')
    expect(payload.title).not.toContain('0 星')
  })
})

describe('battle.vue 倍速档位', () => {
  it('档位渲染为 1/2/4/8×，点选后交给渲染器并持久化', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const renderer = FakeRenderer.instances[0]!
    // 建逻辑时钟前就把持久化档位交进去（默认 1×）
    expect(renderer.speed).toBe(1)

    const chips = wrapper.findAll('.speed-chip')
    expect(chips.map((c) => c.text())).toEqual(['1×', '2×', '4×', '8×'])
    // 当前档位高亮
    expect(chips[0]!.classes()).toContain('on')

    await chips[3]!.trigger('click')
    expect(renderer.speed).toBe(8)
    expect(chips[3]!.classes()).toContain('on')
    expect(chips[0]!.classes()).not.toContain('on')
    expect(um.mock.setStorageSync).toHaveBeenCalledWith('lyp_battle_speed', '8')

    // 点已选中的档位 → 幂等，不再写存储
    um.mock.setStorageSync.mockClear()
    await chips[3]!.trigger('click')
    expect(um.mock.setStorageSync).not.toHaveBeenCalled()
  })

  it('持久化的 8× 在开局时就生效（不必每次重开都点一遍）', async () => {
    um.storage.set('lyp_battle_speed', '8')
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    expect(FakeRenderer.instances[0]!.speed).toBe(8)
    expect(wrapper.findAll('.speed-chip')[3]!.classes()).toContain('on')
  })

  it('存储里是脏值（空串 / 非数字 / 0）→ 回落到 1×', async () => {
    um.storage.set('lyp_battle_speed', 'NaN')
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    expect(FakeRenderer.instances[0]!.speed).toBe(1)
  })

  it('无 canvas 的降级路径同样换挡：定时器间隔按倍速缩短', async () => {
    mockQueryNode(null)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    // 只观察间隔，不依赖定时器真的触发（否则就是一条 flaky 的计时测试）
    const spy = vi.spyOn(globalThis, 'setInterval')
    await setupDone(wrapper)
    expect(spy.mock.calls.map((c) => Number(c[1]))).toContain(TICK) // 1× → 50ms

    spy.mockClear()
    await wrapper.findAll('.speed-chip')[3]!.trigger('click') // 8×
    expect(spy.mock.calls.map((c) => Number(c[1]))).toEqual([TICK / 8]) // 6.25ms

    spy.mockRestore()
    triggerUniHook(wrapper.vm, 'onUnload')
  })
})


describe('battle.vue R9 战斗反馈与连连贯性（2026-11-22）', () => {
  it('R28 归因汇总分母覆盖最终显示的三条记录（非当前步反应数）', async () => {
    // 队长复核：本步只有 1 条反应时页面显示 3 条（2 旧 + 1 新），
    // AI 却按当前步 1 条算分母 → "已归因 1/1"，与显示不一致。
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    eng.cardAtStep = Number.POSITIVE_INFINITY
    eng.winAtStep = Number.POSITIVE_INFINITY

    // 第一步：2 条已归因反应
    eng.timeline = [
      { wave: 1, enemy_uid: 5, reaction: 'overheat', damage: 100 },
      { wave: 1, enemy_uid: 6, reaction: 'steam_burst', damage: 200 },
    ]
    eng.events = [
      { type: 'reaction', reaction: 'overheat', damage: 100n, resisted: false, existingElement: 'fire', incomingElement: 'lightning' },
      { type: 'reaction', reaction: 'steam_burst', damage: 200n, resisted: false, existingElement: 'fire', incomingElement: 'ice' },
    ]
    FakeRenderer.instances[0]!.loop!(TICK)
    await wrapper.vm.$nextTick()
    expect(wrapper.findAll('.reaction-line').length).toBe(2)

    // 第二步：1 条已归因反应，页面最终显示 3 条
    eng.timeline = [
      ...eng.timeline,
      { wave: 1, enemy_uid: 7, reaction: 'superconduct', damage: 300 },
    ]
    eng.events = [
      { type: 'reaction', reaction: 'superconduct', damage: 300n, resisted: false, existingElement: 'lightning', incomingElement: 'ice' },
    ]
    FakeRenderer.instances[0]!.loop!(TICK)
    await wrapper.vm.$nextTick()

    expect(wrapper.findAll('.reaction-line').length).toBe(3)
    expect(wrapper.find('.r28-feed-ai-conclusion').text()).toBe('已归因 3/3 条最近反应')
  })

  it('R9 反应事件在 HUD 留下可读的最近反应记录，而不只是瞬时粒子', async () => {
    // 真浏览器第 1 关 8× 连拍：反应只在 canvas 上闪一下，HUD 没有任何
    // 「刚触发了什么」的可读记录。高层速下玩家根本看不清，事后只能看结算计数。
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    eng.cardAtStep = Number.POSITIVE_INFINITY
    eng.winAtStep = Number.POSITIVE_INFINITY
    eng.events = [
      { type: 'reaction', reaction: 'steam_burst', damage: 1234n, resisted: false, x: 0n, y: 0n },
      { type: 'reaction', reaction: 'overheat', damage: 567n, resisted: false, x: 0n, y: 0n },
    ]
    FakeRenderer.instances[0]!.loop!(TICK)
    await wrapper.vm.$nextTick()

    const feed = wrapper.find('.reaction-feed')
    expect(feed.exists(), '战斗 HUD 应有最近反应记录').toBe(true)
    expect(feed.text()).toContain('蒸汽爆发')
    expect(feed.text()).toContain('1234')
    expect(feed.text()).toContain('过热')
  })

  it('R9 通关后提供下一关入口，直接带着解锁关卡进入选关页', async () => {
    // 真浏览器第 1 关结算后只有「再来一局 / 返回关卡」：返回后选关页仍停在第 1 关，
    // 玩家要自己找到第 2 关。前 3 关连贯性被这个多余步骤打断。
    mockApi.settleBattle.mockResolvedValue({
      win: true, stars: 0, score: 11646, loot: {}, new_max_stage: 2,
    } as any)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    triggerUniHook(wrapper.vm, 'onLoad', { level: '1' })
    await flushPromises()
    FakeEngine.instances[0]!.winAtStep = 1
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()

    const next = wrapper.find('.next-level-btn')
    expect(next.exists(), '通关且解锁新关时应给出下一关入口').toBe(true)
    expect(next.text()).toContain('第 2 关')
    await next.trigger('click')
    expect((um.mock as any).redirectTo).toHaveBeenCalledWith({ url: '/pages/stage/stage?level=2' })
  })

  it('R9 结算失败不显示下一关入口，避免谎报解锁', async () => {
    mockApi.settleBattle.mockRejectedValue(new Error('上报失败'))
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    triggerUniHook(wrapper.vm, 'onLoad', { level: '1' })
    await flushPromises()
    FakeEngine.instances[0]!.winAtStep = 1
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()

    expect(wrapper.text()).toContain('上报失败')
    expect(wrapper.find('.next-level-btn').exists()).toBe(false)
  })

  it('R9 反应记录显示真实元素组合与 AI 因果提示', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    triggerUniHook(wrapper.vm, 'onLoad', { level: '1' })
    await flushPromises()
    const eng = FakeEngine.instances[0]!
    eng.events = [
      { type: 'reaction', reaction: 'overheat', x: 0n, y: 0n, damage: 1234n, resisted: false, existingElement: 'fire', incomingElement: 'lightning' },
      { type: 'reaction', reaction: 'steam_burst', x: 0n, y: 0n, damage: 88n, resisted: true },
    ]
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()

    const feed = wrapper.find('.reaction-feed')
    expect(feed.exists()).toBe(true)
    expect(feed.text()).toContain('焰+电 → 过热')
    expect(feed.text()).toContain('1234')
    expect(feed.text()).toContain('AI')
    expect(feed.text()).toContain('密集波 25% 溅射')
    expect(feed.text()).toContain('依据 reaction=overheat/damage=1234')
    expect(feed.text()).toContain('点卡凑同元素')
    expect(feed.text()).toContain('元素组合未上报')
    expect(feed.text()).toContain('抗性削减')
  })

  it('R9 选卡面板给出基于 card_picks 的 AI 取舍反馈', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    triggerUniHook(wrapper.vm, 'onLoad', { level: '1' })
    await flushPromises()
    const eng = FakeEngine.instances[0]!
    eng.cardPicks = [0, -1]
    eng.reactionsCount = 7
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()

    const fb = wrapper.find('.card-choice-feedback')
    expect(fb.exists()).toBe(true)
    expect(fb.text()).toContain('AI')
    expect(fb.text()).toContain('已取卡 1 张')
    expect(fb.text()).toContain('跳过 1 波')
    expect(fb.text()).toContain('反应 7 次')
    expect(fb.text()).toContain('依据 card_picks')
    expect(fb.text()).toContain('点卡装备')
  })

  it('R9 结算反馈用 card_picks 与真实反应伤害占比归因', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    triggerUniHook(wrapper.vm, 'onLoad', { level: '1' })
    await flushPromises()
    const eng = FakeEngine.instances[0]!
    eng.cardAtStep = Infinity
    eng.winAtStep = 1
    eng.events = [
      { type: 'hit', x: 0n, y: 0n, damage: 1000n, crit: false },
      { type: 'reaction', reaction: 'overheat', x: 0n, y: 0n, damage: 250n, resisted: false },
    ]
    eng.settleInput = vi.fn(() => ({
      kills: 39, leaked: 0, reactions: 12, replay_hash: 'replayhash',
      card_picks: [0, -1, -7, 2],
    }))
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()

    const fb = wrapper.find('.settle-card-feedback')
    expect(fb.exists()).toBe(true)
    expect(fb.text()).toContain('AI')
    expect(fb.text()).toContain('取卡 3 张')
    expect(fb.text()).toContain('弃 1 张')
    expect(fb.text()).toContain('跳过 1 波')
    expect(fb.text()).toContain('反应 12 次')
    expect(fb.text()).toContain('反应伤害占比 25%')
    expect(fb.text()).toContain('依据 card_picks')
    expect(fb.text()).toContain('下一局')
  })

  it('R9-BUG-1 移动视口 HUD 胶囊不竖排：nowrap/flex-shrink:0 且窄屏换行', async () => {
    // t93 终审 390×844 真浏览器：波次/击杀/星级/钳分四个胶囊被挤成逐字竖排。
    // 胶囊自身必须不收缩、文字不换行；窄屏靠父行换行，而不是把字挤竖。
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const liveEngine = (wrapper.vm as any).engine as any
    liveEngine.cfg.level.star_targets = [11941]
    liveEngine.cfg.level.waves = Array.from({ length: 5 }, (_, i) => ({
      wave_index: i,
      spawns: [{ enemy_id: 1, count: 6, interval: 200, delay: 0 }],
    }))
    await flushPromises()

    expect(wrapper.findAll('.hud-pill').length, '四项 HUD 都应常驻').toBeGreaterThanOrEqual(4)
    for (const frag of ['波次', '击杀', '距 1 星', '钳分中']) {
      expect(wrapper.text()).toContain(frag)
    }

    const css = readFileSync(resolve(__dirname, 'battle.vue'), 'utf8')
    expect(css, 'HUD 行窄屏必须换行').toMatch(/\.hud-row\s*\{[^}]*flex-wrap:\s*wrap/)
    expect(css, '胶囊不得被 flex 压成竖条').toMatch(/\.hud-pill\s*\{[^}]*flex-shrink:\s*0/)
    expect(css, '胶囊文字不得逐字换行').toMatch(/\.hud-pill\s*\{[^}]*white-space:\s*nowrap/)
    expect(css, '钳分文案同样不得竖排').toMatch(/\.time-budget-text\s*\{[^}]*white-space:\s*nowrap/)
    expect(css, '移动视口应有专门收缩布局').toMatch(/@media\s*\(max-width:\s*430px\)/)
    expect(css, '窄屏下 spacer 不应把胶囊挤出可视宽度').toMatch(/@media\s*\(max-width:\s*430px\)[\s\S]*\.hud-spacer\s*\{\s*display:\s*none/)
  })
})

describe('battle.vue R29 完整反应时间线抽屉（2026-11-24）', () => {
  /** 造一条合法 timeline 事件；reaction 用 fixtures 中存在的 steam_burst */
  function event(wave: number, uid: number, damage: number) {
    return { wave, tick: wave * 10 + uid, reaction: 'steam_burst', enemy_uid: uid, damage }
  }
  /** 造一个 R9 reaction 事件（让 CTA 所在的 .reaction-feed 出现） */
  function reactionEvent(damage: number) {
    return { type: 'reaction', reaction: 'steam_burst', damage: BigInt(damage), resisted: false, x: 0n, y: 0n }
  }
  async function mountWithFeed() {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    eng.cardAtStep = Number.POSITIVE_INFINITY
    eng.winAtStep = Number.POSITIVE_INFINITY
    eng.events = [reactionEvent(1234)]
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()
    expect(wrapper.find('.r28-feed-cta').exists()).toBe(true)
    return { wrapper, eng, renderer: FakeRenderer.instances[0]! }
  }

  it('未暂停打开抽屉会暂停并记账；关闭只恢复自己的暂停', async () => {
    const { wrapper, eng, renderer } = await mountWithFeed()
    eng.timeline = [event(2, 7, 1234)]
    expect(renderer.paused).toBe(false)
    await wrapper.find('.r28-feed-cta').trigger('click')
    expect(wrapper.find('.r29-timeline-overlay').exists()).toBe(true)
    expect(renderer.paused).toBe(true)
    expect(wrapper.find('.r29-timeline-row').exists()).toBe(true)
    expect(wrapper.text()).toContain('第2波')
    expect(wrapper.text()).toContain('#7')
    expect(wrapper.text()).toContain('1234.0')
    await wrapper.find('.r29-timeline-close').trigger('click')
    expect(wrapper.find('.r29-timeline-overlay').exists()).toBe(false)
    expect(renderer.paused).toBe(false)
  })

  it('玩家原有暂停不被抽屉夺取；关闭后仍保持暂停', async () => {
    const { wrapper, renderer } = await mountWithFeed()
    await wrapper.find('.pause-btn').trigger('click')
    expect(renderer.paused).toBe(true)
    await wrapper.find('.r28-feed-cta').trigger('click')
    expect(wrapper.find('.r29-timeline-overlay').exists()).toBe(true)
    expect(wrapper.text(), '手动暂停原因不被抽屉覆盖').not.toContain('切到后台时自动暂停了')
    await wrapper.find('.r29-timeline-close').trigger('click')
    expect(renderer.paused).toBe(true)
  })

  it('图例与抽屉互斥：开抽屉自动关图例，开图例自动关抽屉', async () => {
    const { wrapper } = await mountWithFeed()
    await wrapper.find('.help-chip').trigger('click')
    expect(wrapper.find('.legend-overlay').exists()).toBe(true)
    await wrapper.find('.r28-feed-cta').trigger('click')
    expect(wrapper.find('.legend-overlay').exists()).toBe(false)
    expect(wrapper.find('.r29-timeline-overlay').exists()).toBe(true)
    await wrapper.find('.help-chip').trigger('click')
    expect(wrapper.find('.r29-timeline-overlay').exists()).toBe(false)
    expect(wrapper.find('.legend-overlay').exists()).toBe(true)
  })

  it('截断标记只在有数据时显示；空态走独立分支不编造记录', async () => {
    const { wrapper, eng } = await mountWithFeed()
    eng.truncatedFlag = true
    eng.timeline = []
    await wrapper.find('.r28-feed-cta').trigger('click')
    expect(wrapper.find('.r29-timeline-empty').exists()).toBe(true)
    expect(wrapper.find('.r29-timeline-truncated').exists()).toBe(false)
    expect(wrapper.text()).toContain('本局暂无逐次反应记录')
    await wrapper.find('.r29-timeline-close').trigger('click')
    eng.timeline = [event(1, 3, 55)]
    await wrapper.find('.r28-feed-cta').trigger('click')
    expect(wrapper.find('.r29-timeline-truncated').exists()).toBe(true)
    expect(wrapper.text()).toContain('已截断，仅显示前 200 条')
  })

  it('结算结果页时间线入口可见可点：点击打开抽屉、关闭保持结算态不误 resume', async () => {
    const { wrapper, eng, renderer } = await mountWithFeed()
    eng.timeline = [event(1, 9, 77)]
    eng.winAtStep = 1
    renderer.loop!(TICK)
    await flushPromises()
    // 结果 sheet 必须渲染出独立入口（非战斗 feed CTA）
    const resultCta = wrapper.find('.r29-result-timeline-cta')
    expect(resultCta.exists()).toBe(true)
    expect(resultCta.text()).toContain('查看完整反应时间线 →')
    expect(renderer.paused).toBe(false)
    await resultCta.trigger('click')
    expect(wrapper.find('.r29-timeline-overlay').exists()).toBe(true)
    expect(wrapper.find('.r29-timeline-row').exists()).toBe(true)
    expect(wrapper.text()).toContain('77.0')
    // 结算态打开不得暂停，关闭不得 resume
    expect(renderer.paused).toBe(false)
    await wrapper.find('.r29-timeline-close').trigger('click')
    expect(wrapper.find('.r29-timeline-overlay').exists()).toBe(false)
    expect(renderer.paused).toBe(false)
  })

  it('结算后仍可打开抽屉，关闭时不误恢复战斗', async () => {
    const { wrapper, eng, renderer } = await mountWithFeed()
    eng.timeline = [event(1, 9, 77)]
    eng.winAtStep = 1
    renderer.loop!(TICK)
    await flushPromises()
    expect(renderer.paused).toBe(false)
    await wrapper.find('.r28-feed-cta').trigger('click')
    expect(wrapper.find('.r29-timeline-overlay').exists()).toBe(true)
    expect(renderer.paused).toBe(false)
    await wrapper.find('.r29-timeline-close').trigger('click')
    expect(renderer.paused).toBe(false)
  })
})

describe('battle.vue 战斗中断 token 自动兜底（C14）', () => {
  const SNAPSHOT_KEY = 'lyp_battle_token_snapshot'

  function seedSnapshot(overrides: Record<string, unknown> = {}) {
    um.mock.setStorageSync(
      SNAPSHOT_KEY,
      JSON.stringify({
        schema_version: 1,
        token_id: 909,
        seed: '999',
        expires_at: new Date(Date.now() + 600_000).toISOString(),
        level_id: 3,
        level: makeLevel(),
        build: { skills: [{ skillId: 1, slot: 0 }], active_slots: 5 },
        extra_base_hp: 0,
        ...overrides,
      }),
    )
  }

  it('开局成功后写入 token 快照；结算成功即清除', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const raw = um.storage.get(SNAPSHOT_KEY)
    expect(raw, '开局后必须有快照').toBeTruthy()
    const snap = JSON.parse(raw as string)
    expect(snap.token_id).toBe(77)
    expect(snap.seed).toBe('12345')
    expect(snap.level_id).toBe(3)

    FakeEngine.instances[0]!.winAtStep = 1
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()
    expect(mockApi.settleBattle).toHaveBeenCalled()
    expect(um.storage.has(SNAPSHOT_KEY), '结算成功后必须清快照').toBe(false)
  })

  it('有未过期同关快照 → 恢复该 token，不重复调用 startBattle（不再扣体力）', async () => {
    seedSnapshot()
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)

    expect(mockApi.startBattle, '恢复路径绝不能二次申请凭证').not.toHaveBeenCalled()
    const eng = FakeEngine.instances[0]!
    expect(eng.options.seed, '必须沿用快照 seed').toBe(999n)
    expect(um.storage.has(SNAPSHOT_KEY)).toBe(false)
  })

  it('快照关卡不匹配 / 已过期 / 旧版本 → 忽略并走正常开局（重新扣体力）', async () => {
    for (const bad of [
      { level_id: 2 },
      { expires_at: new Date(Date.now() - 1000).toISOString() },
      { schema_version: 0 },
    ]) {
      mockApi.startBattle.mockClear()
      seedSnapshot(bad)
      const Battle = await loadPage()
      const { wrapper } = mountPage(Battle)
      await setupDone(wrapper)
      expect(mockApi.startBattle, `无效快照 ${JSON.stringify(bad)} 应正常开局`).toHaveBeenCalledTimes(1)
      expect(FakeEngine.instances[0]!.options.seed).toBe(12345n)
    }
  })

  it('放弃成功后清除快照，避免二次恢复已退体力的 token', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    expect(um.storage.has(SNAPSHOT_KEY)).toBe(true)
    um.mock.showModal.mockImplementation((opts: any) => { opts.success?.({ confirm: true }) })
    await wrapper.find('.abandon-btn').trigger('click')
    await flushPromises()
    expect(mockApi.abandonBattle).toHaveBeenCalledWith(77)
    expect(um.storage.has(SNAPSHOT_KEY)).toBe(false)
  })

  it('onUnload 不清除未结算快照，留给下次进页面恢复', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    FakeEngine.instances[0]!.winAtStep = Infinity // 别触发结算
    triggerUniHook(wrapper.vm, 'onUnload')
    await flushPromises()
    expect(um.storage.has(SNAPSHOT_KEY), '未结算卸载必须保留快照').toBe(true)
  })
})

// t311（H1）：扣费之后、战斗真正开始之前的体力退款。
// 口径来自 t313 验收卡：P1/P2/P3 主路径 + I1-I5 不变量 + 存储不可用。
describe('battle.vue 扣费后未开局退款（t311）', () => {
  const SNAPSHOT_KEY = 'lyp_battle_token_snapshot'
  const snapshot = (): any => {
    const raw = um.storage.get(SNAPSHOT_KEY)
    return raw ? JSON.parse(raw) : null
  }
  const defer = <T,>() => {
    let resolve!: (v: T) => void
    let reject!: (e: unknown) => void
    const promise = new Promise<T>((res, rej) => {
      resolve = res
      reject = rej
    })
    return { promise, resolve, reject }
  }

  it('P1 扣费后立即卸载：按 pending 快照退体力一次并刷新钱包', async () => {
    const start = defer<any>()
    mockApi.startBattle.mockReturnValueOnce(start.promise as any)
    const Battle = await loadPage()
    const { wrapper, store } = mountPage(Battle)
    triggerUniHook(wrapper.vm, 'onLoad', { level: '3' })
    await flushPromises() // 登录完成，setup 停在 startBattle
    store.wallet.energy = 6 // 扣费后的旧读数
    triggerUniHook(wrapper.vm, 'onUnload')
    await flushPromises()
    expect(mockApi.abandonBattle, 'token 还没到手，不应已经退款').not.toHaveBeenCalled()
    start.resolve(startBattleResp)
    await flushPromises()
    expect(mockApi.startBattle).toHaveBeenCalledTimes(1)
    expect(mockApi.abandonBattle).toHaveBeenCalledWith(77)
    expect(mockApi.abandonBattle).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchWallet).toHaveBeenCalled()
    expect(store.wallet.energy, '退款后钱包必须是服务端新值，不是扣费后的旧值').toBe(30)
    expect(um.storage.has(SNAPSHOT_KEY), '退款成功后不得留下快照').toBe(false)
  })

  it('P2 扣费后初始化抛错：退款一次、错误提示仍在', async () => {
    FakeEngine.throwOnConstruct = true
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    expect(mockApi.startBattle).toHaveBeenCalledTimes(1)
    expect(mockApi.abandonBattle).toHaveBeenCalledWith(77)
    expect(mockApi.abandonBattle).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchWallet).toHaveBeenCalled()
    expect(um.storage.has(SNAPSHOT_KEY)).toBe(false)
    expect(wrapper.text()).toContain('引擎初始化失败')
  })

  it('P3 未装备技能：退款一次，提示仍上屏', async () => {
    equippedFromSnapshotMock.mockReturnValueOnce([] as any)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    expect(mockApi.startBattle).toHaveBeenCalledTimes(1)
    expect(mockApi.abandonBattle).toHaveBeenCalledWith(77)
    expect(mockApi.abandonBattle).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchWallet).toHaveBeenCalled()
    expect(um.storage.has(SNAPSHOT_KEY)).toBe(false)
    expect(wrapper.text()).toContain('未装备任何技能')
  })

  it('I1 重复卸载：并发退款只发一次请求', async () => {
    const start = defer<any>()
    const abandon = defer<any>()
    mockApi.startBattle.mockReturnValueOnce(start.promise as any)
    mockApi.abandonBattle.mockReturnValueOnce(abandon.promise as any)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    triggerUniHook(wrapper.vm, 'onLoad', { level: '3' })
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onUnload')
    start.resolve(startBattleResp)
    await flushPromises() // 退款请求已发出但未完成
    triggerUniHook(wrapper.vm, 'onUnload')
    await flushPromises()
    expect(mockApi.abandonBattle).toHaveBeenCalledTimes(1)
    abandon.resolve({ refunded_energy: 6, abandoned: true })
    await flushPromises()
    expect(um.storage.has(SNAPSHOT_KEY)).toBe(false)
  })

  it('I2 退款后再进页面：不恢复已退款 token，新局重新申请', async () => {
    equippedFromSnapshotMock.mockReturnValueOnce([] as any)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    expect(mockApi.abandonBattle).toHaveBeenCalledTimes(1)
    // 同一模块实例再挂载一次：快照已清 → 必须重新 startBattle，不能复用已退款 token
    const { wrapper: again } = mountPage(Battle)
    await setupDone(again)
    expect(mockApi.startBattle).toHaveBeenCalledTimes(2)
    expect(mockApi.abandonBattle).toHaveBeenCalledTimes(1)
  })

  it('I3 退款失败不丢 token：保留快照，下次卸载重试成功', async () => {
    mockApi.abandonBattle.mockRejectedValueOnce(new Error('network'))
    equippedFromSnapshotMock.mockReturnValueOnce([] as any)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    expect(mockApi.abandonBattle).toHaveBeenCalledTimes(1)
    expect(um.storage.has(SNAPSHOT_KEY), '退款失败必须保留快照').toBe(true)
    expect(snapshot().pending).toBe(true)
    triggerUniHook(wrapper.vm, 'onUnload')
    await flushPromises()
    expect(mockApi.abandonBattle).toHaveBeenCalledTimes(2)
    expect(um.storage.has(SNAPSHOT_KEY)).toBe(false)
  })

  it('I4 retryStart 净扣费不超过一次：先退款再重新扣费', async () => {
    equippedFromSnapshotMock.mockReturnValueOnce([] as any)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    expect(mockApi.startBattle).toHaveBeenCalledTimes(1)
    expect(mockApi.abandonBattle).toHaveBeenCalledTimes(1)
    const retry = wrapper.findAll('.btn').find((b: any) => b.text().includes('重试'))
    expect(retry, '失败后应有重试按钮').toBeTruthy()
    await retry!.trigger('click')
    await flushPromises()
    expect(mockApi.startBattle).toHaveBeenCalledTimes(2)
    const abandonOrder = mockApi.abandonBattle.mock.invocationCallOrder[0]
    const secondStartOrder = mockApi.startBattle.mock.invocationCallOrder[1]
    expect(abandonOrder).toBeLessThan(secondStartOrder)
  })

  it('I5 恢复路径不退不扣（既有行为不变）', async () => {
    const seeded = {
      schema_version: 1,
      token_id: 55,
      seed: '999',
      expires_at: new Date(Date.now() + 60_000).toISOString(),
      level_id: 3,
      level: makeLevel(),
      build: { skills: [], active_slots: 5 },
    }
    um.storage.set(SNAPSHOT_KEY, JSON.stringify(seeded))
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    expect(mockApi.startBattle).not.toHaveBeenCalled()
    expect(mockApi.abandonBattle).not.toHaveBeenCalled()
    expect(um.storage.has(SNAPSHOT_KEY)).toBe(false)
  })

  it('存储不可用不阻断开局（快照写失败只是没有退款兜底）', async () => {
    const orig = um.mock.setStorageSync.getMockImplementation()!
    um.mock.setStorageSync.mockImplementation((key: string, value: string) => {
      if (key === SNAPSHOT_KEY) throw new Error('quota exceeded')
      orig(key, value)
    })
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    expect(FakeEngine.instances.length).toBe(1)
    expect(wrapper.text()).not.toContain('引擎初始化失败')
  })
})

// t324：retryStart 先同步置位 starting 保证单飞；setup 在登录失败分支
// 早退（发生在 try/finally 之前）时必须复位，否则重试按钮永久卡死。
describe('battle.vue retryStart 早退复位（t324）', () => {
  it('登录失败早退后 starting 复位、按钮可再点，且不重复扣体力', async () => {
    mockApi.guestLogin.mockRejectedValue(new Error('登录失败'))
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const findRetry = () => wrapper.findAll('.btn').find((b: any) => b.text().includes('重试'))
    expect(findRetry(), '失败后应有重试按钮').toBeTruthy()

    const loginCallsBefore = mockApi.guestLogin.mock.calls.length
    // 连点两下：同步置位让第二下被单飞挡掉，只跑一轮 setup
    ;(wrapper.vm as any).retryStart()
    ;(wrapper.vm as any).retryStart()
    await flushPromises()
    expect(mockApi.guestLogin.mock.calls.length - loginCallsBefore).toBe(1)
    expect(mockApi.startBattle).not.toHaveBeenCalled()
    // RED：登录失败早退没有复位 starting → aria-disabled 卡在 true、再点也无反应
    expect(findRetry()!.attributes('aria-disabled'), '登录失败早退后必须复位 starting').toBe('false')

    // 复位后再点一次（这次登录成功）→ 正常开局，只申请一次凭证
    mockApi.guestLogin.mockResolvedValue({
      access_token: 'a',
      refresh_token: 'r',
      expires_at: '',
      user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
    } as any)
    mockApi.startBattle.mockResolvedValue(startBattleResp as any)
    ;(wrapper.vm as any).retryStart()
    await flushPromises()
    expect(mockApi.startBattle).toHaveBeenCalledTimes(1)
    expect(FakeEngine.instances.length).toBe(1)
  })
})

// t341：onLoad 入口直接 await setup()；setup 在 try 之前抛错时同样不能
// 留下未处理的 rejection，错误要上屏、重试按钮可用。
describe('battle.vue onLoad 入口 pre-try 拒绝兜底（t341）', () => {
  it('初始加载同步抛错：错误上屏、重试可用、无 unhandled rejection', async () => {
    const origInfo = um.mock.getSystemInfoSync.getMockImplementation()
    um.mock.getSystemInfoSync.mockImplementation(() => {
      throw new Error('系统信息不可用')
    })
    const unhandled: unknown[] = []
    const onUnhandled = (e: unknown) => {
      unhandled.push(e)
    }
    process.on('unhandledRejection', onUnhandled)
    try {
      const Battle = await loadPage()
      const { wrapper } = mountPage(Battle)
      triggerUniHook(wrapper.vm, 'onLoad', { level: '3' })
      await flushPromises()
      await new Promise((r) => setImmediate(r))
      expect(wrapper.text()).toContain('系统信息不可用')
      const retry = wrapper.findAll('.btn').find((b: any) => b.text().includes('重试'))
      expect(retry, '失败后应有重试按钮').toBeTruthy()
      expect(retry!.attributes('aria-disabled')).toBe('false')
      expect(unhandled, '不得留下未处理的 rejection').toHaveLength(0)

      // 重试确实可用：系统信息恢复后再点一次 → 正常开局
      um.mock.getSystemInfoSync.mockImplementation(origInfo!)
      await retry!.trigger('click')
      await flushPromises()
      expect(FakeEngine.instances.length).toBe(1)
    } finally {
      process.off('unhandledRejection', onUnhandled)
    }
  })
})

// t337：setup 在自身 try 之前抛错（如同步取系统信息直接抛）时，retryStart 不能
// 留下未处理的 rejection，且错误必须上屏、starting 复位。
describe('battle.vue retryStart 同步抛错兜底（t337）', () => {
  it('setup 同步抛错：错误上屏、starting 复位、无 unhandled rejection', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const unhandled: unknown[] = []
    const onUnhandled = (e: unknown) => {
      unhandled.push(e)
    }
    process.on('unhandledRejection', onUnhandled)
    try {
      // setup 第一行就同步取系统信息；这里让它抛，模拟平台异常
      um.mock.getSystemInfoSync.mockImplementation(() => {
        throw new Error('系统信息不可用')
      })
      ;(wrapper.vm as any).retryStart()
      await flushPromises()
      await new Promise((r) => setImmediate(r))
      expect(wrapper.text()).toContain('系统信息不可用')
      const retry = wrapper.findAll('.btn').find((b: any) => b.text().includes('重试'))
      expect(retry!.attributes('aria-disabled')).toBe('false')
      expect(unhandled, '不得留下未处理的 rejection').toHaveLength(0)
    } finally {
      process.off('unhandledRejection', onUnhandled)
    }
  })
})

// t317 曾要求「结算 404 重取凭证」落 pending 快照以便退款兜底；
// t384 起 404 不再重取凭证（重取会二次扣体力并必然 422），
// 改为同 token 原地重报，相关 S1-S3 用例已随行为一并移除。

// t319：引擎已建成并开始运行后，快照必须已转「战斗中」（非 pending）。
// 此窗口（getCanvas 未就位）卸载不能再走未开局退款，否则与「战斗已开始、
// 卸载应保留快照以便恢复」的语义相反。
describe('battle.vue 引擎建成后的快照语义（t319）', () => {
  const SNAPSHOT_KEY = 'lyp_battle_token_snapshot'
  const snapshot = (): any => {
    const raw = um.storage.get(SNAPSHOT_KEY)
    return raw ? JSON.parse(raw) : null
  }

  it('引擎建成但画布未就位时卸载：不退款、快照保留为战斗中', async () => {
    let fieldsCb: ((res: any) => void) | null = null
    mockQueryChain({
      onFields: (cb: (res: any) => void) => {
        fieldsCb = cb
      },
    })
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    triggerUniHook(wrapper.vm, 'onLoad', { level: '3' })
    await flushPromises()
    // 引擎已构造并 start()，setup 停在 getCanvas 的查询回调上
    expect(FakeEngine.instances.length).toBe(1)
    expect(fieldsCb, '应已发出画布查询').toBeTruthy()
    triggerUniHook(wrapper.vm, 'onUnload')
    await flushPromises()
    expect(mockApi.abandonBattle, '战斗已开始，卸载不得按未开局退款').not.toHaveBeenCalled()
    expect(snapshot()?.token_id).toBe(77)
    expect(snapshot()?.pending, '引擎建成后快照必须是「战斗中」').toBe(false)
    // 让挂起的画布查询收尾，避免未完成的 await 影响后续用例
    fieldsCb!({ node: { getContext: () => ({}) }, width: 375, height: 419 })
    await flushPromises()
  })
})

// t312：H2 键盘可达 / H3 加载反馈 / H4 暂停层叠 / H5 重试渲染。
describe('battle.vue t312 键盘可达与加载反馈', () => {
  const pressEnter = (el: any) => el.trigger('keydown', { key: 'Enter' })
  const defer = <T,>() => {
    let resolve!: (v: T) => void
    let reject!: (e: unknown) => void
    const promise = new Promise<T>((res, rej) => {
      resolve = res
      reject = rej
    })
    return { promise, resolve, reject }
  }

  it('H2 倍速档位可用键盘切换', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const chip = wrapper.findAll('.speed-chip')[1]!
    expect(chip.attributes('tabindex')).toBe('0')
    await pressEnter(chip)
    expect(FakeRenderer.instances[0]!.speed).toBe(2)
  })

  it('H2 暂停与继续可用键盘操作', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const pause = wrapper.find('.pause-btn')
    expect(pause.attributes('tabindex')).toBe('0')
    await pressEnter(pause)
    expect(wrapper.find('.pause-overlay').exists()).toBe(true)
    await wrapper.find('.pause-go').trigger('keydown', { key: ' ' })
    expect(wrapper.find('.pause-overlay').exists()).toBe(false)
  })

  it('H2 手牌与弃牌可用键盘操作（弃牌不冒泡成装备）', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    eng.cardAtStep = 1
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()
    const card = wrapper.find('.hand-card')
    expect(card.attributes('tabindex')).toBe('0')
    await pressEnter(card)
    expect(eng.taken).toEqual(['c1'])
    await pressEnter(wrapper.find('.hand-card .dim'))
    expect(eng.discarded).toEqual(['c1'])
    expect(eng.taken, '弃牌不得冒泡成装备').toEqual(['c1'])
  })

  it('H2 音效开关与放弃按钮可用键盘触发', async () => {
    um.mock.showModal.mockImplementation((opts: any) => opts.success?.({ confirm: false }))
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    await pressEnter(wrapper.find('.mute-chip'))
    expect(wrapper.find('.mute-chip').attributes('aria-label')).toBe('取消静音')
    await pressEnter(wrapper.find('.abandon-btn'))
    expect(um.mock.showModal).toHaveBeenCalledTimes(1)
  })

  it('H2 结算面板按钮可用键盘触发跳转', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    FakeEngine.instances[0]!.winAtStep = 1
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()
    const again = wrapper.findAll('.btn').find((b) => b.text().includes('再来一局'))!
    expect(again, '结算成功后应有「再来一局」').toBeTruthy()
    expect(again.attributes('tabindex')).toBe('0')
    await pressEnter(again)
    expect(um.mock.redirectTo).toHaveBeenCalledWith(
      expect.objectContaining({ url: '/pages/battle/battle?level=3' }),
    )
  })

  it('t471 结算「再来一局」体力不足时留在结算页并提示差额，不跳去重复扣体力', async () => {
    const Battle = await loadPage()
    const { wrapper, store } = mountPage(Battle)
    await setupDone(wrapper)
    FakeEngine.instances[0]!.winAtStep = 1
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()
    const again = wrapper.findAll('.btn').find((b) => b.text().includes('再来一局'))!
    expect(again, '结算成功后应有「再来一局」').toBeTruthy()
    // 结算后真实钱包只剩 2 体力，低于本关 energy_cost 6
    store.wallet.energy = 2
    um.mock.showToast.mockClear()
    await pressEnter(again)
    expect(um.mock.showToast).toHaveBeenCalledWith({
      title: energyGateFeedback(6, 2).text,
      icon: 'none',
    })
    expect(um.mock.redirectTo, '体力不足不得跳到新战斗页重复扣体力').not.toHaveBeenCalled()
    expect(wrapper.text()).toContain('再来一局')
  })

  it('H3 开局请求在途显示加载态，完成后消失', async () => {
    const start = defer<any>()
    mockApi.startBattle.mockReturnValueOnce(start.promise as any)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    triggerUniHook(wrapper.vm, 'onLoad', { level: '3' })
    await flushPromises()
    expect(wrapper.text()).toContain('正在进入战斗')
    start.resolve(startBattleResp)
    await flushPromises()
    expect(wrapper.text()).not.toContain('正在进入战斗')
  })

  it('H3 重试按钮单飞：连点只发起一次 setup', async () => {
    mockApi.startBattle.mockRejectedValueOnce(new Error('网络错误'))
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    expect(wrapper.text()).toContain('网络错误')
    const start = defer<any>()
    mockApi.startBattle.mockReturnValueOnce(start.promise as any)
    const retry = wrapper.findAll('.btn').find((b) => b.text().includes('重试'))!
    retry.trigger('click')
    retry.trigger('click')
    await flushPromises()
    expect(mockApi.startBattle).toHaveBeenCalledTimes(2)
    start.resolve(startBattleResp)
    await flushPromises()
  })

  it('H3 结算期间显示结算状态，完成后消失', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const settle = defer<any>()
    mockApi.settleBattle.mockReturnValueOnce(settle.promise as any)
    FakeEngine.instances[0]!.winAtStep = 1
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()
    expect(wrapper.text()).toContain('正在结算')
    settle.resolve({ win: true, stars: 3, score: 555, loot: {} })
    await flushPromises()
    expect(wrapper.text()).not.toContain('正在结算')
  })

  it('H4 暂停遮罩只盖战场，HUD 信息条不被遮挡', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    await wrapper.find('.pause-btn').trigger('click')
    expect(wrapper.find('.pause-overlay').exists()).toBe(true)
    expect(wrapper.find('.canvas-stage .pause-overlay').exists(), '遮罩应限制在战场区域').toBe(true)
    expect(wrapper.find('.overlay-top .pause-overlay').exists()).toBe(false)
    expect(wrapper.find('.overlay-top').exists()).toBe(true)
    await wrapper.find('.pause-go').trigger('click')
    expect(wrapper.find('.pause-overlay').exists()).toBe(false)
  })

  it('H5 重试渲染成功：恢复画布，不重新申请凭证/不重复扣体力', async () => {
    mockQueryNode(null)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    expect(wrapper.text()).toContain('画布暂不可用')
    mockQueryNode({ getContext: () => ({}) })
    await wrapper.find('.mode-retry').trigger('click')
    await flushPromises()
    expect(wrapper.text()).not.toContain('画布暂不可用')
    expect(FakeRenderer.instances.length).toBe(1)
    expect(mockApi.startBattle).toHaveBeenCalledTimes(1)
    expect(mockApi.abandonBattle).not.toHaveBeenCalled()
  })

  it('H5 重试仍失败：降级时钟只有一条，且不重新扣体力', async () => {
    mockQueryNode(null)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    const eng = FakeEngine.instances[0]!
    eng.winAtStep = Infinity
    await wrapper.find('.mode-retry').trigger('click')
    await flushPromises()
    const before = eng.stepCount
    vi.advanceTimersByTime(TICK)
    expect(eng.stepCount - before, '失败重试后只能有一条降级定时器').toBe(1)
    expect(mockApi.startBattle).toHaveBeenCalledTimes(1)
    expect(mockApi.abandonBattle).not.toHaveBeenCalled()
  })

  it('H5 连点重试渲染只重建一次', async () => {
    mockQueryNode(null)
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    mockQueryNode({ getContext: () => ({}) })
    const retry = wrapper.find('.mode-retry')
    retry.trigger('click')
    retry.trigger('click')
    await flushPromises()
    expect(FakeRenderer.instances.length).toBe(1)
  })
})

// t380：选牌 sheet 是预期模态（t312 H6 结论不变）——补 dialog 语义、焦点闭环与反馈播报。
describe('battle.vue t380 选牌模态焦点与播报', () => {
  /** 进入选牌界面：第 1 次 step 发牌（FakeEngine.cardAtStep=1，winAtStep 设为不终局）。 */
  async function enterCardSelect() {
    const eng = FakeEngine.instances[0]!
    eng.winAtStep = Infinity
    FakeRenderer.instances[0]!.loop!(TICK)
    await flushPromises()
    return eng
  }

  it('选牌 sheet 具 dialog 语义，打开时焦点移入首张手牌', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    const detach = attachForFocus(wrapper)
    try {
      await setupDone(wrapper)
      await enterCardSelect()
      const sheet = wrapper.find('.sheet')
      expect(sheet.exists()).toBe(true)
      expect(sheet.attributes('role'), '选牌 sheet 是模态对话框').toBe('dialog')
      expect(sheet.attributes('aria-modal')).toBe('true')
      expect(sheet.attributes('aria-label'), '选牌 sheet 标签须精确').toBe('选牌：这一波给你 3 张卡')
      expect(sheet.text(), 't404 F1：选牌 sheet 不得多渲染可见 > 文本').not.toContain('>')
      expect(document.activeElement, '打开选牌后焦点须移入首张手牌，不能留在背景')
        .toBe(wrapper.findAll('.hand-card')[0]!.element)
    } finally {
      detach()
    }
  })

  it('选牌反馈是 polite 状态实时区', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    await setupDone(wrapper)
    await enterCardSelect()
    const fb = wrapper.find('.card-choice-feedback')
    expect(fb.exists()).toBe(true)
    expect(fb.attributes('role'), '选牌反馈须可被读屏播报').toBe('status')
    expect(fb.attributes('aria-live')).toBe('polite')
  })

  it('选牌关闭后焦点归还打开前的元素', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    const detach = attachForFocus(wrapper)
    try {
      await setupDone(wrapper)
      const pauseBtn = wrapper.find('.pause-btn').element as HTMLElement
      pauseBtn.focus()
      expect(document.activeElement).toBe(pauseBtn)
      const eng = await enterCardSelect()
      expect(document.activeElement).toBe(wrapper.findAll('.hand-card')[0]!.element)
      // 模拟取牌后引擎离开选牌相位（真实引擎在 takeCard 里推进波次）
      eng.cardAtStep = Infinity
      eng.phase = 'running'
      FakeRenderer.instances[0]!.loop!(TICK)
      await flushPromises()
      expect(wrapper.find('.sheet').exists()).toBe(false)
      expect(document.activeElement, '选牌关闭后焦点须归还打开前的元素').toBe(pauseBtn)
    } finally {
      detach()
    }
  })

  it('t404 F2 打开前元素已脱离文档时，选牌关闭退回暂停按钮', async () => {
    const Battle = await loadPage()
    const { wrapper } = mountPage(Battle)
    const detach = attachForFocus(wrapper)
    const stale = document.createElement('div')
    stale.tabIndex = 0
    document.body.appendChild(stale)
    try {
      await setupDone(wrapper)
      stale.focus()
      expect(document.activeElement).toBe(stale)
      const eng = await enterCardSelect()
      expect(document.activeElement).toBe(wrapper.findAll('.hand-card')[0]!.element)
      // 打开选牌期间原焦点元素被卸载（如 HUD 重渲染）
      stale.remove()
      expect(stale.isConnected).toBe(false)
      eng.cardAtStep = Infinity
      eng.phase = 'running'
      FakeRenderer.instances[0]!.loop!(TICK)
      await flushPromises()
      expect(wrapper.find('.sheet').exists()).toBe(false)
      expect(document.activeElement, '失效焦点须退回暂停按钮，不能掉到 body')
        .toBe(wrapper.find('.pause-btn').element)
    } finally {
      stale.remove()
      detach()
    }
  })
})
