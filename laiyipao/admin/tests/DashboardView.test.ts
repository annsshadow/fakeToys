// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * DashboardView.vue 测试。
 *
 * 看板的三类真实风险都在这里：
 * 1. KPI 派生逻辑（验真一致率、胜率的分母保护）算错会误导运营决策；
 * 2. echarts 初始化的三处 ref 判空与 ??= 复用逻辑（内存泄漏/重复初始化）；
 * 3. 加载竞态：请求未返回时用户已离开页面 → refs 已置空，renderCharts 不能炸。
 * echarts 以替身注入（jsdom 无 canvas），但组件逻辑原样执行。
 */
import { flushPromises, mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Dashboard } from '@/api'
import { __resetReactionLabelCache } from '@/reactions'

const fetchDashboard = vi.hoisted(() => vi.fn())
// 反应名来自服务端（`GET /admin/reactions` → `domain.AllReactionSpecs()`），
// 不再是本文件/视图里那张硬编码的 REACTION_LABEL。
const fetchReactions = vi.hoisted(() => vi.fn())
vi.mock('@/api', () => ({ fetchDashboard, fetchReactions }))

const chartStub = { setOption: vi.fn(), dispose: vi.fn() }
const echartsInit = vi.hoisted(() => vi.fn())
vi.mock('echarts/core', () => ({ use: vi.fn(), init: echartsInit }))

import DashboardView from '@/views/DashboardView.vue'

function dashboardFixture(overrides: Partial<Dashboard> = {}): Dashboard {
  return {
    users: { total: 1200, guests: 300, wechat: 900, banned: 5, new_today: 12 },
    battles: { total: 0, today: 3, wins: 0, avg_duration_ms: 9000 },
    defenses: { total: 20, challenges_today: 4 },
    progression: { avg_max_stage: 42.5, avg_power: 8800, stage_100_clears: 2 },
    economy: { coin_in: 100, coin_out: 40, gem_in: 7, gem_out: 3, orders_paid: 9, orders_pending: 1, sign_ins_today: 0, redeems_today: 0 },
    verification: { checked: 1000, matched: 990, mismatched: 10 },
    reaction_usage: [
      { reaction: 'steam_burst', count: 30 },
      { reaction: 'overheat', count: 10 },
      { reaction: 'custom_rx', count: 20 },
    ],
    daily_active: [
      { date: '2026-01-01', dau: 100 },
      { date: '2026-01-02', dau: 140 },
    ],
    stage_funnel: [{ level_id: 1, attempts: 500, clears: 300 }],
    ...overrides,
  }
}

async function mountDashboard() {
  const wrapper = mount(DashboardView, { global: { plugins: [ElementPlus] } })
  await flushPromises()
  await new Promise((r) => setTimeout(r, 60)) // load() 内部有 30ms 图表渲染延迟
  await flushPromises()
  return wrapper
}

/** 服务端会下发的反应表（字段与 domain.ReactionSpec 的 json tag 对齐）。 */
function reactionSpec(key: string, name: string) {
  return {
    key,
    name,
    base_coef: 60,
    attack_weight_pct: 300,
    status_duration_ms: 0,
    aoe_radius: 0,
    dispel_shield: false,
    amplify_pct: 0,
    descr: '',
  }
}

beforeEach(() => {
  vi.clearAllMocks()
  // ⚠️ 必须清 `@/reactions` 的模块级缓存：`vi.clearAllMocks()` 清不掉模块里
  // 已缓存的 Promise，不清的话第一个用例取到的反应名会泄漏到后面所有用例。
  __resetReactionLabelCache()
  echartsInit.mockReturnValue(chartStub)
  fetchDashboard.mockResolvedValue(dashboardFixture())
  fetchReactions.mockResolvedValue([
    reactionSpec('steam_burst', '蒸汽爆发'),
    reactionSpec('overheat', '过热'),
    // 故意**不含** custom_rx：用来验证未知 key 的兜底
  ])
})

