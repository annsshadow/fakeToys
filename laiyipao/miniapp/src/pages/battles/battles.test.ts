// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 战报页（battles.vue）R19 视觉分层测试。
 *
 * 此前该页只有源码扫描守卫，胜负色差这类「看得见」的改动无法被 DOM 断言捕获。
 * 本文件用真实挂载验证：胜/负行给不同类、结果徽章落地、空态有引导锚点。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Battles from './battles.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../test/uni-mock'
import { mountPage } from '../../test/page'
import { triggerUniHook } from '../../test/uni-app-stub'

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
  myBattleHistory: vi.fn(),
  myBattleDetail: vi.fn(),
  fetchBattleEfficiency: vi.fn(),
}))

const mockApi = vi.mocked(api, true)

const history = () => [
  {
    id: 1, result: 'win', stars: 3, level_id: 4, score: 1234,
    kills: 20, leaked: 0, created_at: '2026-11-17T10:00:00Z',
  },
  {
    id: 2, result: 'lose', stars: 0, level_id: 5, score: 99,
    kills: 3, leaked: 12, created_at: '2026-11-16T10:00:00Z',
  },
]

beforeEach(() => {
  installUniMock()
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  })
  mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: {} as any, serverTimeMs: 0 })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [] })
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} })
  mockApi.myBattleHistory.mockResolvedValue({ items: history() } as any)
  mockApi.myBattleDetail.mockResolvedValue({} as any)
  mockApi.fetchBattleEfficiency.mockResolvedValue(undefined as any)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('battles.vue 战报行视觉分层（R19）', () => {
  it('胜/负行给不同类，结果徽章落地', async () => {
    const { wrapper } = mountPage(Battles)
    await flushPromises()
    const rows = wrapper.findAll('.battle-row')
    expect(rows.length).toBe(2)
    expect(rows[0]!.classes()).toContain('win')
    expect(rows[0]!.classes()).not.toContain('lose')
    expect(rows[1]!.classes()).toContain('lose')
    expect(rows[1]!.classes()).not.toContain('win')

    const badges = wrapper.findAll('.result-badge')
    expect(badges.length).toBe(2)
    expect(badges[0]!.classes()).toContain('win')
    expect(badges[0]!.text()).toBe('胜')
    expect(badges[1]!.classes()).toContain('lose')
    expect(badges[1]!.text()).toBe('负')
    // R78 筛选结果计数
    expect(wrapper.find('.filter-count').text()).toContain('共 2 场')
  })

  it('空态给引导锚点（不再是孤零零一行文字）', async () => {
    mockApi.myBattleHistory.mockResolvedValue({ items: [] } as any)
    const { wrapper } = mountPage(Battles)
    await flushPromises()
    expect(wrapper.find('.empty-state').exists()).toBe(true)
    expect(wrapper.find('.empty-glyph').exists()).toBe(true)
    expect(wrapper.text()).toContain('去关卡页挑一关开打')
  })
})

describe('battles.vue 趋势胜负色必须与战报 result 一致', () => {
  /**
   * 服务端 result 只有 'win'/'lose' 两种值（game.go resultStr），
   * 而 stars 由 computeStars(score, targets) 独立按分数门槛算、与胜负无关
   * （battle.go）。所以 result='lose' 但 stars>0 是合法真实数据：
   * 分数够门槛、但防线失守被判负。
   *
   * 列表徽章/连胜/胜率都用 result==='win' 把它判成「负」，
   * 趋势图若用 stars>0 代替 result，就会把同一条「负」战报画成绿色胜利点 ——
   * 同一份数据在页面上给出互相矛盾的结论。
   */
  it('败局带星（result=lose, stars>0）的趋势点必须画成负色 trend-lose，与列表徽章一致', async () => {
    mockApi.myBattleHistory.mockResolvedValue({
      items: [
        {
          id: 1, result: 'win', stars: 3, level_id: 4, score: 1200,
          kills: 20, leaked: 0, created_at: '2026-11-17T10:00:00Z',
        },
        {
          id: 2, result: 'lose', stars: 2, level_id: 5, score: 900,
          kills: 10, leaked: 8, created_at: '2026-11-16T10:00:00Z',
        },
      ],
    } as any)
    const { wrapper } = mountPage(Battles)
    await flushPromises()

    // 列表徽章权威：items[1] 是「负」
    const badges = wrapper.findAll('.result-badge')
    expect(badges.length).toBe(2)
    expect(badges[1]!.text()).toBe('负')

    // 趋势圆点是时间正序（旧→新）：pts[0] 对应 items[1]（那条 lose+2星）
    const dots = wrapper.findAll('.trend-svg circle')
    expect(dots.length).toBe(2)
    // 同一条「负」战报在趋势图也必须是负色，不能是绿色胜利点
    expect(dots[0]!.classes()).toContain('trend-lose')
    expect(dots[0]!.classes()).not.toContain('trend-win')
    // 真正的胜场仍是胜利色
    expect(dots[1]!.classes()).toContain('trend-win')
  })
})

