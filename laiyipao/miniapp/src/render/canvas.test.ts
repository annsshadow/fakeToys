// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
﻿/**
 * 渲染层无头冒烟测试。
 *
 * 为什么需要这个：真实浏览器验证受限于"标签页隐藏时 rAF 被冻结、
 * 定时器被节流到 ~1Hz"，无法可靠观察战斗推进；而截图又要求可见窗口。
 * 因此这里用打桩的 CanvasRenderingContext2D 直接驱动渲染层，
 * 验证的是**代码路径正确性**（不抛异常、调用了预期的绘制指令），
 * 而非像素级视觉验证。
 *
 * 打桩记录所有调用，从而能断言"确实画了背景/敌人/弹丸/地形/HUD"。
 */
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest'
import { BattleRenderer, BATTLE_SPEED_STEPS, MAX_BATTLE_SPEED, logicIntervalMs, normalizeSpeed } from './canvas'
import { BattleEngine, TICK_MS } from '../game/engine'
import { defaultAttacker } from '../game/damage'
import type { Enemy, EnemyDef, FloatText, GeneratedLevel, SkillDef } from '../game/types'
import { ELEMENT_COLOR, REACTION_ORDER, type Element } from '../game/elements'

// T601：逻辑时钟与降级绘制定时器统一用可控时钟推进，测试不再真实等待。
// 只接管定时器，不接管 setImmediate（flushPromises 依赖它）与 Date。
beforeEach(() => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval'] })
})
afterEach(() => {
  vi.useRealTimers()
})

/** 打桩的 2D 上下文：记录调用，不做任何实际绘制。 */
class StubContext {
  calls: string[] = []
  /** 每次 fill / fillRect 时的 fillStyle 快照：用于断言走了哪个着色分支 */
  fillStyles: any[] = []
  /** 每次 stroke / strokeRect 时的 strokeStyle 快照 */
  strokeStyles: any[] = []
  /** 每次 fillText 时的 fillStyle 快照（弹窗/飘字的颜色在这里设置） */
  textStyles: any[] = []
  /** 每次 fillText 时的 font 快照（t535 叠层飘字要断言字号阶梯） */
  fonts: string[] = []
  fillStyle: any = '#000'
  strokeStyle: any = '#000'
  lineWidth = 1
  globalAlpha = 1
  font = ''
  textAlign: any = 'left'

  save() { this.calls.push('save') }
  restore() { this.calls.push('restore') }
  translate() {}
  scale() {}
  rotate() { this.calls.push('rotate') }
  setTransform() {}
  clearRect() { this.calls.push('clearRect') }
  fillRect(...a: any[]) {
    this.calls.push(`fillRect:${a[0]},${a[1]},${a[2]},${a[3]}`)
    this.fillStyles.push(this.fillStyle)
  }
  strokeRect() {
    this.calls.push('strokeRect')
    this.strokeStyles.push(this.strokeStyle)
  }
  beginPath() { this.calls.push('beginPath') }
  closePath() { this.calls.push('closePath') }
  moveTo() { this.calls.push('moveTo') }
  lineTo() { this.calls.push('lineTo') }
  arc() { this.calls.push('arc') }
  rect() {}
  fill() {
    this.calls.push('fill')
    this.fillStyles.push(this.fillStyle)
  }
  stroke() {
    this.calls.push('stroke')
    this.strokeStyles.push(this.strokeStyle)
  }
  fillText(t: string) {
    this.calls.push(`fillText:${t}`)
    this.textStyles.push(this.fillStyle)
    this.fonts.push(this.font)
  }
  // 形参必须显式声明（哪怕不用），否则测试里 spread 调用它会被 TS
  // 判为「非元组的 spread 调用」而报错。
  createLinearGradient(_x0: number, _y0: number, _x1: number, _y1: number) {
    return { addColorStop: () => {} }
  }
  createRadialGradient(_x0: number, _y0: number, _r0: number, _x1: number, _y1: number, _r1: number) {
    return { addColorStop: () => {} }
  }
  strokeText(t: string, _x: number, _y: number) {
    this.calls.push(`strokeText:${t}`)
    this.textStyles.push(this.fillStyle)
  }
  measureText(t: string) { return { width: t.length * 6 } }
}

/** 打桩 canvas。返回类型必须显式声明 —— 否则 __ctx.calls 会退化成 any，
 *  级联出大量隐式 any 报错。 */
interface StubCanvas {
  width: number
  height: number
  style: Record<string, string>
  getContext: (type: string) => unknown
  __ctx: StubContext
}

function makeCanvas(): StubCanvas {
  const ctx = new StubContext()
  return {
    width: 750,
    height: 1334,
    style: {},
    getContext: () => ctx,
    __ctx: ctx,
  }
}

const zeroResist = { fire: 0, ice: 0, lightning: 0, corrosion: 0, kinetic: 0 }

const ENEMIES: EnemyDef[] = [
  {
    id: 1, code: 'wanderer', name: '游荡者', category: 'normal',
    hp: 100, speed: 40000, armor: 0, shield_hp: 0, attack: 10, attack_range: 0,
    attack_interval: 0, fly_height: 0, burrow: false, is_boss: false,
    resist: zeroResist, descr: '',
  },
  {
    id: 3, code: 'ironjaw', name: '铁颚精英', category: 'boss',
    hp: 3000, speed: 20000, armor: 200, shield_hp: 800, attack: 30, attack_range: 300,
    attack_interval: 2000, fly_height: 0, burrow: false, is_boss: true,
    resist: zeroResist, descr: '',
  },
]

const SKILLS: SkillDef[] = [
  {
    id: 1, code: 'ember', name: '燃烧弹', family: 'flame', element: 'fire' as Element,
    kind: 'active', descr: '', base_damage: 100, heat_cost: 20, cooldown_ms: 800,
    pierce: 0, aoe_radius: 60, apply_element: 'fire', apply_stacks: 1,
    projectile_speed: 60000, chain: 0, unlock_level: 1,
  },
]

function mkLevel(over: Partial<GeneratedLevel> = {}): GeneratedLevel {
  return {
    id: 1, chapter: 1, name: '渲染测试', seed: '1', base_hp: 1000, wave_count: 1,
    difficulty: 1000, energy_cost: 6, element_cap: 3, armor_permille: 0,
    max_reaction_tier: 2, is_boss: false, star_targets: [100, 200, 300],
    // 理论满分：结算裁剪的上界锚定在它上面（不是 star_targets[2]）
    max_score: 500,
    terrain: [{ kind: 'oil_drum', x: 600, y: 600, param: 50 }],
    waves: [{ wave_index: 0, spawns: [{ enemy_id: 1, count: 3, interval: 50, delay: 0 }] }],
    ...over,
  }
}