describe('DashboardView KPI 渲染', () => {
  it('加载成功：KPI 数值与副标题如实渲染', async () => {
    const wrapper = await mountDashboard()
    expect(wrapper.text()).toContain('数据看板')
    expect(wrapper.text()).toContain('1,200')
    expect(wrapper.text()).toContain('游客 300 · 微信 900 · 今日新增 12')
    expect(wrapper.text()).toContain('待支付 1')
    expect(wrapper.text()).toContain('100 关通关人次 2')
  })

  it('战斗总数为 0 时胜率分母被保护为 1，而不是 NaN', async () => {
    // fixture 中 battles.total = 0
    const wrapper = await mountDashboard()
    expect(wrapper.text()).toContain('0.0%')
    expect(wrapper.text()).not.toContain('NaN')
  })

  it('验真一致率：mismatched > 0 → danger 红色标签', async () => {
    const wrapper = await mountDashboard()
    expect(wrapper.text()).toContain('99.0%')
    expect(wrapper.find('.kpi-value .el-tag--danger').exists()).toBe(true)
  })

  it('验真一致率：mismatched = 0 → success 标签', async () => {
    fetchDashboard.mockResolvedValue(
      dashboardFixture({ verification: { checked: 500, matched: 500, mismatched: 0 } }),
    )
    const wrapper = await mountDashboard()
    expect(wrapper.text()).toContain('100.0%')
    expect(wrapper.find('.kpi-value .el-tag--success').exists()).toBe(true)
  })

  it('验真一致率：checked = 0 → 显示「—」且标签为 info', async () => {
    fetchDashboard.mockResolvedValue(
      dashboardFixture({ verification: { checked: 0, matched: 0, mismatched: 0 } }),
    )
    const wrapper = await mountDashboard()
    expect(wrapper.text()).toContain('—')
    expect(wrapper.find('.kpi-value .el-tag--info').exists()).toBe(true)
  })

  it('反应使用分布为空时展示引导告警；有数据时不展示', async () => {
    const withData = await mountDashboard()
    expect(withData.text()).not.toContain('尚无反应触发记录')
    withData.unmount()

    fetchDashboard.mockResolvedValue(dashboardFixture({ reaction_usage: [] }))
    const empty = await mountDashboard()
    expect(empty.text()).toContain('尚无反应触发记录')
  })
})