/**
 * 服务端契约：/me/battles 的 result 是**全量分页过滤**参数
 * （routes.go myBattleHistory → Svc.MyBattleHistoryPage(..., result, ...)，
 * economy.go `if result != "" { where += " AND result = $4" }`）。
 * 因此筛选「胜利」后点「加载更多」，后续页必须仍带 result=win；
 * 否则服务端回的是未过滤混合页，失败战报会混进胜利列表。
 */
describe('battles.vue 筛选下的加载更多必须沿用服务端 result 过滤', () => {
  const win = (id: number) => ({
    id,
    result: 'win',
    stars: 3,
    level_id: 4,
    score: 1000 + id,
    kills: 12,
    leaked: 0,
    created_at: '2026-11-17T10:00:00Z',
  })
  const lose = (id: number) => ({
    id,
    result: 'lose',
    stars: 0,
    level_id: 5,
    score: 10,
    kills: 1,
    leaked: 9,
    created_at: '2026-11-15T10:00:00Z',
  })

  it('胜利筛选下加载更多：请求带 result=win，列表不出现失败战报', async () => {
    // 模拟服务端：只有带 result='win' 才过滤；缺失则回混合页（当前 bug 现状）。
    mockApi.myBattleHistory.mockImplementation((_limit?: number, offset = 0, result?: string, cursor?: number) => {
      const allWins = Array.from({ length: 40 }, (_, i) => win(100 + i))
      const start = cursor ? allWins.findIndex((w) => w.id === cursor) + 1 : offset
      const page = allWins.slice(start, start + (offset || 20))
      const next = start + (offset || 20) < allWins.length ? page[page.length - 1].id : 0
      if (result === 'win') return Promise.resolve({ items: page, next_cursor: next } as any)
      // 未过滤的第二页混入一场失败，模拟服务端不过滤的结果
      const mixed = offset === 0 ? page : [...page.slice(0, 19), lose(999)]
      return Promise.resolve({ items: mixed, next_cursor: next } as any)
    })

    const { wrapper } = mountPage(Battles)
    await flushPromises()

    // 切到「胜利」：reload 带 result=win 重新拉第一页
    const winChip = wrapper.findAll('.filter-chip').find((c) => c.text() === '胜利')!
    await winChip.trigger('click')
    await flushPromises()

    // 筛选后应全是胜场，且满一页 → 出现「加载更多」
    const before = wrapper.findAll('.result-badge')
    expect(before.length).toBe(20)
    expect(before.every((b) => b.text() === '胜')).toBe(true)
    expect(wrapper.find('.load-more').exists()).toBe(true)

    await wrapper.find('.load-more').trigger('click')
    await flushPromises()

    // 行为断言：胜利筛选下翻页后仍不能出现「负」
    const badges = wrapper.findAll('.result-badge')
    expect(badges.length).toBe(40)
    expect(badges.filter((b) => b.text() === '负').length).toBe(0)

    // 请求契约断言：第二次分页请求必须把筛选条件带给服务端
    const last = mockApi.myBattleHistory.mock.calls.at(-1)!
    expect(last[2]).toBe('win')
  })
})
/**
 * R17 行为复现：offset 翻页在「翻页途中插入新战报」时会重复/漏行；
 * 服务端已提供 keyset 游标（next_cursor / ?cursor=），客户端必须用它翻页。
 * 初始 newest→oldest = [50..1]；第一页加载后插入 id=100；offset 第二页返回 [30..11]，
 * 与已加载页产生重复并漏掉本来紧接的旧行。
 */
describe('battles.vue 翻页途中插入新战报：offset 重复漏行，cursor 不重复不漏', () => {
  const row = (id: number) => ({
    id, result: 'win' as const, stars: 3, level_id: 4, score: 100 + id,
    kills: 10, leaked: 0, created_at: '2026-11-17T10:00:00Z',
  })

  it('加载更多后列表每场唯一、从新到旧连续，不重复也不漏', async () => {
    let inserted = false
    mockApi.myBattleHistory.mockImplementation(function (_limit = 20, offset = 0, result = '', cursor?: number) {
      if (result) return Promise.resolve({ items: [] } as any)
      const all = Array.from({ length: 50 }, (_, i) => row(50 - i))
      if (inserted) all.unshift(row(100))
      const nextCursorOf = (page: any[]) => (page.length >= _limit ? page[page.length - 1].id : 0)
      if (cursor && cursor > 0) {
        const idx = all.findIndex((it) => it.id === cursor)
        const page = all.slice(idx + 1, idx + 1 + _limit)
        return Promise.resolve({ items: page, next_cursor: nextCursorOf(page) } as any)
      }
      const page = all.slice(offset, offset + _limit)
      return Promise.resolve({ items: page, next_cursor: nextCursorOf(page) } as any)
    })

    const { wrapper } = mountPage(Battles)
    await flushPromises()
    inserted = true
    await wrapper.find('.load-more').trigger('click')
    await flushPromises()

    const ids = wrapper.findAll('.battle-row').map((r) =>
      Number((r.find('.battle-score').text() || '0').replace(/\D/g, '')) - 100,
    )
    expect(new Set(ids).size).toBe(ids.length)
    expect(ids).toEqual(Array.from({ length: 40 }, (_, i) => 50 - i))
  })
})