function mkEngine(level = mkLevel()): BattleEngine {
  return new BattleEngine({
    level,
    enemies: new Map(ENEMIES.map((e) => [e.id, e])),
    skills: new Map(SKILLS.map((s) => [s.id, s])),
    equipped: [
      {
        skillId: 1, name: '燃烧弹', element: 'fire' as Element, kind: 'active' as const,
        heatCost: 20n, cooldownMs: 800, pierce: 0, aoeRadius: 60, baseDamage: 100n,
        applyElement: 'fire' as Element, applyStacks: 1n, projectileSpeed: 60000,
        chain: 0, slot: 0, cooldownRemaining: 0,
      },
    ],
    attacker: defaultAttacker(),
    seed: 4242,
  })
}

describe('BattleRenderer 无头渲染', () => {
  let canvas: StubCanvas

  beforeEach(() => {
    canvas = makeCanvas()
  })

  /** BattleRenderer 的构造签名收 HTMLCanvasElement；桩只需结构兼容即可 */
  function makeRenderer(engine: BattleEngine): BattleRenderer {
    return new BattleRenderer(canvas as unknown as HTMLCanvasElement, engine)
  }

  it('构造后能取到 2D 上下文并计算视口', () => {
    const e = mkEngine()
    const r = makeRenderer(e)
    r.setViewport(375, 667)
    // 视口由 CSS 尺寸决定，不应被 dpr 后的像素尺寸影响
    expect(r).toBeTruthy()
    canvas.__ctx.calls.length = 0
  })

  it('draw() 不抛异常，且画了背景与 HUD', () => {
    const e = mkEngine()
    const r = makeRenderer(e)
    e.start()
    for (let i = 0; i < 60; i++) r.handleEvents(e.step())

    canvas.__ctx.calls.length = 0
    expect(() => r.draw(TICK_MS)).not.toThrow()

    const calls: string[] = canvas.__ctx.calls
    // fillRect 带坐标参数，判定用前缀匹配
    expect(calls.some((c) => c.startsWith('fillRect'))).toBe(true) // 背景与血条
    expect(calls.some((c) => c.startsWith('fillText:'))).toBe(true) // HUD 文字
  })

  it('敌人存活时会绘制敌人形状与血条', () => {
    const e = mkEngine()
    const r = makeRenderer(e)
    e.start()
    for (let i = 0; i < 60; i++) e.step()
    expect(e.enemies.length).toBeGreaterThan(0)

    canvas.__ctx.calls.length = 0
    r.draw(TICK_MS)
    const calls = canvas.__ctx.calls
    expect(calls).toContain('arc') // 普通敌人是圆形
    expect(calls).toContain('beginPath')
  })

  it('BOSS 存活时绘制八边形（moveTo + lineTo 多次）', () => {
    const e = mkEngine(
      mkLevel({
        waves: [{ wave_index: 0, spawns: [{ enemy_id: 3, count: 1, interval: 0, delay: 0 }] }],
      }),
    )
    const r = makeRenderer(e)
    e.start()
    for (let i = 0; i < 40; i++) e.step()
    expect(e.enemies.some((x) => x.isBoss)).toBe(true)

    canvas.__ctx.calls.length = 0
    r.draw(TICK_MS)
    // 八边形 = 8 次 lineTo
    const lineToCount = canvas.__ctx.calls.filter((c: string) => c === 'lineTo').length
    expect(lineToCount).toBeGreaterThanOrEqual(8)
  })

  it('地形会被绘制（油桶是圆）', () => {
    const e = mkEngine()
    const r = makeRenderer(e)
    e.start()
    e.step()
    canvas.__ctx.calls.length = 0
    r.draw(TICK_MS)
    expect(canvas.__ctx.calls).toContain('arc')
  })

  it('弹丸存在时会绘制拖尾（createLinearGradient）', () => {
    const e = mkEngine()
    const r = makeRenderer(e)
    e.start()
    // 推进到有弹丸在飞
    for (let i = 0; i < 200 && e.projectiles.length === 0; i++) e.step()

    let sawGradient = false
    const origCreate = canvas.__ctx.createLinearGradient.bind(canvas.__ctx)
    canvas.__ctx.createLinearGradient = (x0, y0, x1, y1) => {
      sawGradient = true
      return origCreate(x0, y0, x1, y1)
    }
    r.draw(TICK_MS)
    if (e.projectiles.length > 0) {
      expect(sawGradient).toBe(true)
    }
  })

  it('反应事件会生成弹字', () => {
    const e = mkEngine()
    const r = makeRenderer(e)
    e.start()
    for (let i = 0; i < 400; i++) r.handleEvents(e.step())

    canvas.__ctx.calls.length = 0
    r.draw(TICK_MS)
    // 弹字会出现在 fillText 中
    const texts: string[] = canvas.__ctx.calls
      .filter((c) => c.startsWith('fillText:'))
      .map((c) => c.slice(10))
    expect(texts.length).toBeGreaterThan(0)
  })

  it('start 可重复调用而不叠加定时器，stop 后不再推进', async () => {
    const e = mkEngine()
    const r = makeRenderer(e)
    e.start()
    let steps = 0
    r.start(() => { steps++ })
    r.start(() => { steps++ })
    await vi.advanceTimersByTimeAsync(TICK_MS * 5)
    const afterStart = steps
    expect(afterStart).toBeGreaterThan(0)
    // 5 个 tick 窗口内不应因叠加而异常高频
    expect(afterStart).toBeLessThanOrEqual(8)

    r.stop()
    const afterStop = steps
    await vi.advanceTimersByTimeAsync(TICK_MS * 3)
    expect(steps).toBe(afterStop) // stop 后不再推进
  })

  // ── 暂停 / 恢复（2026-10-23）──────────────────────────────────────
  // 加暂停的直接动因是「切后台回来战斗已经推进了一段」——
  // 逻辑时钟是 setInterval，与页面可见性无关（当初为了后台也能跑逻辑刻意做的）。
  // 副作用是「切后台会怎样」取决于平台对后台定时器的处置，未定义。

  it('pause 后不再推进；resume 后继续推进', async () => {
    const e = mkEngine()
    const r = makeRenderer(e)
    e.start()
    let steps = 0
    r.start(() => { steps++ })
    await vi.advanceTimersByTimeAsync(TICK_MS * 3)
    expect(steps).toBeGreaterThan(0)

    r.pause()
    expect(r.isPaused()).toBe(true)
    const afterPause = steps
    await vi.advanceTimersByTimeAsync(TICK_MS * 4)
    expect(steps).toBe(afterPause) // 暂停期间一步都不走

    r.resume()
    expect(r.isPaused()).toBe(false)
    await vi.advanceTimersByTimeAsync(TICK_MS * 3)
    expect(steps).toBeGreaterThan(afterPause) // 恢复后继续
    r.stop()
  })

  it('暂停期间换挡不重建时钟（否则会留下野定时器，战斗在"已暂停"下继续跑）', async () => {
    const e = mkEngine()
    const r = makeRenderer(e)
    e.start()
    let steps = 0
    r.start(() => { steps++ })
    await vi.advanceTimersByTimeAsync(TICK_MS * 2)

    r.pause()
    const afterPause = steps
    // 暂停中换挡：只记档位
    r.setSpeed(4)
    expect(r.getSpeed()).toBe(4)
    await vi.advanceTimersByTimeAsync(TICK_MS * 4)
    expect(steps).toBe(afterPause) // 换挡没有把时钟偷偷重启

    // 恢复后按新档位跑（间隔更短，同样墙钟内步数更多）
    r.resume()
    await vi.advanceTimersByTimeAsync(TICK_MS * 4)
    expect(steps).toBeGreaterThan(afterPause)
    r.stop()
  })

  it('暂停不改变「elapsedMs = tick × TICK_MS」—— 回放哈希不受暂停影响的结构性判据', async () => {
    // 结算上报的 duration_ms 由 elapsedMs 推出，而 elapsedMs 只在 step() 内
    // 随 tick 同步自增。暂停只要**不 step**，两者就一起冻住 ——
    // 于是「暂停 5 秒再结算」与「不暂停直接结算」的 duration 完全一致。
    //
    // 若将来有人「贴心地」把暂停期间的墙钟时间补进 elapsedMs，
    // 这条断言会立刻红；而线上症状是所有暂停过的战报都无法被重放验证。
    const e = mkEngine()
    const r = makeRenderer(e)
    e.start()
    r.start(() => { e.step() })

    await vi.advanceTimersByTimeAsync(TICK_MS * 4)
    const t1 = e.tick
    expect(t1).toBeGreaterThan(0)
    expect(e.elapsedMs).toBe(t1 * TICK_MS)

    r.pause()
    await vi.advanceTimersByTimeAsync(TICK_MS * 5)
    expect(e.tick).toBe(t1) // 暂停期间一步都不走
    expect(e.elapsedMs).toBe(t1 * TICK_MS) // 时长也没被补进去

    r.resume()
    await vi.advanceTimersByTimeAsync(TICK_MS * 3)
    expect(e.tick).toBeGreaterThan(t1)
    expect(e.elapsedMs).toBe(e.tick * TICK_MS) // 恢复后仍严格同步
    r.stop()
  })

  it('pause 取消 rAF 帧循环，resume 重新注册（否则画面冻住却仍在每帧重绘）', () => {
    // 这是「停两条时钟」里**绘制那一半**的判据。
    // 4 条既有暂停用例全部只数逻辑回调，删掉 pause() 里的
    // cancelAnimationFrame / clearInterval(drawTimer) 两块，它们全绿 ——
    // 而症状是「画面冻在最后一帧但 rAF 仍在跑」，中低端机上白烧 GPU。
    const frames: Array<(ts: number) => void> = []
    vi.stubGlobal('requestAnimationFrame', (cb: (ts: number) => void) => {
      frames.push(cb)
      return frames.length as unknown as number
    })
    const cancelSpy = vi.fn()
    vi.stubGlobal('cancelAnimationFrame', cancelSpy)

    const r = makeRenderer(fakeEngine())
    r.start(() => {})
    expect(frames.length).toBe(1)

    r.pause()
    expect(cancelSpy).toHaveBeenCalledTimes(1) // 帧回调被取消

    r.resume()
    expect(frames.length).toBe(2) // 重新注册了一帧
    r.stop()
    vi.unstubAllGlobals()
  })

  it('暂停期间换的档位在 resume 后生效（否则「暂停中改成 4×」会静默丢失）', async () => {
    // 存在 rAF → 绘制时钟走 rAF，不调 setInterval，
    // 于是 setInterval 的调用全部来自逻辑时钟，可以精确断言间隔。
    vi.stubGlobal('requestAnimationFrame', () => 1 as unknown as number)
    vi.stubGlobal('cancelAnimationFrame', () => {})
    const intervalSpy = vi.spyOn(globalThis, 'setInterval')

    const e = mkEngine()
    const r = makeRenderer(e)
    e.start()
    r.start(() => { e.step() })
    expect(intervalSpy.mock.calls.at(-1)![1]).toBe(logicIntervalMs(1))

    r.pause()
    r.setSpeed(4) // 暂停中换挡：只记档位，不重建时钟
    r.resume()

    const lastDelay = intervalSpy.mock.calls.at(-1)![1]
    expect(lastDelay).toBe(logicIntervalMs(4))
    r.stop()
    intervalSpy.mockRestore()
    vi.unstubAllGlobals()
  })

  it('pause / resume 重复调用是幂等的，stop 会清掉暂停态', async () => {
    const e = mkEngine()
    const r = makeRenderer(e)
    e.start()
    let steps = 0
    r.start(() => { steps++ })
    r.pause()
    r.pause() // 重复暂停：不该抛，也不该改变状态
    expect(r.isPaused()).toBe(true)
    r.resume()
    r.resume() // 重复恢复：不该起两个时钟
    await vi.advanceTimersByTimeAsync(TICK_MS * 4)
    const after = steps
    // 两个时钟叠加会让步数翻倍；这里只要求「正常频率」，不精确断言
    expect(after).toBeGreaterThan(0)
    expect(after).toBeLessThanOrEqual(8)
    r.stop()
    expect(r.isPaused()).toBe(false)
  })

  it('视口随尺寸变化而缩放（横屏/竖屏都应可用）', () => {
    const e = mkEngine()
    const r = makeRenderer(e)
    for (const [w, h] of [[375, 667], [667, 375], [414, 896]] as const) {
      r.setViewport(w, h)
      expect(() => r.draw(TICK_MS)).not.toThrow()
    }
  })

  it('rAF 帧循环每帧重绘并重注册下一帧 —— 链路断裂的症状是画面停在首帧', () => {
    const e = mkEngine()
    const r = makeRenderer(e)
    e.start()

    // 生产（H5 与小程序）走的是 rAF 路径；node 测试环境没有 rAF，
    // 渲染器降级到 drawTimer，所以上面的用例守不住这半条路。
    // 这里装一个可手动驱动的假 rAF，守的是「帧循环本身」：
    //   1. 每帧都要真的 draw（否则画面静止、逻辑照跑）
    //   2. 每帧末尾都要重新注册下一帧（canvas.ts 的
    //      `this.rafId = requestAnimationFrame(frame)`）
    // 第 2 条此前的守卫是零：那行一旦被删或挪到 draw 之前，
    // 无头测试（直接调 draw）与 drawTimer 路径全部照绿，
    // 而真机表现是「战斗在打、画面冻在第一帧」——HUD 靠独立的
    // logicTimer 照样更新，极具迷惑性。
    const pending: Array<(ts: number) => void> = []
    let nextId = 1
    const g = globalThis as unknown as {
      requestAnimationFrame?: unknown
      cancelAnimationFrame?: unknown
    }
    const prevRaf = g.requestAnimationFrame
    const prevCaf = g.cancelAnimationFrame
    g.requestAnimationFrame = (cb: (ts: number) => void) => {
      pending.push(cb)
      return nextId++
    }
    g.cancelAnimationFrame = () => {}

    try {
      r.start(() => {})
      // start() 应当注册首帧
      expect(pending.length).toBe(1)

      const before = canvas.__ctx.calls.length
      // 手动驱动 5 帧。ts 从 1*16 起给非零递增值，
      // 避开 lastTs=0 的初始化帧（dt 会是 0）。
      for (let i = 1; i <= 5; i++) {
        const cb = pending.shift()
        expect(cb, `第 ${i} 帧没有待执行回调 —— 上一帧漏了重新注册`).toBeTruthy()
        cb!(i * 16)
        expect(
          pending.length,
          `第 ${i} 帧执行后没有重新注册下一帧 —— 画面将在此冻结`,
        ).toBeGreaterThanOrEqual(1)
      }

      // 5 帧每帧都产出绘制指令（背景填充至少一次/帧）
      const fills = canvas.__ctx.calls
        .slice(before)
        .filter((c) => c.startsWith('fillRect')).length
      expect(fills).toBeGreaterThanOrEqual(5)
    } finally {
      r.stop()
      g.requestAnimationFrame = prevRaf
      g.cancelAnimationFrame = prevCaf
    }
  })
})