describe('DashboardView 图表渲染', () => {
  it('三张图各初始化一次并 setOption；反应图按次数升序、未知反应回退原始 key', async () => {
    const wrapper = await mountDashboard()
    expect(echartsInit).toHaveBeenCalledTimes(3)
    expect(chartStub.setOption).toHaveBeenCalledTimes(3)

    const opts = chartStub.setOption.mock.calls.map((c) => c[0])
    // DAU 折线图
    expect(opts[0].xAxis.data).toEqual(['2026-01-01', '2026-01-02'])
    expect(opts[0].series[0].data).toEqual([100, 140])
    // 漏斗柱状图
    expect(opts[1].xAxis.data).toEqual(['第1关'])
    expect(opts[1].series.map((s: { data: number[] }) => s.data)).toEqual([[500], [300]])
    // 反应图：按 count 升序 → overheat(10), custom_rx(20), steam_burst(30)；
    // custom_rx 不在中文映射表 → 回退原始 key
    expect(opts[2].yAxis.data).toEqual(['过热', 'custom_rx', '蒸汽爆发'])
    expect(opts[2].series[0].data).toEqual([10, 20, 30])
    wrapper.unmount()
  })

  it('刷新数据时复用已有图表实例（??= 不重复 init）', async () => {
    const wrapper = await mountDashboard()
    expect(echartsInit).toHaveBeenCalledTimes(3)

    fetchDashboard.mockResolvedValue(dashboardFixture({ users: { ...dashboardFixture().users, total: 2000 } }))
    await (wrapper.vm as unknown as { load: () => Promise<void> }).load()
    await new Promise((r) => setTimeout(r, 60))
    await flushPromises()

    expect(echartsInit).toHaveBeenCalledTimes(3) // 没有第二次 init
    expect(chartStub.setOption).toHaveBeenCalledTimes(6) // 但重新 setOption
    expect(wrapper.text()).toContain('2,000')
    wrapper.unmount()
  })

  it('接口返回 null 时 renderCharts 的空数据护栏直接返回，不初始化图表', async () => {
    fetchDashboard.mockResolvedValueOnce(null)
    const wrapper = await mountDashboard()
    expect(echartsInit).not.toHaveBeenCalled()
    expect(wrapper.find('.kpi-value').exists()).toBe(false)
    wrapper.unmount()
  })

  it('F-1: stage_funnel 为 null 时漏斗图用空数据出图，不抛错、不误报「后端不可达」', async () => {
    // 后端在某些版本会下发 stage_funnel: null（无关卡漏斗数据）。
    // 修前 renderCharts 里 d.stage_funnel.slice(0, 30) 抛 TypeError，
    // 被 load 的 catch 吞成 loadError → 横幅喊「后端不可达」，
    // 运营以为服务挂了，其实是正常空态。这里守的是「空态 ≠ 故障」。
    // 生成物契约保证非 null（后端 NormalizeNilSlices 归一），这里故意注入契约外的 null
    // 来钉住看板的防御性 ?? [] —— 断言强度不变，只是类型上显式标注越界注入。
    fetchDashboard.mockResolvedValueOnce(dashboardFixture({ stage_funnel: null as unknown as Dashboard['stage_funnel'] }))
    const wrapper = await mountDashboard()
    // 页面正常渲染：KPI 在、故障横幅不在
    expect(wrapper.find('.kpi-value').exists()).toBe(true)
    expect(wrapper.text()).not.toContain('后端不可达')
    expect(wrapper.text()).not.toContain('看板数据加载失败')
    // 三张图照常出图；漏斗图用空数据，而不是崩溃
    expect(echartsInit).toHaveBeenCalledTimes(3)
    const opts = chartStub.setOption.mock.calls.map((c) => c[0])
    expect(opts[1].xAxis.data).toEqual([])
    expect(opts[1].series.map((s: { data: number[] }) => s.data)).toEqual([[], []])
    wrapper.unmount()
  })

  it('加载期间离开页面：refs 已置空，renderCharts 判空跳过、不炸不泄漏', async () => {
    let resolveFetch!: (v: Dashboard) => void
    fetchDashboard.mockReturnValueOnce(new Promise<Dashboard>((r) => (resolveFetch = r)))

    const wrapper = mount(DashboardView, { global: { plugins: [ElementPlus] } })
    await flushPromises()
    wrapper.unmount() // 请求还挂着就离开页面

    resolveFetch(dashboardFixture())
    await flushPromises()
    await new Promise((r) => setTimeout(r, 60))
    await flushPromises()

    expect(echartsInit).not.toHaveBeenCalled()
  })
})

describe('DashboardView 加载失败', () => {
  it('请求失败：展示错误告警与后端提示，KPI 区域不渲染', async () => {
    fetchDashboard.mockRejectedValueOnce(new Error('connect ECONNREFUSED'))
    const wrapper = await mountDashboard()
    expect(document.body.textContent).toContain('看板数据加载失败：connect ECONNREFUSED')
    expect(wrapper.text()).toContain('后端不可达：connect ECONNREFUSED')
    expect(wrapper.text()).toContain('请先启动 server')
    expect(wrapper.find('.kpi-value').exists()).toBe(false)
    expect(echartsInit).not.toHaveBeenCalled()
  })
})