/**
 * 服务端契约（routes.go myBattleHistory / economy.go MyBattleHistoryPage）：
 * - `hasMore = len(rows) > limit`（先多取 1 行判断），因此**恰好满一页**（总数正好 20）
 *   时 hasMore=false，响应 next_cursor=0；
 * - next_cursor 只有在 hasMore 为真时才是上一页末行 id，否则恒为 0。
 * 所以「本页是否满载」不等于「是否还有下一页」：满 20 条但 next_cursor=0 时没有更多页。
 *
 * 旧实现把 hasMore 写成 items.length >= 20，于是总数恰好 20/40/60… 时，
 * 明明服务端说没有下一页，页面却一直挂着「加载更多」，点下去只会重复拉同一页。
 */
describe('battles.vue 末页恰好满一页时不得再显示加载更多（以 next_cursor 为准）', () => {
  it('满 20 条但服务端 next_cursor=0：隐藏加载更多，不重复请求', async () => {
    const rows = Array.from({ length: 20 }, (_, i) => ({
      id: 40 - i,
      result: 'win' as const,
      stars: 3,
      level_id: 4,
      score: 1000 + (40 - i),
      kills: 10,
      leaked: 0,
      created_at: '2026-11-17T10:00:00Z',
    }))
    // 模拟服务端真实响应：总数正好 20 = 满页但无下一页
    mockApi.myBattleHistory.mockImplementation(() =>
      Promise.resolve({ items: rows, next_cursor: 0 } as any),
    )

    const { wrapper } = mountPage(Battles)
    await flushPromises()

    const callsAfterLoad = mockApi.myBattleHistory.mock.calls.length
    expect(callsAfterLoad).toBe(1)
    expect(wrapper.findAll('.battle-row').length).toBe(20)

    // 行为断言：服务端已明确没有下一页，加载更多按钮不应出现
    expect(wrapper.find('.load-more').exists()).toBe(false)
  })
})

/**
 * 服务端契约（routes.go myBattleHistory / economy.go MyBattleHistoryPage）：
 * result 是**服务端分页过滤**参数，筛选「胜利」后整份列表都只能是 win。
 *
 * 竞态：用户在「加载更多」（旧筛选/旧游标）请求在飞时切换筛选。
 * filter 的 watch 触发 reload 重新拉第一页并替换 items；但那次在飞的 loadMore
 * 回来后仍把旧游标的页 append 进 items —— 于是「胜利」列表里混进旧筛选的
 * 失败战报，next_cursor/hasMore 也被旧响应覆盖。响应后到者不该覆盖新筛选态。
 */
describe('battles.vue 切换筛选时丢弃在飞的旧 loadMore 响应', () => {
  type D = { promise: Promise<any>; resolve: (v: any) => void }
  function deferred(): D {
    let resolve!: (v: any) => void
    const promise = new Promise<any>((res) => { resolve = res })
    return { promise, resolve }
  }
  const row = (id: number, result: 'win' | 'lose') => ({
    id, result, stars: result === 'win' ? 3 : 0, level_id: 4,
    score: 100 + id, kills: 10, leaked: result === 'win' ? 0 : 9,
    created_at: '2026-11-17T10:00:00Z',
  })

  it('筛选切换后的 reload 先回、旧 loadMore 后回：列表只保留新筛选的数据', async () => {
    const d1 = deferred() // 首屏 reload（全部）
    const d2 = deferred() // 加载更多（旧游标）
    const d3 = deferred() // 切筛选后的 reload（胜利）
    const seen: Array<{ result?: string; cursor?: number }> = []
    mockApi.myBattleHistory.mockImplementation((_limit?: number, _offset = 0, result?: string, cursor?: number) => {
      seen.push({ result, cursor })
      if (seen.length === 1) return d1.promise
      if (seen.length === 2) return d2.promise
      return d3.promise
    })

    const { wrapper } = mountPage(Battles)
    d1.resolve({ items: [row(1, 'win')], next_cursor: 50 })
    await flushPromises()
    expect(wrapper.find('.load-more').exists()).toBe(true)

    // 点「加载更多」→ 发起旧筛选、旧游标的请求（故意先不 resolve）
    await wrapper.find('.load-more').trigger('click')
    await flushPromises()
    expect(seen[1]).toEqual({ result: '', cursor: 50 })

    // 切到「胜利」→ watch(filter) 触发 reload 拉新第一页
    const winChip = wrapper.findAll('.filter-chip').find((c) => c.text() === '胜利')!
    await winChip.trigger('click')
    await flushPromises()

    // reload（新筛选）先回
    d3.resolve({ items: [row(3, 'win')], next_cursor: 0 })
    await flushPromises()
    // 在飞的旧 loadMore 后回，混进一条旧筛选的失败战报
    d2.resolve({ items: [row(2, 'lose')], next_cursor: 0 })
    await flushPromises()

    expect(seen[2]?.result).toBe('win')

    // 行为断言：筛选已切到「胜利」，列表只能有胜场；旧响应不得污染新列表
    const badges = wrapper.findAll('.result-badge').map((b) => b.text())
    expect(badges).toEqual(['胜'])
  })
})

