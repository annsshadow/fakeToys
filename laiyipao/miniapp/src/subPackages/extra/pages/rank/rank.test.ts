// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 排行榜页（rank.vue）组件测试。
 * 覆盖：三个榜单 tab 的描述与切换、加载三态（加载中 / 空 / 列表）、
 * 加载失败 toast、榜单条目的名次与"是我"高亮、挂载时自动登录后拉榜。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Rank from './rank.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../../../test/uni-mock'
import { mountPage } from '../../../../test/page'
import { triggerUniHook } from '../../../../test/uni-app-stub'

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
  fetchLeaderboard: vi.fn(),
  // 我的排名（2026-10-23）：与榜单并发拉取，缺 mock 会让 load() 直接抛。
  fetchMyRank: vi.fn(),
}))

const mockApi = vi.mocked(api, true)

let um: ReturnType<typeof installUniMock>

beforeEach(() => {
  um = installUniMock()
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a',
    refresh_token: 'r',
    expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  })
  mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: {} as any, serverTimeMs: 0 })
  mockApi.fetchLeaderboard.mockResolvedValue({
    items: [
      { user_id: 1, nickname: '第一名', score: 100 },
      { user_id: 7, nickname: '', score: 50 },
      { user_id: 2, nickname: '第三名', score: 30 },
    ],
  })
  // 缺省：有成绩、居中
  mockApi.fetchMyRank.mockResolvedValue({ kind: 'power', rank: 2, total: 3, score: 50 })
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('rank.vue 排行榜', () => {
  it('挂载自动登录并加载默认（power）榜单，渲染名次与"是我"高亮', async () => {
    const { wrapper, store } = mountPage(Rank)
    await flushPromises()
    expect(mockApi.fetchLeaderboard).toHaveBeenCalledWith('power')
    expect(wrapper.text()).toContain('按累计成长值排名。')
    // R79 榜单条数；第六批 R59：改为「显示前 N 名」（榜单可能被截断）
    expect(wrapper.find('.rank-count').text()).toContain('显示前 3 名')
    const rows = wrapper.findAll('.rank-row')
    expect(rows.length).toBe(3)
    // 空昵称回退为"玩家"
    expect(wrapper.text()).toContain('玩家')
    // user_id 与当前用户一致 → 高亮
    expect(rows[1]!.classes()).toContain('me')
    // R49 我的行给「我」标记，长榜里一眼定位
    expect(rows[1]!.find('.me-chip').exists()).toBe(true)
    expect(rows[0]!.find('.me-chip').exists()).toBe(false)
    expect(store.loggedIn).toBe(true)
  })

  it('切换三个 tab：描述文案与请求参数随之变化（switch 分支全覆盖）', async () => {
    const { wrapper } = mountPage(Rank)
    await flushPromises()
    const tabs = wrapper.findAll('.tab')

    await tabs[1]!.trigger('click')
    expect(mockApi.fetchLeaderboard).toHaveBeenLastCalledWith('stage')
    expect(wrapper.text()).toContain('按最高通关关卡排名。')

    await tabs[2]!.trigger('click')
    expect(mockApi.fetchLeaderboard).toHaveBeenLastCalledWith('efficiency')
    expect(wrapper.text()).toContain('低养成高技巧')

    await tabs[0]!.trigger('click')
    expect(mockApi.fetchLeaderboard).toHaveBeenLastCalledWith('power')
    expect(wrapper.text()).toContain('按累计成长值排名。')
  })

  it('第 136 轮：陈旧响应不覆盖更新的 tab（快速切 tab 的竞态）', async () => {
    // 手动控制两个在途请求的完成顺序：让「更早发起」的 stage 请求
    // 比「更晚发起」的 efficiency 请求后到。修前 items 会被 stage 覆盖，
    // 修后（seq 守卫）stage 响应被丢弃，列表保持 efficiency。
    let resolveStage: (v: any) => void = () => {}
    let resolveEff: (v: any) => void = () => {}
    const stagePending = new Promise((r) => (resolveStage = r))
    const effPending = new Promise((r) => (resolveEff = r))
    mockApi.fetchLeaderboard.mockImplementation((type?: string) => {
      if (type === 'stage') return stagePending as unknown as Promise<any>
      if (type === 'efficiency') return effPending as unknown as Promise<any>
      return Promise.resolve({ items: [] })
    })

    const { wrapper } = mountPage(Rank)
    await flushPromises() // 挂载默认 power（已 resolve {items:[]}）
    const tabs = wrapper.findAll('.tab')
    await tabs[1]!.trigger('click') // 发起 stage（seq 2，在途）
    await tabs[2]!.trigger('click') // 发起 efficiency（seq 3，在途）

    // 先让「新」的 efficiency 完成，再让「旧」的 stage 后到
    resolveEff({ items: [{ user_id: 100, nickname: 'FRESH_EFF', score: 1 }] })
    await flushPromises()
    expect(wrapper.text()).toContain('FRESH_EFF')

    resolveStage({ items: [{ user_id: 200, nickname: 'STALE_STAGE', score: 2 }] })
    await flushPromises()
    // 陈旧 stage 响应被丢弃：列表仍是 efficiency 的 FRESH_EFF，而非 STALE_STAGE
    expect(wrapper.text()).toContain('FRESH_EFF')
    expect(wrapper.text()).not.toContain('STALE_STAGE')
  })

  it('加载中 → 显示加载文案 + 骨架占位（R32）', async () => {
    mockApi.fetchLeaderboard.mockImplementation(() => new Promise(() => {}))
    const { wrapper } = mountPage(Rank)
    await flushPromises()
    expect(wrapper.text()).toContain('加载中…')
    expect(wrapper.findAll('.skeleton-row').length).toBe(3)
  })

  it('榜单为空 → 显示"暂无数据"（items 缺失时 ?? [] 回退）', async () => {
    mockApi.fetchLeaderboard.mockResolvedValue({} as any)
    const { wrapper } = mountPage(Rank)
    await flushPromises()
    expect(wrapper.text()).toContain('暂无数据')
    // R30 空态骨架：图标 + 主文案 + 下一步引导
    expect(wrapper.find('.empty-block').exists()).toBe(true)
    expect(wrapper.find('.empty-glyph').exists()).toBe(true)
    expect(wrapper.text()).toContain('打一局战斗积累成长值')
  })

  it('加载失败 → toast 提示并清空列表', async () => {
    mockApi.fetchLeaderboard.mockRejectedValue(new Error('网络错误'))
    const { wrapper } = mountPage(Rank)
    await flushPromises()
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '网络错误', icon: 'none' })
    // 失败 ≠ 空榜：不能显示「暂无数据」，否则玩家以为榜真的是空的
    expect(wrapper.text()).not.toContain('暂无数据')
    expect(wrapper.text()).toContain('榜单加载失败')
    expect(wrapper.text()).toContain('网络错误')
  })

  it('加载失败后点「重试」→ 重新请求并渲染榜单', async () => {
    mockApi.fetchLeaderboard.mockRejectedValueOnce(new Error('网络错误'))
    const { wrapper } = mountPage(Rank)
    await flushPromises()
    expect(wrapper.findAll('.rank-row').length).toBe(0)
    const retry = wrapper.findAll('.r3-empty-action').find((n) => n.text().includes('重试'))!
    expect(retry).toBeDefined()
    await retry.trigger('click')
    await flushPromises()
    expect(mockApi.fetchLeaderboard).toHaveBeenCalledTimes(2)
    expect(wrapper.findAll('.rank-row').length).toBe(3)
    expect(wrapper.text()).not.toContain('榜单加载失败')
  })

  it('榜单可见但我的排名拉取失败 → 不误报「暂无成绩」，重试可恢复', async () => {
    mockApi.fetchMyRank.mockRejectedValueOnce(new Error('排名服务超时'))
    const { wrapper } = mountPage(Rank)
    await flushPromises()
    expect(wrapper.findAll('.rank-row').length).toBe(3)
    expect(wrapper.text()).toContain('排名暂不可用')
    expect(wrapper.text()).toContain('排名服务超时')
    expect(wrapper.find('.my-rank').text()).not.toContain('暂无成绩')
    await wrapper.find('.my-rank [role="button"]').trigger('click')
    await flushPromises()
    expect(wrapper.text()).not.toContain('排名服务超时')
    expect(wrapper.text()).toContain('第 2 / 共 3 人')
  })

  // ── R18 榜单视觉分层（2026-11-17 100 轮打磨 W 批）─────────────────
  it('R18 前三名 podium 奖牌、0 分行降权', async () => {
    mockApi.fetchLeaderboard.mockResolvedValue({
      items: [
        { user_id: 1, nickname: '甲', score: 100 },
        { user_id: 2, nickname: '乙', score: 80 },
        { user_id: 3, nickname: '丙', score: 0 },
        { user_id: 4, nickname: '丁', score: 0 },
      ],
    })
    const { wrapper } = mountPage(Rank)
    await flushPromises()
    const rows = wrapper.findAll('.rank-row')
    expect(rows.length).toBe(4)
    expect(rows[0]!.classes()).toContain('podium-1')
    expect(rows[1]!.classes()).toContain('podium-2')
    expect(rows[2]!.classes()).toContain('podium-3')
    // 前三名才有奖牌，第 4 行没有
    expect(rows[0]!.find('.medal').exists()).toBe(true)
    expect(rows[3]!.find('.medal').exists()).toBe(false)
    // 0 分行降权（有分用户不带 zero）
    expect(rows[0]!.classes()).not.toContain('zero')
    expect(rows[2]!.classes()).toContain('zero')
    expect(rows[3]!.classes()).toContain('zero')
  })

  // ── 我的排名（2026-10-23）──────────────────────────────────────────
  // 补的是「榜单看得见但用不上」：只回前 50 条，未进前 50 的人找不到自己。

  it('有成绩 → 显示「第 N / 共 M 人」与我的分数', async () => {
    mockApi.fetchMyRank.mockResolvedValue({ kind: 'power', rank: 12, total: 340, score: 9876 })
    const { wrapper } = mountPage(Rank)
    await flushPromises()
    expect(wrapper.text()).toContain('我的排名')
    expect(wrapper.text()).toContain('第 12 / 共 340 人')
    expect(wrapper.text()).toContain('9876')
  })

  it('无成绩（rank=0）→ 显示「暂无成绩」，绝不显示「第 0 名」', async () => {
    mockApi.fetchMyRank.mockResolvedValue({ kind: 'stage', rank: 0, total: 0, score: 0 })
    const { wrapper } = mountPage(Rank)
    await flushPromises()
    expect(wrapper.text()).toContain('暂无成绩')
    expect(wrapper.text()).not.toContain('第 0')
    // 无成绩时给出「怎么才有成绩」的提示，而不是一句话打发。
    // ⚠️ 提示按**当前 tab** 给（战力榜 → 积累成长值），不按服务端回的 kind ——
    // 服务端 kind 只是回显，玩家看的是他正在看的那个榜。
    expect(wrapper.text()).toContain('积累成长值')
  })

  it('我的排名失败 → 榜单照常显示，并给出「暂不可用」占位（第六批 R39）', async () => {
    mockApi.fetchMyRank.mockRejectedValue(new Error('boom'))
    const { wrapper } = mountPage(Rank)
    await flushPromises()
    expect(wrapper.findAll('.rank-row').length).toBe(3)
    // R39：失败不再静默消失 —— 显式区分「没成绩」与「没拿到」
    expect(wrapper.text()).toContain('排名暂不可用')
    expect(wrapper.text()).not.toContain('第 0')
  })

  it('切 tab 时先清掉旧榜名次（不显示上一个榜的数字）', async () => {
    mockApi.fetchMyRank.mockResolvedValue({ kind: 'power', rank: 5, total: 9, score: 100 })
    const { wrapper } = mountPage(Rank)
    await flushPromises()
    expect(wrapper.text()).toContain('第 5 / 共 9 人')

    // 切到 stage，让新请求挂起 —— 期间必须看不到 power 的第 5 名
    mockApi.fetchLeaderboard.mockImplementation(() => new Promise(() => {}))
    mockApi.fetchMyRank.mockImplementation(() => new Promise(() => {}))
    await wrapper.findAll('.tab')[1]!.trigger('click')
    await flushPromises()
    expect(wrapper.text()).not.toContain('第 5 / 共 9 人')
  })

  it('深链 ?type=stage → 直接选中关卡榜', async () => {
    const { wrapper } = mountPage(Rank)
    // uni-app 的真实顺序是 onLoad → onShow → mounted。替身里 onMounted 的
    // 异步体在第一个 await 处让出，所以在 flush 之前触发 onLoad 与真实顺序等价。
    triggerUniHook(wrapper.vm, 'onLoad', { type: 'stage' })
    await flushPromises()
    // ⚠️ 必须同时断言**次数**：只断言 `toHaveBeenCalledWith('stage')` 时，
    // 「onMounted 先按 power 拉一次、onLoad 再补一次 stage」这种实现照样绿，
    // 而那正是「首次用错类型 + 多发一次请求」的形态。
    expect(mockApi.fetchLeaderboard).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchLeaderboard).toHaveBeenCalledWith('stage')
    expect(wrapper.text()).toContain('按最高通关关卡排名。')
  })

  it('深链 ?type=不存在 → 回落到默认榜（分享链接可能来自旧版本）', async () => {
    const { wrapper } = mountPage(Rank)
    triggerUniHook(wrapper.vm, 'onLoad', { type: 'nope' })
    await flushPromises()
    expect(mockApi.fetchLeaderboard).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchLeaderboard).toHaveBeenCalledWith('power')
  })

  // ── 分享（2026-10-23）────────────────────────────────────────────
  it('分享 → 标题带当前榜与名次，路径带 type', async () => {
    mockApi.fetchMyRank.mockResolvedValue({ kind: 'power', rank: 12, total: 340, score: 9876 })
    const { wrapper } = mountPage(Rank)
    await flushPromises()
    const payload = captureShare(wrapper)
    expect(payload.title).toBe('我在战力榜排第 12')
    expect(payload.path).toBe('/subPackages/extra/pages/rank/rank?type=power')
  })

  it('分享（无名次）→ 不出现「第 0」', async () => {
    mockApi.fetchMyRank.mockResolvedValue({ kind: 'power', rank: 0, total: 0, score: 0 })
    const { wrapper } = mountPage(Rank)
    await flushPromises()
    const payload = captureShare(wrapper)
    expect(payload.title).not.toContain('第 0')
    expect(payload.title).toContain('战力榜')
  })
})