describe('DashboardView 反应名映射', () => {
  /**
   * 取反应图 setOption 的入参。
   *
   * 走 stub 而不是查 DOM：反应名只出现在 **echarts 的配置对象**里
   * （yAxis.data），并不渲染成 DOM 文本 ——
   * jsdom 里 canvas 不可用，图形根本不画，所以 DOM 上永远查不到。
   * 断言 DOM 的话，这条测试会「因为查不到而恒绿」或直接误报。
   */
  function reactionAxisData(): unknown {
    expect(echartsInit).toHaveBeenCalled()
    const opts = chartStub.setOption.mock.calls.map((c) => c[0] as Record<string, any>)
    const found = opts.find((o) => Array.isArray(o?.yAxis?.data))
    expect(found, '没有找到含 yAxis.data 的 setOption 调用').toBeTruthy()
    return found!.yAxis.data
  }

  it('已知 key 用服务端下发的中文名', async () => {
    await mountDashboard()
    const axis = reactionAxisData() as string[]
    expect(axis).toContain('蒸汽爆发')
    expect(axis).toContain('过热')
  })

  it('服务端没下发的 key 退回原始 key，而不是显示 undefined', async () => {
    // 夹具里有个 custom_rx，而 mock 的反应表里**故意没有**它。
    //
    // 这一条守的是 `labelOf` 的兜底。曾经的写法是
    // `REACTION_LABEL[x.reaction] || x.reaction`，
    // 硬编码表漏一项时坐标轴就出现英文 key —— 现在兜底逻辑搬到了
    // `labelOf(key) = reactionLabel[key] || key`，
    // 守的是**同一个性质**（永远显示得出来），只是数据源换了。
    await mountDashboard()
    const axis = reactionAxisData() as string[]
    expect(axis).toContain('custom_rx')
    expect(axis.some((x) => x === 'undefined' || x === '')).toBe(false)
  })

  it('不下发任何反应名时仍能出图（全部退回原始 key）', async () => {
    // 「后端连的是旧版本、还没有 /admin/reactions」不该让整页崩掉。
    fetchReactions.mockResolvedValueOnce([])
    const wrapper = await mountDashboard()
    const axis = reactionAxisData() as string[]
    expect(axis).toContain('steam_burst')
    expect(axis).toContain('custom_rx')
    expect(wrapper.find('.page-title').text()).toBe('数据看板')
  })
})
describe('DashboardView 看板加载竞态（第 91 轮）', () => {
  it('旧快照慢响应后到不得覆盖新 data，也不得触发过期 renderCharts', async () => {
    type Deferred = { promise: Promise<unknown>; resolve: (v: unknown) => void }
    const deferred = (): Deferred => {
      let resolve!: (v: unknown) => void
      const promise = new Promise<unknown>((r) => { resolve = r })
      return { promise, resolve }
    }
    const wrapper = await mountDashboard()
    const vm = wrapper.vm as unknown as {
      data: { users: { total: number } } | null
      load: () => Promise<void>
    }
    const dOld = deferred()
    const dNew = deferred()
    fetchDashboard.mockReset()
      .mockReturnValueOnce(dOld.promise)
      .mockReturnValueOnce(dNew.promise)
    const initCalls = chartStub.setOption.mock.calls.length
    // 模拟 keep-alive 切回：两次 load 真实并发（旧请求未回时又发新请求）
    const pOld = vm.load()
    const pNew = vm.load()
    // 新快照先到，旧快照慢响应后到
    dNew.resolve(dashboardFixture({ users: { total: 2424, guests: 0, wechat: 2424, banned: 0, new_today: 0 } }))
    await flushPromises()
    await new Promise((r) => setTimeout(r, 60))
    await flushPromises()
    dOld.resolve(dashboardFixture({ users: { total: 1001, guests: 0, wechat: 1001, banned: 0, new_today: 0 } }))
    await Promise.all([pOld, pNew])
    await flushPromises()
    expect(vm.data?.users.total, '旧快照慢响应覆盖了新 data').toBe(2424)
    // 过期 load 不得再 renderCharts：只有新 load 的那一次（3 张图各 setOption 一次）
    expect(chartStub.setOption.mock.calls.length - initCalls, '过期 load 触发了多余 renderCharts').toBe(3)
    wrapper.unmount()
  })
})