/**
 * 第106轮：切换筛选作废在飞的旧 loadMore 后，必须复位加载更多忙标志。
 * 场景：旧 loadMore 在飞 → 切筛选触发 reload → reload 先回且新筛选仍有下一页
 * （按钮保留）→ 旧 loadMore 后回被丢弃。
 * 修复前：旧 loadMore 的 finally 因 seq 已过期不复位 loadingMore，按钮永久停在
 * 「加载中…」，后续点击又被 `if (loadingMore.value) return` 拦掉，再也不能翻页。
 * 修复后：reload 重新拉第一页时复位 loadingMore，按钮恢复「加载更多」且可点。
 */
describe('battles.vue 切换筛选作废在飞 loadMore 后必须复位加载更多忙标志', () => {
  type D = { promise: Promise<any>; resolve: (v: any) => void }
  function deferred(): D {
    let resolve!: (v: any) => void
    const promise = new Promise<any>((res) => { resolve = res })
    return { promise, resolve }
  }
  const row = (id: number) => ({
    id, result: 'win' as const, stars: 3, level_id: 4,
    score: 100 + id, kills: 10, leaked: 0,
    created_at: '2026-11-17T10:00:00Z',
  })

  it('新筛选仍有下一页时，加载更多按钮恢复可点、能继续翻页', async () => {
    const d1 = deferred() // 首屏 reload
    const d2 = deferred() // 旧筛选的加载更多
    const d3 = deferred() // 切筛选后的 reload
    const seen: Array<{ result?: string; cursor?: number }> = []
    mockApi.myBattleHistory.mockImplementation((_limit?: number, _offset = 0, result?: string, cursor?: number) => {
      seen.push({ result, cursor })
      if (seen.length === 1) return d1.promise
      if (seen.length === 2) return d2.promise
      if (seen.length === 3) return d3.promise
      return Promise.resolve({ items: [row(9)], next_cursor: 0 } as any)
    })

    const { wrapper } = mountPage(Battles)
    d1.resolve({ items: [row(1)], next_cursor: 50 })
    await flushPromises()
    expect(wrapper.find('.load-more').exists()).toBe(true)

    // 点「加载更多」→ 旧请求在飞，按钮进入「加载中…」
    await wrapper.find('.load-more').trigger('click')
    await flushPromises()
    expect(wrapper.find('.load-more').text()).toContain('加载中')

    // 切筛选 → watch(filter) 触发 reload 重新拉第一页
    const winChip = wrapper.findAll('.filter-chip').find((c) => c.text() === '胜利')!
    await winChip.trigger('click')
    await flushPromises()

    // reload（新筛选）先回，且新筛选仍有下一页 → 按钮应保留
    d3.resolve({ items: [row(3)], next_cursor: 99 })
    await flushPromises()
    // 在飞的旧 loadMore 后回，被 seq 守卫丢弃
    d2.resolve({ items: [row(2)], next_cursor: 0 })
    await flushPromises()

    expect(seen[2]?.result).toBe('win')

    // 行为断言 1：按钮不能永久卡在「加载中…」
    const btn = wrapper.find('.load-more')
    expect(btn.exists()).toBe(true)
    expect(btn.text()).not.toContain('加载中')
    expect(btn.text()).toContain('加载更多')

    // 行为断言 2：再点一次能真正发起新请求（忙标志已复位）
    const before = mockApi.myBattleHistory.mock.calls.length
    await btn.trigger('click')
    await flushPromises()
    expect(mockApi.myBattleHistory.mock.calls.length).toBe(before + 1)
  })
})

/**
 * R12（2026-11-23 真浏览器）：失败战报详情只有波次/漏怪等数字，
 * 玩家点开「查看本局战报」仍看不到「为什么在第几波失守、下一局改什么」。
 */