// ==================== 分支覆盖：假引擎直驱 ====================
// 上面一组用真实引擎验证「整体能跑通」；下面一组用手工构造的引擎状态
// 直驱每个绘制分支 —— 冻结/眩晕/护盾/元素层数/地形种类等状态在真实对局
// 里受随机性支配，难以稳定复现，只有手搓状态才能逐分支断言。

/** 只填 BattleRenderer.draw 读取的字段的最小敌人（其余字段给中性值） */
function fakeEnemy(over: Partial<Enemy> = {}): Enemy {
  return {
    uid: 1,
    defId: 1,
    name: '假敌',
    category: 'normal',
    x: 100000n,
    y: 100000n,
    hp: 50n,
    maxHp: 100n,
    shield: 0n,
    armorPermille: 0n,
    flyHeight: 0,
    burrow: false,
    isBoss: false,
    resist: new Map(),
    stacks: new Map(),
    applyElement: () => {},
    speed: 1n,
    attack: 1n,
    attackRange: 0n,
    // 派生缓存字段（出生时由内容表算出，见 types.ts）：这里给 0 射程 /
    // flyHeight=0 对应的那组值，与上面 `attackRange: 0n, flyHeight: 0` 一致。
    attackRangeFixed: 0n,
    attackInterval: 0,
    attackCooldown: 0,
    frozenMs: 0,
    stunnedMs: 0,
    slowedMs: 0,
    amplifyPermille: 0n,
    knockback: 0n,
    armorShredMs: 0,
    armorShredPermille: 0n,
    dead: false,
    spawnProgress: 1,
    hitFlashMs: 0,
    // toFixed(28 + flyHeight*0.1)² ，flyHeight=0 → 28000n²
    hitRadius2: 28000n * 28000n,
    ...over,
  }
}