/**
 * 触发页面注册的 onShareAppMessage，返回它给出的 payload。
 *
 * 这是**行为**断言：微信真正用的就是回调的返回值。
 * 只断言「注册了回调」是不够的 —— 卡片内容错了只有分享出去的人看得见。
 */
function captureShare(wrapper: any): { title: string; path: string } {
  const out = triggerUniHook(wrapper.vm, 'onShareAppMessage', { from: 'menu' })
  if (!out || typeof out !== 'object') {
    throw new Error('onShareAppMessage 没有返回分享对象（微信会拿不到卡片内容）')
  }
  return out as { title: string; path: string }
}

/**
 * 服务端契约：economy.go leaderboardOrderSQL(kind) 对 efficiency 返回 ASC
 * （分数越低越好，items 按 score 从小到大排），对 power/stage 返回 DESC。
 * chaseGap 之前一律按 DESC 算差，效率榜上两侧都被 Math.max(0, …) 夹成 0，
 * 于是「距上一名还差 0 分 / 领先下一名 0 分」—— 有名次却没有有意义的差距。
 */
describe('rank.vue 追赶分差必须遵循榜单排序方向', () => {
  it('效率榜（ASC）：上一名 30 / 我 50 / 下一名 80 → 还差 20 分、领先 30 分', async () => {
    mockApi.fetchLeaderboard.mockResolvedValue({
      items: [
        { user_id: 1, nickname: '甲', score: 30 },
        { user_id: 7, nickname: '乙', score: 50 },
        { user_id: 2, nickname: '丙', score: 80 },
      ],
    })
    mockApi.fetchMyRank.mockResolvedValue({ kind: 'efficiency', rank: 2, total: 3, score: 50 })

    const { wrapper } = mountPage(Rank)
    await flushPromises()
    await wrapper.findAll('.tab')[2]!.trigger('click')
    await flushPromises()

    expect(mockApi.fetchLeaderboard).toHaveBeenLastCalledWith('efficiency')
    const gap = wrapper.find('.chase-gap').text().replace(/\s+/g, '')
    expect(gap).toContain('距上一名还差20分')
    expect(gap).toContain('领先下一名30分')
  })

  it('战力榜（DESC）：上一名 80 / 我 50 / 下一名 30 → 还差 30 分、领先 20 分', async () => {
    mockApi.fetchLeaderboard.mockResolvedValue({
      items: [
        { user_id: 1, nickname: '甲', score: 80 },
        { user_id: 7, nickname: '乙', score: 50 },
        { user_id: 2, nickname: '丙', score: 30 },
      ],
    })
    mockApi.fetchMyRank.mockResolvedValue({ kind: 'power', rank: 2, total: 3, score: 50 })

    const { wrapper } = mountPage(Rank)
    await flushPromises()

    const gap = wrapper.find('.chase-gap').text().replace(/\s+/g, '')
    expect(gap).toContain('距上一名还差30分')
    expect(gap).toContain('领先下一名20分')
  })

  it('名次在已加载榜单之外 → 不渲染空分差块，给出可读说明', async () => {
    // 榜单只回前 N 名，而我的名次可能远在其后（rank=10 > items.length=3）。
    // 修前 chaseGap 仍返回 { toAbove: null, toBelow: null }（对象恒真），
    // 模板渲染出一个空的 .chase-gap，并把下面的提示 v-else 掉：
    // 有成绩的玩家既看不到分差，也看不到任何说明。
    mockApi.fetchLeaderboard.mockResolvedValue({
      items: [
        { user_id: 1, nickname: '甲', score: 100 },
        { user_id: 2, nickname: '乙', score: 90 },
        { user_id: 3, nickname: '丙', score: 80 },
      ],
    })
    mockApi.fetchMyRank.mockResolvedValue({ kind: 'power', rank: 10, total: 99, score: 50 })

    const { wrapper } = mountPage(Rank)
    await flushPromises()

    expect(wrapper.find('.chase-gap').exists()).toBe(false)
    expect(wrapper.text()).toContain('前 3 名之外')
  })

  it('名单里只有自己 → 分差不可用时不能说成「还没上榜」', async () => {
    // rank=1 且只有一条：上下都没有可比的人。此时不能回落到 noScoreHint
    // （「打一局战斗积累成长值后就会出现在战力榜上」）—— 玩家已经上榜了。
    mockApi.fetchLeaderboard.mockResolvedValue({
      items: [{ user_id: 7, nickname: '我', score: 50 }],
    })
    mockApi.fetchMyRank.mockResolvedValue({ kind: 'power', rank: 1, total: 1, score: 50 })

    const { wrapper } = mountPage(Rank)
    await flushPromises()

    expect(wrapper.text()).not.toContain('打一局战斗积累成长值')
    expect(wrapper.text()).toContain('分差暂不可用')
  })

  it('t652：从其它页返回触发 onShow 后重拉当前 tab 榜单与 myRank，旧实现必红', async () => {
    const { wrapper } = mountPage(Rank)
    await flushPromises()
    expect(mockApi.fetchLeaderboard).toHaveBeenCalledTimes(1)
    expect(wrapper.find('.rank-count').text()).toContain('显示前 3 名')
    expect(wrapper.find('.my-rank-no').text()).toContain('第 2 / 共 3 人')

    mockApi.fetchLeaderboard.mockResolvedValue({
      items: [
        { user_id: 7, nickname: '我', score: 888 },
        { user_id: 9, nickname: '新上榜', score: 500 },
      ],
    })
    mockApi.fetchMyRank.mockResolvedValue({ kind: 'power', rank: 1, total: 2, score: 888 })

    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()

    expect(mockApi.fetchLeaderboard).toHaveBeenCalledTimes(2)
    expect(mockApi.fetchLeaderboard).toHaveBeenLastCalledWith('power')
    expect(mockApi.fetchMyRank).toHaveBeenCalledTimes(2)
    expect(wrapper.find('.rank-count').text()).toContain('显示前 2 名')
    expect(wrapper.find('.my-rank-no').text()).toContain('第 1 / 共 2 人')
  })

  it('t652：首屏 onLoad(type=stage) + onMounted + onShow 只拉一次，深链 tab 不受影响', async () => {
    const { wrapper } = mountPage(Rank)
    triggerUniHook(wrapper.vm, 'onLoad', { type: 'stage' })
    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()

    expect(mockApi.fetchLeaderboard).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchLeaderboard).toHaveBeenCalledWith('stage')
    expect(mockApi.fetchMyRank).toHaveBeenCalledTimes(1)
    expect(wrapper.text()).toContain('按最高通关关卡排名。')

    // 之后再返回，仍按已选中的 stage tab 重拉
    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()
    expect(mockApi.fetchLeaderboard).toHaveBeenCalledTimes(2)
    expect(mockApi.fetchLeaderboard).toHaveBeenLastCalledWith('stage')
  })
})