describe('battles.vue 失败战报详情给出失守波次与可执行复盘', () => {
  it('败局详情显示真实波次/漏怪/元素链缺口与具体动作，胜利详情不误报', async () => {
    mockApi.myBattleHistory.mockResolvedValue({
      items: [{
        id: 2, result: 'lose', stars: 0, level_id: 40, score: 11812,
        kills: 23, leaked: 24, created_at: '2026-11-23T14:42:00Z',
      }],
      next_cursor: 0,
    } as any)
    mockApi.myBattleDetail.mockResolvedValue({
      id: 2, level_id: 40, result: 'lose', stars: 0, score: 11812,
      kills: 23, leaked: 24, hp_left: 0, wave_reached: 7, duration_ms: 82_000,
      shots: 219, hits: 174, reactions: 0, heat_max: 92,
      elements_used: { fire: 351 }, reactions_used: {}, terrain_used: [],
      loot: { coin: 660 }, replay_hash: 'r12-report', created_at: '2026-11-23T14:42:00Z',
    } as any)
    const { wrapper } = mountPage(Battles)
    await flushPromises()
    await wrapper.find('.battle-row').trigger('click')
    await flushPromises()

    const review = wrapper.find('.defeat-review')
    expect(review.exists()).toBe(true)
    expect(review.text()).toContain('第 7 波失守')
    expect(review.text()).toContain('漏怪 24/47')
    expect(review.text()).toContain('仅焰 1 种元素')
    expect(review.text()).toContain('下一局')
    expect(review.text()).toContain('第二种元素')
  })
})

/**
 * R13：战报详情的反应行只列「过热 ×N」，玩家不知道该换成什么元素组合。
 */
describe('battles.vue 战报详情给出可执行的元素组合建议', () => {
  it('胜利详情按权威 reactions_used/elements_used 给出下一局补哪元素', async () => {
    mockApi.myBattleHistory.mockResolvedValue({
      items: [{
        id: 3, result: 'win', stars: 2, level_id: 1, score: 15000,
        kills: 39, leaked: 0, created_at: '2026-11-23T15:30:00Z',
      }],
      next_cursor: 0,
    } as any)
    mockApi.myBattleDetail.mockResolvedValue({
      id: 3, level_id: 1, result: 'win', stars: 2, score: 15000,
      kills: 39, leaked: 0, hp_left: 300, wave_reached: 5, duration_ms: 70_000,
      shots: 300, hits: 260, reactions: 4, heat_max: 70,
      elements_used: { fire: 90, lightning: 80 }, reactions_used: { overheat: 4 },
      terrain_used: [], loot: { coin: 100 }, replay_hash: 'r13-report',
      created_at: '2026-11-23T15:30:00Z',
    } as any)
    const { wrapper } = mountPage(Battles)
    await flushPromises()
    await wrapper.find('.battle-row').trigger('click')
    await flushPromises()
    const box = wrapper.find('.reaction-learning')
    expect(box.exists()).toBe(true)
    expect(box.text()).toContain('AI · 反应搭配建议')
    expect(box.text()).toContain('焰+电')
    expect(box.text()).toContain('补 冰')
    expect(box.text()).toContain('蒸汽爆发')
    expect(box.text()).toContain('依据：reactions_used/elements_used')
  })
})

/**
 * R15：战报详情只有聚合 reactions_used，玩家看不到「第几波对哪个敌人触发什么反应、造成多少伤害」。
 * 服务端新增可选 reaction_timeline 后，H5 必须按波次/敌人展示逐次归因；
 * 旧战报无该字段时走逐字诚实空态，不得拿聚合 map 反推编造。
 */