/** 只填 draw 系列读取的字段的最小引擎（真实引擎的对局随机性在这里不需要） */
function fakeEngine(
  over: Partial<{
    enemies: Enemy[]
    projectiles: unknown[]
    terrains: Array<Record<string, unknown>>
    floats: FloatText[]
    heat: { cap: bigint; heat: bigint; overheated: boolean; overheatRemaining: number }
    skills: Array<Record<string, unknown>>
    baseHp: bigint
    baseHpMax: bigint
    /** 2026-11-17 空间利用轮次新增：cfg（波次面板）/ buffs（局内增益面板）/ score（实时分数） */
    cfg: Record<string, unknown>
    buffs: Record<string, unknown>
    score: number
    elapsedMs: number
    waveIndex: number
  }> = {},
): BattleEngine {
  return {
    enemies: [],
    projectiles: [],
    terrains: [],
    floats: [],
    heat: { cap: 100n, heat: 20n, overheated: false, overheatRemaining: 0 },
    skills: [],
    baseHp: 900n,
    baseHpMax: 1000n,
    waveIndex: 0,
    elapsedMs: 0,
    ...over,
  } as unknown as BattleEngine
}

describe('BattleRenderer 分支覆盖（假引擎直驱绘制分支）', () => {
  let canvas: StubCanvas

  beforeEach(() => {
    canvas = makeCanvas()
  })
  afterEach(() => {
    vi.unstubAllGlobals()
  })

  function makeRenderer(engine: BattleEngine): BattleRenderer {
    return new BattleRenderer(canvas as unknown as HTMLCanvasElement, engine)
  }

  function popupTexts(): string[] {
    return canvas.__ctx.calls
      .filter((c) => c.startsWith('fillText:'))
      .map((c) => c.slice('fillText:'.length))
  }

  it('构造函数拒绝没有 getContext 方法的对象', () => {
    expect(() => new BattleRenderer({ width: 10, height: 10 } as any, mkEngine())).toThrow(
      'BattleRenderer 需要 canvas 元素',
    )
  })

  it('handleEvents：每种事件都按类型弹窗/震动，地形未知种类回退原文', () => {
    const r = makeRenderer(mkEngine())
    r.handleEvents([
      { type: 'reaction', reaction: 'steam_burst', x: 1n, y: 1n, damage: 1n, resisted: false },
      { type: 'reaction', reaction: 'superconduct', x: 2n, y: 2n, damage: 1n, resisted: true },
      { type: 'kill', x: 1n, y: 1n, boss: false },
      { type: 'kill', x: 1n, y: 1n, boss: true },
      { type: 'leak', damage: 5n },
      { type: 'wave_start', index: 1 },
      { type: 'terrain', kind: 'oil_drum', x: 1, y: 1 },
      { type: 'terrain', kind: 'not_a_terrain', x: 1, y: 1 },
      { type: 'overheat' },
      { type: 'won', score: 100, stars: 3 },
      { type: 'lost', score: 0 },
    ])
    r.draw(0)
    const texts = popupTexts()
    expect(texts).toContain('蒸汽爆发')
    expect(texts).toContain('第 2 波')
    expect(texts).toContain('油桶')
    expect(texts).toContain('not_a_terrain') // TERRAIN_NAME 未命中 → ?? 原文
    expect(texts).toContain('过热！')
    expect(texts).toContain('通关 3 星')
    expect(texts).toContain('防线失守')
    // 命中/被抗性两种弹窗色都要出现（resisted 分支；弹窗色在 fillText 时设置）
    expect(canvas.__ctx.textStyles).toContain('#7ee787')
    expect(canvas.__ctx.textStyles).toContain('#8b949e')
  })

  it('applyPresentationCues：hitstop 白闪 + 反应边缘闪只增覆盖层，不改形状计数', () => {
    const r = makeRenderer(mkEngine())
    // 基线帧：无 cue，记录引擎自身绘制的 arc 数
    r.draw(16)
    const baseArc = canvas.__ctx.calls.filter((c) => c === 'arc').length
    canvas.__ctx.calls.length = 0
    canvas.__ctx.fillStyles.length = 0
    // 注入顿帧与反应闪两种 cue
    r.applyPresentationCues([
      { kind: 'hitstop', value: 96, crit: true, advantage: false, element: '', sound: '' },
      { kind: 'reactionFlash', value: 0.6, crit: false, advantage: true, element: 'steam_burst', sound: '' },
    ])
    r.draw(16)

    // 覆盖层只走 fillRect，arc 数与基线相同（不污染既有形状断言）
    expect(canvas.__ctx.calls.filter((c) => c === 'arc').length).toBe(baseArc)
    expect(canvas.__ctx.calls.some((c) => c.startsWith('fillRect'))).toBe(true)
    // 反应边缘闪用反应强调色（非抗性绿），白闪用纯白
    expect(canvas.__ctx.fillStyles).toContain('#ffffff')
    expect(canvas.__ctx.fillStyles).toContain('#7ee787')
  })

  it('t535 ③ damageNumber cue 叠层飘字：连发阶梯缩字，最新一发不被旧值覆盖', () => {
    const r = makeRenderer(mkEngine())
    r.applyPresentationCues([
      { kind: 'damageNumber', value: 35, crit: false, advantage: false, element: '', sound: '' },
      { kind: 'damageNumber', value: 48, crit: true, advantage: false, element: '', sound: '' },
      { kind: 'damageNumber', value: 99, crit: false, advantage: false, element: '', sound: '' },
    ])
    r.draw(16)
    const texts = popupTexts()
    expect(texts).toContain('35')
    expect(texts).toContain('48')
    expect(texts).toContain('99')
    // 字号阶梯：老数字必须缩小上浮（不是三发同大小全叠在一点）
    const fonts = canvas.__ctx.fonts.filter((f) => f.includes('bold'))
    expect(new Set(fonts).size).toBeGreaterThan(1)
  })

  it('t535 ③ damageNumber cue 最多 4 发：溢出丢最旧，不给画布堆黑块', () => {
    const r = makeRenderer(mkEngine())
    r.applyPresentationCues(
      Array.from({ length: 6 }, (_, i) => ({
        kind: 'damageNumber' as const,
        value: i + 1,
        crit: false,
        advantage: false,
        element: '',
        sound: '',
      })),
    )
    r.draw(16)
    const texts = popupTexts()
    expect(texts).not.toContain('1')
    expect(texts).not.toContain('2')
    expect(texts).toContain('5')
    expect(texts).toContain('6')
  })

  it('t535 ③ reactionFlash cue 同时给出档位标签：抗性灰字落在覆盖层', () => {
    const r = makeRenderer(mkEngine())
    r.applyPresentationCues([
      { kind: 'reactionFlash', value: 0.28, crit: false, advantage: false, element: 'steam_burst', sound: '', tier: 1 },
    ])
    r.draw(16)
    const labels = canvas.__ctx.calls.filter((c) => c === 'fillText:蒸汽爆发 · 抗性')
    expect(labels.length).toBeGreaterThanOrEqual(1)
    expect(canvas.__ctx.textStyles).toContain('#8b949e')
  })

  it('弹窗上限 8 条：最旧的被丢弃，超限不崩', () => {
    const r = makeRenderer(mkEngine())
    const events = Array.from({ length: 12 }, () => ({
      type: 'reaction' as const,
      reaction: 'steam_burst' as const,
      x: 1n,
      y: 1n,
      damage: 1n,
      resisted: false,
    }))
    r.handleEvents(events)
    r.draw(0)
    expect(popupTexts().filter((t) => t === '蒸汽爆发').length).toBe(8)
  })

  it('已过期弹窗在绘制时被移除（lifeMs <= 0 分支）', () => {
    const r = makeRenderer(mkEngine())
    r.handleEvents([
      { type: 'reaction', reaction: 'steam_burst', x: 1n, y: 1n, damage: 1n, resisted: false },
    ])
    r.draw(2000) // 弹窗 lifeMs 1200 - 2000 → 过期
    canvas.__ctx.calls.length = 0
    r.draw(0)
    expect(popupTexts()).not.toContain('蒸汽爆发')
  })

  it('六种敌人形状：圆 / 三角 / 菱形 / 八边形×2 / 六边形', () => {
    const enemies = [
      fakeEnemy({ uid: 1, category: 'normal' }),
      fakeEnemy({ uid: 2, category: 'flying' }),
      fakeEnemy({ uid: 3, category: 'ranged' }),
      fakeEnemy({ uid: 4, category: 'boss', isBoss: true }),
      fakeEnemy({ uid: 5, category: 'elite' }),
      fakeEnemy({ uid: 6, category: 'special' }),
    ]
    const r = makeRenderer(fakeEngine({ enemies }))
    r.draw(TICK_MS)
    const calls = canvas.__ctx.calls
    expect(calls).toContain('arc') // 普通敌人 = 圆
    // 5 个非普通敌人各自 closePath 一次（boss 与 elite 都走八边形）
    expect(calls.filter((c) => c === 'closePath').length).toBe(5)
    // BOSS 描边警示色，其余深色
    expect(canvas.__ctx.strokeStyles).toContain('#ff6b35')
    expect(canvas.__ctx.strokeStyles).toContain('#0d1117')
  })

  it('第六批 R3 同 category 的不同敌种也有独立本体色与徽记（不再是清一色圆球）', () => {
    const enemies = [
      fakeEnemy({ uid: 1, defId: 1, category: 'normal' }), // 游荡者
      fakeEnemy({ uid: 2, defId: 2, category: 'normal' }), // 疾行者
      fakeEnemy({ uid: 3, defId: 5, category: 'normal' }), // 石肤兽
      fakeEnemy({ uid: 4, defId: 16, category: 'boss', isBoss: true }), // 铁颚精英
    ]
    const r = makeRenderer(fakeEngine({ enemies }))
    r.draw(TICK_MS)
    const fills = canvas.__ctx.fillStyles
    // 三种普通敌各有自己的颜色 —— 旧实现下它们全是同一个 #4a6b52
    expect(fills).toContain('#6f9e5c')
    expect(fills).toContain('#c9a24a')
    expect(fills).toContain('#7a8b8c')
    // 徽记的「眼白」墨色出现，证明形状之外还叠加了五官纹样
    expect(fills).toContain('rgba(255, 255, 255, 0.85)')
    // 新增徽记不得污染「六种形状」用例依赖的 closePath 精确计数：
    // 这里 3 个 normal（0 次）+ 1 个 boss（1 次）= 恰好 1 次
    expect(canvas.__ctx.calls.filter((c) => c === 'closePath').length).toBe(1)
  })

  it('敌人状态分支：受击闪白 / 护盾环 / 冻结 / 眩晕 / 出生进度 / 飞行高度 / 元素层数截断', () => {
    const stacks = new Map<Element, bigint>([
      ['fire', 2n],
      ['kinetic', 5n], // 超过 4 层 → 绘制被夹到 4 格
    ])
    const e = fakeEnemy({
      uid: 1,
      hitFlashMs: 100,
      shield: 1n,
      frozenMs: 800,
      stunnedMs: 500,
      spawnProgress: 0.5,
      flyHeight: 10,
      stacks,
    })
    const r = makeRenderer(fakeEngine({ enemies: [e] }))
    r.draw(TICK_MS)
    // 受击闪白覆盖本体色
    expect(canvas.__ctx.fillStyles).toContain('#ffffff')
    // 护盾环
    expect(canvas.__ctx.strokeStyles).toContain('#58a6ff')
    // 冻结 / 眩晕覆盖层
    expect(canvas.__ctx.fillStyles).toContain('rgba(88,166,255,0.35)')
    expect(canvas.__ctx.fillStyles).toContain('rgba(255,211,61,0.3)')
    // 元素层数方块：fire 2 格，kinetic 5 层只画 4 格
    expect(canvas.__ctx.fillStyles.filter((s) => s === ELEMENT_COLOR.fire).length).toBe(2)
    expect(canvas.__ctx.fillStyles.filter((s) => s === ELEMENT_COLOR.kinetic).length).toBe(4)
    // 绘制结束后 globalAlpha 必须复位，否则后续实体全部半透明
    expect(canvas.__ctx.globalAlpha).toBe(1)
  })

  it('五种地形全部画出，各状态着色分支齐全', () => {
    const terrains = [
      { kind: 'oil_drum', x: 100, y: 100, param: 10, state: 'burning', angle: 0, charge: 0 },
      { kind: 'oil_drum', x: 150, y: 100, param: 10, state: 'idle', angle: 0, charge: 0 },
      { kind: 'tidal_gate', x: 200, y: 100, param: 10, state: 'closed', angle: 0, charge: 0 },
      { kind: 'tidal_gate', x: 250, y: 100, param: 10, state: 'open', angle: 0, charge: 0 },
      { kind: 'rotor_vane', x: 300, y: 100, param: 10, state: 'idle', angle: 45, charge: 0 },
      { kind: 'collapse_wall', x: 400, y: 100, param: 10, state: 'collapsed', angle: 0, charge: 0 },
      { kind: 'collapse_wall', x: 450, y: 100, param: 10, state: 'solid', angle: 0, charge: 0 },
      { kind: 'charge_tower', x: 500, y: 100, param: 10, state: 'idle', angle: 0, charge: 5 },
    ]
    const r = makeRenderer(fakeEngine({ terrains }))
    r.draw(TICK_MS)
    expect(canvas.__ctx.fillStyles).toContain('#ff6b35') // 燃烧中的油桶
    expect(canvas.__ctx.fillStyles).toContain('#6b5b3f') // 未引燃
    expect(canvas.__ctx.fillStyles).toContain('#58a6ff') // 关闭的潮汐闸
    expect(canvas.__ctx.fillStyles).toContain('rgba(88,166,255,0.25)') // 开启
    expect(canvas.__ctx.fillStyles).toContain('rgba(48,54,61,0.3)') // 已崩塌
    expect(canvas.__ctx.fillStyles).toContain('#6e7681') // 完好掩体
    expect(canvas.__ctx.fillStyles).toContain('#7ee787') // 蓄能塔
    // 旋转风障每个调用一次 rotate（3 片风叶用 moveTo/lineTo 画）
    expect(canvas.__ctx.calls.filter((c) => c === 'rotate').length).toBe(1)
  })

  it('飘字按剩余寿命绘制（engine.floats 消费）', () => {
    const floats: FloatText[] = [
      { x: 50000n, y: 50000n, text: '-50', color: '#ff6b35', lifeMs: 500, maxLifeMs: 1000, size: 20 },
    ]
    const r = makeRenderer(fakeEngine({ floats }))
    r.draw(TICK_MS)
    expect(canvas.__ctx.calls).toContain('fillText:-50')
  })

  it('HUD：热量高段警示黄、层数文案、冷却中的槽位画遮罩', () => {
    const skills = [
      { element: 'fire' as Element, cooldownRemaining: 400, cooldownMs: 800 },
      { element: 'ice' as Element, cooldownRemaining: 0, cooldownMs: 800 },
    ]
    const r = makeRenderer(
      fakeEngine({
        heat: { cap: 100n, heat: 90n, overheated: false, overheatRemaining: 0 },
        skills,
      }),
    )
    r.draw(TICK_MS)
    const texts = popupTexts()
    expect(texts.some((t) => t.startsWith('热量 90/100'))).toBe(true)
    expect(texts).toContain('元素层数 2 技能')
    expect(canvas.__ctx.fillStyles).toContain('#ffd33d') // pct > 0.8 → 黄
  })

  it('HUD：上限为 0 → pct=0 分支；过热态 → 倒计时文案', () => {
    const r = makeRenderer(
      fakeEngine({ heat: { cap: 0n, heat: 5n, overheated: true, overheatRemaining: 1234 } }),
    )
    r.draw(TICK_MS)
    const texts = popupTexts()
    expect(texts.some((t) => t.startsWith('热量 5/0'))).toBe(true)
    expect(texts.some((t) => t.startsWith('过热 '))).toBe(true)
    expect(canvas.__ctx.fillStyles).toContain('#ff6b35')
  })

  it('HUD（2026-11-17 可读性重做）：冷却秒数、元素图形与费用角标', () => {
    const skills = [
      { element: 'fire' as Element, cooldownRemaining: 400, cooldownMs: 800, heatCost: 20n },
      { element: 'ice' as Element, cooldownRemaining: 0, cooldownMs: 800, heatCost: 0n },
    ]
    const r = makeRenderer(fakeEngine({ skills }))
    r.draw(TICK_MS)
    const texts = popupTexts()
    // 冷却中的技能要显示剩余秒数（可读性核心：不再是看不懂的黑遮罩）
    expect(texts).toContain('0.4s')
    // 费用角标：热量费用 > 0 的槽位显示费用数字；0 费用/缺省不显示
    expect(texts).toContain('20')
    // 元素图形：火苗走 fill、雪晶走 stroke，都以元素色提交
    expect(canvas.__ctx.fillStyles).toContain(ELEMENT_COLOR.fire)
    expect(canvas.__ctx.strokeStyles).toContain(ELEMENT_COLOR.ice)
    // 冷却中的槽位描边退为暗灰（「能不能放」一眼可辨）
    expect(canvas.__ctx.strokeStyles).toContain('#3a4354')
  })

  it('特效层（2026-11-17）：七种反应各自有专属着色', () => {
    const r = makeRenderer(fakeEngine({}))
    const mkEvent = (reaction: (typeof REACTION_ORDER)[number]) => ({
      type: 'reaction' as const,
      reaction,
      x: 500n,
      y: 500n,
      damage: 1n,
      resisted: false,
    })
    // 分两波触发（特效层有 MAX_EFFECTS 上限，7 个一次会丢最旧），
    // 两波的提交累计断言：每种反应的主色必须出现（映射缺失 → 对应色缺席 → 红）
    const strokes: unknown[] = []
    const fills: unknown[] = []
    r.handleEvents(REACTION_ORDER.slice(0, 4).map(mkEvent))
    r.draw(TICK_MS)
    strokes.push(...canvas.__ctx.strokeStyles)
    fills.push(...canvas.__ctx.fillStyles)
    r.handleEvents(REACTION_ORDER.slice(4).map(mkEvent))
    r.draw(TICK_MS)
    strokes.push(...canvas.__ctx.strokeStyles)
    fills.push(...canvas.__ctx.fillStyles)
    expect(strokes).toContain('#bfe3ff') // 蒸汽爆发：白蓝冲击环
    expect(fills).toContain('#ff6b35') // 过热/燃烧云：火粒
    expect(strokes).toContain('#58a6ff') // 超导电弧 / 急冻环
    expect(fills).toContain('#7ee787') // 腐蚀扩散：毒泡
    expect(fills).toContain('#c9a7ff') // 破甲击退：碎片
  })

  it('特效层：抗性反应只弹灰字不出特效（第 83 轮「诚实反馈」判据延续）', () => {
    const r = makeRenderer(fakeEngine({}))
    r.handleEvents([
      { type: 'reaction', reaction: 'steam_burst', x: 500n, y: 500n, damage: 1n, resisted: true },
    ])
    r.draw(TICK_MS)
    expect(canvas.__ctx.strokeStyles).not.toContain('#bfe3ff')
    expect(popupTexts()).toContain('蒸汽爆发')
    expect(canvas.__ctx.textStyles).toContain('#8b949e')
  })

  it('特效层：开火/命中/暴击/击杀/漏怪/过热均有瞬时反馈', () => {
    const r = makeRenderer(fakeEngine({}))
    r.handleEvents([
      { type: 'fire', slot: 0, skillId: 1 },
      { type: 'hit', x: 30000n, y: 30000n, damage: 10n, crit: false },
      { type: 'hit', x: 40000n, y: 30000n, damage: 10n, crit: true },
      { type: 'kill', x: 20000n, y: 40000n, boss: false },
      { type: 'leak', damage: 5n },
      { type: 'overheat' },
    ])
    r.draw(TICK_MS)
    expect(canvas.__ctx.strokeStyles).toContain('#e6edf3') // 开火环 / 普通命中环
    expect(canvas.__ctx.fillStyles).toContain('#ffd33d') // 暴击金色爆散
    expect(canvas.__ctx.strokeStyles).toContain('#ff3d71') // 漏怪：防线红闪
    expect(canvas.__ctx.fillStyles).toContain('#8b949e') // 击杀消散碎片
    expect(canvas.__ctx.strokeStyles).toContain('#ff6b35') // 过热全屏警示环
  })

  it('特效层封顶：超过上限丢最旧，draw call 不随事件量失控', () => {
    const r = makeRenderer(fakeEngine({}))
    for (let i = 0; i < 30; i++) {
      r.handleEvents([{ type: 'fire', slot: 0, skillId: 1 }])
    }
    r.draw(TICK_MS)
    // fire 特效无粒子 → 环 + 光环 = 每个最多 2 次 arc；8 个上限 = 16
    const arcCount = canvas.__ctx.calls.filter((c) => c === 'arc').length
    expect(arcCount).toBeLessThanOrEqual(16)
  })

  // ==================== 空间利用批次（2026-11-17 R1–R6）====================

  it('波次面板（R1）：分段进度条画出已清波次与当前波次亮框', () => {
    const r = makeRenderer(
      fakeEngine({
        waveIndex: 2,
        cfg: {
          level: {
            wave_count: 5,
            waves: Array.from({ length: 5 }, (_, i) => ({
              wave_index: i,
              spawns: [{ enemy_id: 1, count: 2, interval: 0, delay: 0 }],
            })),
          },
          enemies: new Map([[1, { category: 'normal' }]]),
        },
      }),
    )
    r.draw(TICK_MS)
    // 已清 2 波 → 实心绿提交两次；当前波亮框 → #58a6ff 描边
    expect(canvas.__ctx.fillStyles.filter((s) => s === '#7ee787').length).toBeGreaterThanOrEqual(1)
    expect(canvas.__ctx.strokeStyles).toContain('#58a6ff')
  })

  it('波次面板（R3）：下一波敌情预告（迷你剪影 + 数量标注）', () => {
    const r = makeRenderer(
      fakeEngine({
        waveIndex: 0,
        cfg: {
          level: {
            wave_count: 3,
            waves: [
              { wave_index: 0, spawns: [{ enemy_id: 1, count: 3, interval: 0, delay: 0 }] },
              { wave_index: 1, spawns: [{ enemy_id: 3, count: 1, interval: 0, delay: 0 }] },
              { wave_index: 2, spawns: [{ enemy_id: 1, count: 4, interval: 0, delay: 0 }] },
            ],
          },
          enemies: new Map([
            [1, { category: 'normal' }],
            [3, { category: 'boss' }],
          ]),
        },
      }),
    )
    r.draw(TICK_MS)
    const texts = popupTexts()
    // 下一波 = waves[1] = boss×1 → 数量标注一条文本
    expect(texts.some((t) => t.startsWith('下一波') && t.includes('×1'))).toBe(true)
  })

  it('战况面板（R2+R5）：实时分数与局内增益 chips 呈现', () => {
    const r = makeRenderer(
      fakeEngine({
        score: 1234,
        buffs: { attackPermille: 150n, elementCoefPermille: 200n, pierceBonus: 1 },
      }),
    )
    r.draw(TICK_MS)
    const texts = popupTexts()
    expect(texts).toContain('分数 1234')
    expect(texts).toContain('攻 +15%')
    expect(texts).toContain('系数 +20%')
    expect(texts).toContain('穿透 +1')
  })

  it('战况面板：零增益时不画 chips（perf 场景 skipCards → 预算为零）', () => {
    const r = makeRenderer(fakeEngine({ score: 10 }))
    canvas.__ctx.calls.length = 0
    r.draw(TICK_MS)
    const texts = popupTexts().filter((t) => t.startsWith('分数') || t.includes('%'))
    expect(texts.some((t) => t.startsWith('分数'))).toBe(true)
    expect(texts.some((t) => t.includes('%'))).toBe(false)
  })

  it('战场装饰（R4）：出生门呼吸光弧与推进方向箭头', () => {
    const r = makeRenderer(fakeEngine({ elapsedMs: 500 }))
    r.draw(TICK_MS)
    // 出生门：橙色系动态 alpha 弧；箭头：固定浅灰
    expect(
      canvas.__ctx.strokeStyles.some((s) => String(s).startsWith('rgba(255,107,53,')),
    ).toBe(true)
    expect(canvas.__ctx.strokeStyles).toContain('rgba(139,148,158,0.16)')
  })

  it('防线墙体颜色随血量三段变化（>0.5 / >0.2 / 其余）', () => {
    const cases = [
      [900n, 1000n, '#58a6ff'],
      [400n, 1000n, '#ffd33d'],
      [100n, 1000n, '#ff6b35'],
    ] as const
    for (const [hp, max, color] of cases) {
      canvas = makeCanvas()
      const r = makeRenderer(fakeEngine({ baseHp: hp, baseHpMax: max }))
      r.draw(TICK_MS)
      expect(canvas.__ctx.fillStyles).toContain(color)
    }
  })

  it('start：存在 rAF 时走帧循环（dt 被 Math.min 夹到上限），stop 取消帧回调', () => {
    const frames: Array<(ts: number) => void> = []
    vi.stubGlobal('requestAnimationFrame', (cb: (ts: number) => void) => {
      frames.push(cb)
      return frames.length as unknown as number
    })
    const cancelSpy = vi.fn()
    vi.stubGlobal('cancelAnimationFrame', cancelSpy)

    const r = makeRenderer(fakeEngine())
    r.start(() => {})
    expect(frames.length).toBe(1)
    // 首帧建立 lastTs（dt 被夹到 TICK_MS*4），随后一帧 dt 正常 —— Math.min 两侧分支
    frames[0]!(1000)
    frames[0]!(1000 + TICK_MS)
    expect(frames.length).toBe(3)

    r.stop()
    expect(cancelSpy).toHaveBeenCalledTimes(1)
    const before = frames.length
    frames[frames.length - 1]!(0) // stop 之后迟到的帧回调必须直接返回
    expect(frames.length).toBe(before)
  })

  it('时钟守卫：running 被置 false 后，仍挂着的逻辑/绘制定时器不再推进', async () => {
    // stop() 是同步的"running=false + clearInterval"，正常时序下守卫永远走不到
    // 假分支；这里直接翻转内部 running 模拟"定时器还在排队但已停"的防御场景，
    // 验证的正是这两个守卫存在的意义（与 stop 时序解耦的兜底）。
    const r = makeRenderer(fakeEngine())
    let ticks = 0
    r.start(() => {
      ticks++
    })
    await vi.advanceTimersByTimeAsync(TICK_MS * 2 + 20)
    expect(ticks).toBeGreaterThan(0)

    ;(r as unknown as { running: boolean }).running = false
    const before = ticks
    await vi.advanceTimersByTimeAsync(TICK_MS * 3)
    expect(ticks).toBe(before)
    r.stop() // 清掉两个定时器，避免污染下一个用例
  })
})