describe('battles.vue 战报详情 AI 反应时间线（R15）', () => {
  const row = {
    id: 9, result: 'win', stars: 3, level_id: 1, score: 15000,
    kills: 39, leaked: 0, created_at: '2026-11-23T16:00:00Z',
  }
  function detailWith(timeline: unknown): Record<string, unknown> {
    const d: Record<string, unknown> = {
      id: 9, level_id: 1, result: 'win', stars: 3, score: 15000,
      kills: 39, leaked: 0, hp_left: 300, wave_reached: 5, duration_ms: 70_000,
      shots: 300, hits: 260, reactions: 3, heat_max: 70,
      elements_used: { fire: 90, lightning: 80 }, reactions_used: { overheat: 2 },
      terrain_used: [], loot: { coin: 100 }, replay_hash: 'r15-report',
      created_at: '2026-11-23T16:00:00Z',
    }
    if (timeline !== undefined) d.reaction_timeline = timeline
    return d
  }
  async function openDetail(timeline: unknown) {
    mockApi.myBattleHistory.mockResolvedValue({ items: [row], next_cursor: 0 } as any)
    mockApi.myBattleDetail.mockResolvedValue(detailWith(timeline) as any)
    const { wrapper } = mountPage(Battles)
    await flushPromises()
    await wrapper.find('.battle-row').trigger('click')
    await flushPromises()
    return wrapper
  }

  it('有逐次记录时按波次/tick 升序渲染行，带波次属性/敌人uid/伤害与截断提示', async () => {
    const wrapper = await openDetail({
      schema_version: 'reaction-timeline-v1',
      events: [
        { wave: 2, tick: 9, reaction: 'overload', enemy_uid: 33, damage: 210 },
        { wave: 1, tick: 3, reaction: 'steam', enemy_uid: 11, damage: 150 },
        { wave: 2, tick: 5, reaction: 'overheat', enemy_uid: 22, damage: 320 },
      ],
      truncated: true,
      total: 37,
    })
    const card = wrapper.find('.r15-reaction-timeline')
    expect(card.exists()).toBe(true)
    expect(card.text()).toContain('反应时间线')

    const rows = wrapper.findAll('.r15-timeline-row')
    expect(rows.length).toBe(3)
    // 按 wave/tick 升序：wave1 → wave2 tick5 → wave2 tick9
    expect(rows.map((r) => r.attributes('data-r15-wave'))).toEqual(['1', '2', '2'])
    expect(rows[0]!.text()).toContain('第 1 波')
    expect(rows[0]!.text()).toContain('steam')
    expect(rows[0]!.text()).toContain('#11')
    expect(rows[0]!.text()).toContain('150.0 伤害')
    expect(rows[1]!.text()).toContain('#22')
    expect(rows[2]!.text()).toContain('#33')
    expect(wrapper.find('.r15-timeline-empty').exists()).toBe(false)

    const note = wrapper.find('.r15-truncated-note')
    expect(note.exists()).toBe(true)
    expect(note.text()).toBe('已截断，仅显示前 200 条')
  })

  it('旧战报无 reaction_timeline 字段时显示逐字诚实空态，不编造行', async () => {
    const wrapper = await openDetail(undefined)
    const empty = wrapper.find('.r15-timeline-empty')
    expect(empty.exists()).toBe(true)
    expect(empty.text()).toBe('该战报无逐次反应记录（旧版本结算）')
    expect(wrapper.findAll('.r15-timeline-row').length).toBe(0)
    expect(wrapper.find('.r15-truncated-note').exists()).toBe(false)
  })

  it('字段为空数组或结构异常时走空态而非崩溃', async () => {
    for (const bad of [
      { schema_version: 'reaction-timeline-v1', events: [], truncated: false },
      null,
      { events: 'broken' },
    ]) {
      const wrapper = await openDetail(bad)
      expect(wrapper.find('.r15-timeline-empty').exists()).toBe(true)
      expect(wrapper.find('.r15-timeline-empty').text()).toBe('该战报无逐次反应记录（旧版本结算）')
      expect(wrapper.findAll('.r15-timeline-row').length).toBe(0)
    }
  })

  it('truncated=false 时不渲染截断提示', async () => {
    const wrapper = await openDetail({
      schema_version: 'reaction-timeline-v1',
      events: [{ wave: 1, tick: 1, reaction: 'overheat', enemy_uid: 7, damage: 88 }],
      truncated: false,
      total: 1,
    })
    expect(wrapper.findAll('.r15-timeline-row').length).toBe(1)
    expect(wrapper.find('.r15-truncated-note').exists()).toBe(false)
  })
})

// t226 L3：加载更多失败只弹 toast，列表尾部没有任何持久提示，玩家不知道列表不完整。
describe('t226 L3：加载更多失败在列表尾部留下失败行并可重试', () => {
  const row = (id: number) => ({
    id, result: 'win' as const, stars: 3, level_id: 4, score: 100 + id,
    kills: 10, leaked: 0, created_at: '2026-11-17T10:00:00Z',
  })
  const firstPage = Array.from({ length: 20 }, (_, i) => row(100 - i))

  /** 第一页永远成功；翻页按 failCount 依次失败，之后成功返回最后一页。 */
  function pagedHistory(failCount: number) {
    let fails = failCount
    mockApi.myBattleHistory.mockImplementation((_limit?: number, _offset?: number, _result?: string, cursor?: number) => {
      if ((cursor ?? 0) === 0) return Promise.resolve({ items: firstPage, next_cursor: 81 } as any)
      if (fails > 0) {
        fails -= 1
        return Promise.reject(new Error('network'))
      }
      return Promise.resolve({ items: [row(70)], next_cursor: 0 } as any)
    })
  }

  it('第二页失败 → 显示失败行与重试；重试成功后继续追加', async () => {
    pagedHistory(1)
    const { wrapper } = mountPage(Battles)
    await flushPromises()
    expect(wrapper.find('.load-more').exists()).toBe(true)

    await wrapper.find('.load-more').trigger('click')
    await flushPromises()

    // 失败必须有持久行（toast 会消失），且不再伪装成普通「加载更多」按钮
    const retry = wrapper.find('.load-more-retry')
    expect(retry.exists()).toBe(true)
    expect(wrapper.text()).toContain('加载更多失败')

    await retry.trigger('click')
    await flushPromises()
    expect(wrapper.text()).not.toContain('加载更多失败')
    expect(wrapper.findAll('.battle-row').length).toBe(21)
  })

  it('重试再次失败 → 失败行保留可继续重试', async () => {
    pagedHistory(2)
    const { wrapper } = mountPage(Battles)
    await flushPromises()
    await wrapper.find('.load-more').trigger('click')
    await flushPromises()
    await wrapper.find('.load-more-retry').trigger('click')
    await flushPromises()
    expect(wrapper.find('.load-more-retry').exists()).toBe(true)
  })
})