describe('战斗倍速（2026-10-22）', () => {
  const canvas = makeCanvas()
  const makeRenderer = (engine: BattleEngine) =>
    new BattleRenderer(canvas as unknown as HTMLCanvasElement, engine)

  afterEach(() => {
    vi.useRealTimers()
  })

  it('换算：非法值一律回落 1×，上限 8×，间隔 = TICK_MS / 倍速', () => {
    // 非有限值 / 0 / 负数 → 1×（倍速是加速，慢放不在需求里）
    expect(normalizeSpeed(NaN)).toBe(1)
    expect(normalizeSpeed(Infinity)).toBe(1) // !isFinite → 1
    expect(normalizeSpeed(0)).toBe(1)
    expect(normalizeSpeed(-4)).toBe(1)
    // 上限钳制：手输 99 也不能把定时器压到 0.5ms
    expect(normalizeSpeed(99)).toBe(MAX_BATTLE_SPEED)
    expect(MAX_BATTLE_SPEED).toBe(8)
    // 档位表就是 UI 会渲染的那四个
    expect([...BATTLE_SPEED_STEPS]).toEqual([1, 2, 4, 8])

    expect(logicIntervalMs(1)).toBe(TICK_MS)
    expect(logicIntervalMs(2)).toBe(TICK_MS / 2)
    expect(logicIntervalMs(8)).toBe(TICK_MS / 8)
    // 间隔永不为 0 —— 否则 setInterval 会退化成「尽快执行」的空转
    expect(logicIntervalMs(1000)).toBeGreaterThan(0)
  })

  it('换挡改的是步频而不是步长：8× 下同样 100ms 推进的 tick 数是 1× 的 8 倍', () => {
    // ⚠️ 用假时钟而不是真实等待：真实定时器的抖动会让这条测试变成 flaky，
    // 而它要证明的是「每秒跑多少步」这个结构关系，不是计时精度。
    vi.useFakeTimers()
    const r = makeRenderer(mkEngine())
    let ticks = 0
    r.start(() => {
      ticks++
    })

    vi.advanceTimersByTime(100)
    expect(ticks).toBe(2) // 100ms / 50ms

    r.setSpeed(8)
    expect(r.getSpeed()).toBe(8)
    ticks = 0
    vi.advanceTimersByTime(100)
    expect(ticks).toBe(16) // 100ms / 6.25ms

    r.stop()
  })

  it('换挡不叠加定时器：连换三档后步频仍是当前档位的步频（不是平方级）', () => {
    vi.useFakeTimers()
    const r = makeRenderer(mkEngine())
    let ticks = 0
    r.start(() => {
      ticks++
    })
    // 若 setSpeed 只建不清，旧时钟会一起留着 —— 步数会翻倍
    r.setSpeed(2)
    r.setSpeed(4)
    r.setSpeed(8)
    ticks = 0
    vi.advanceTimersByTime(100)
    expect(ticks).toBe(16)
    r.stop()
  })

  it('未 start 时换挡只记档位；start 后按该档位建时钟', () => {
    vi.useFakeTimers()
    const r = makeRenderer(mkEngine())
    r.setSpeed(4)
    expect(r.getSpeed()).toBe(4)

    let ticks = 0
    r.start(() => {
      ticks++
    })
    vi.advanceTimersByTime(100)
    expect(ticks).toBe(8) // 100 / 12.5
    r.stop()
  })

  it('stop 之后换挡不会把时钟重新拉起来', () => {
    vi.useFakeTimers()
    const r = makeRenderer(mkEngine())
    let ticks = 0
    r.start(() => {
      ticks++
    })
    r.stop()
    r.setSpeed(8)
    vi.advanceTimersByTime(500)
    expect(ticks).toBe(0)
  })
})