// t599：从战斗/验真页返回时页面实例被复用，uni-app 不会重跑 onMounted。
// 战报与 r20 全量效率必须在 onShow（登录态）重拉，且首进 onShow 不能与 onMounted 重复请求。
describe('t599：onShow 返回战报页重拉 KPI 与 r20 全量效率', () => {
  const one = {
    id: 1, result: 'win' as const, stars: 3, level_id: 4, score: 1234,
    kills: 20, leaked: 0, created_at: '2026-11-17T10:00:00Z',
  }
  const eff = (over: Record<string, unknown>) => ({
    window_days: 30,
    window_from: '2026-10-25',
    window_to: '2026-11-24',
    battles: 3,
    shots: 20,
    hits: 13,
    accuracy_pct: 65,
    avg_heat_max: 42.25,
    leaked_per_battle: 1.5,
    avg_duration_ms: 61234.5,
    buckets: [
      { bucket: '2026-11-23', battles: 1, shots: 8, hits: 4, accuracy_pct: 50 },
      { bucket: '2026-11-24', battles: 2, shots: 12, hits: 9, accuracy_pct: 75 },
    ],
    ai_insight: {},
    ...over,
  })
  const deferred = () => {
    let resolve!: (value: any) => void
    let reject!: (reason?: unknown) => void
    const promise = new Promise<any>((res, rej) => { resolve = res; reject = rej })
    return { promise, resolve, reject }
  }

  it('mount 后战报/效率已变，onShow 重拉使 KPI、漏杀比与 r20 诊断刷新', async () => {
    mockApi.myBattleHistory.mockResolvedValue({ items: [one] } as any)
    mockApi.fetchBattleEfficiency.mockResolvedValue(eff({}) as any)
    const { wrapper } = mountPage(Battles)
    await flushPromises()
    expect(wrapper.find('.r3-kpi-sub').text()).toContain('1 场 · 均分 1234')
    expect(wrapper.find('.r3-ai-conclusion').text()).toContain('1 场共漏 0/20 只')
    expect(wrapper.find('.r20-efficiency-row').text()).toContain('命中率 65.0%')
    expect(wrapper.find('.r20-ai-conclusion').text()).toContain('近 30 天命中率 65.0%，场均漏怪 1.5')
    expect(mockApi.myBattleHistory).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchBattleEfficiency).toHaveBeenCalledTimes(1)

    // 模拟玩家去战斗/验真页后再返回：同一页面实例，不重新 mount。
    mockApi.myBattleHistory.mockResolvedValue({ items: history() } as any)
    mockApi.fetchBattleEfficiency.mockResolvedValue(eff({
      accuracy_pct: 80, leaked_per_battle: 0.4, avg_heat_max: 30, avg_duration_ms: 45000, battles: 5,
      buckets: [
        { bucket: '2026-11-23', battles: 2, shots: 10, hits: 7, accuracy_pct: 70 },
        { bucket: '2026-11-24', battles: 3, shots: 10, hits: 9, accuracy_pct: 90 },
      ],
    }) as any)
    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()

    expect(mockApi.myBattleHistory).toHaveBeenCalledTimes(2)
    expect(mockApi.fetchBattleEfficiency).toHaveBeenCalledTimes(2)
    expect(wrapper.find('.filter-count').text()).toContain('共 2 场')
    expect(wrapper.find('.r3-kpi-sub').text()).toContain('2 场 · 均分 667')
    expect(wrapper.find('.r3-kpi-main .r3-kpi-num').text()).toBe('34%')
    expect(wrapper.find('.r3-ai-conclusion').text()).toContain('2 场共漏 12/35 只（34%）')
    const row = wrapper.find('.r20-efficiency-row').text()
    expect(row).toContain('命中率 80.0%')
    expect(row).toContain('场均漏怪 0.4')
    expect(row).not.toContain('65.0%')
    expect(wrapper.find('.r20-ai-conclusion').text()).toContain('近 30 天命中率 80.0%，场均漏怪 0.4')
  })

  it('首屏 onShow 先于 onMounted 完成时不重复拉取（无首屏双请求）', async () => {
    mockApi.myBattleHistory.mockResolvedValue({ items: [one] } as any)
    mockApi.fetchBattleEfficiency.mockResolvedValue(eff({}) as any)
    const { wrapper } = mountPage(Battles)
    // uni-app 首进顺序 onShow → mounted：此时 onMounted 的首拉还在 await 登录。
    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()
    expect(mockApi.myBattleHistory).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchBattleEfficiency).toHaveBeenCalledTimes(1)
  })

  // t605 / t601-F1：暖启动时登录态已恢复，首进 onShow 不能再被 !store.loggedIn 兜底掩盖；
  // 只有 initialLoadDone 门闸能拦住首进 onShow 与 onMounted 的首拉重复。
  it('暖启动已登录：mount 后 flush 前触发首进 onShow 仍只拉一轮，列表与 KPI 正常渲染', async () => {
    mockApi.myBattleHistory.mockResolvedValue({ items: [one] } as any)
    mockApi.fetchBattleEfficiency.mockResolvedValue(eff({}) as any)
    const { wrapper } = mountPage(Battles, (store) => { store.loggedIn = true })
    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()
    expect(mockApi.myBattleHistory).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchBattleEfficiency).toHaveBeenCalledTimes(1)
    expect(wrapper.findAll('.battle-row').length).toBe(1)
    expect(wrapper.find('.r3-kpi-sub').text()).toContain('1 场 · 均分 1234')
    expect(wrapper.find('.r20-efficiency-row').text()).toContain('命中率 65.0%')
  })

  it('未登录时 onShow 不重拉战报/效率', async () => {
    mockApi.myBattleHistory.mockResolvedValue({ items: [one] } as any)
    mockApi.fetchBattleEfficiency.mockResolvedValue(eff({}) as any)
    const { wrapper, store } = mountPage(Battles)
    await flushPromises()
    store.loggedIn = false
    mockApi.myBattleHistory.mockResolvedValue({ items: history() } as any)
    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()
    expect(mockApi.myBattleHistory).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchBattleEfficiency).toHaveBeenCalledTimes(1)
    expect(wrapper.find('.r3-kpi-sub').text()).toContain('1 场 · 均分 1234')
  })

  it('连续 onShow 时旧 r20 响应后到不得覆盖新值', async () => {
    mockApi.myBattleHistory.mockResolvedValue({ items: [one] } as any)
    mockApi.fetchBattleEfficiency.mockResolvedValue(eff({}) as any)
    const { wrapper } = mountPage(Battles, (store) => { store.loggedIn = true })
    await flushPromises()
    const oldReq = deferred()
    const newReq = deferred()
    mockApi.fetchBattleEfficiency
      .mockReturnValueOnce(oldReq.promise as any)
      .mockReturnValueOnce(newReq.promise as any)
    triggerUniHook(wrapper.vm, 'onShow')
    triggerUniHook(wrapper.vm, 'onShow')
    newReq.resolve(eff({ accuracy_pct: 80, leaked_per_battle: 0.4, avg_heat_max: 30, battles: 5 }))
    await flushPromises()
    expect(wrapper.find('.r20-efficiency-row').text()).toContain('命中率 80.0%')
    oldReq.resolve(eff({ accuracy_pct: 10, leaked_per_battle: 9.9, avg_heat_max: 99, battles: 2 }))
    await flushPromises()
    const row = wrapper.find('.r20-efficiency-row').text()
    expect(row).toContain('命中率 80.0%')
    expect(row).toContain('场均漏怪 0.4')
    expect(row).not.toContain('10.0%')
    expect(wrapper.find('.r20-ai-conclusion').text()).toContain('近 30 天命中率 80.0%，场均漏怪 0.4')
  })

  it('旧 r20 成功响应晚于新请求失败时不得清掉失败态', async () => {
    mockApi.myBattleHistory.mockResolvedValue({ items: [one] } as any)
    mockApi.fetchBattleEfficiency.mockResolvedValueOnce(undefined as any)
    const { wrapper } = mountPage(Battles, (store) => { store.loggedIn = true })
    await flushPromises()
    expect(wrapper.find('.r20-efficiency-row').exists()).toBe(false)
    const oldReq = deferred()
    const newReq = deferred()
    mockApi.fetchBattleEfficiency
      .mockReturnValueOnce(oldReq.promise as any)
      .mockReturnValueOnce(newReq.promise as any)
    triggerUniHook(wrapper.vm, 'onShow')
    triggerUniHook(wrapper.vm, 'onShow')
    newReq.reject(new Error('r20 boom'))
    await flushPromises()
    expect(wrapper.text()).toContain('效率数据加载失败，稍后重试')
    oldReq.resolve(eff({ accuracy_pct: 10, leaked_per_battle: 9.9, avg_heat_max: 99, battles: 2 }))
    await flushPromises()
    expect(wrapper.text()).toContain('效率数据加载失败，稍后重试')
    expect(wrapper.find('.r20-efficiency-row').exists()).toBe(false)
  })
})
