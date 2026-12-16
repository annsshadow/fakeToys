// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 看板图表初始化时机与尺寸跟随（t48）。
 *
 * 真实缺陷：`.page > .page-skeleton ~ * { display: none !important; }`
 * 在骨架存在时把图表区隐藏，echarts.init 量到 0 宽；骨架撤下后没人 resize，
 * 图表永远不可见。这里断言两件事：
 * 1. init 时骨架必须已经撤下（否则量到 0 宽）；
 * 2. 窗口 resize 时三张图都要 resize。
 */
import { flushPromises, mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { Dashboard } from '@/api'
import { __resetReactionLabelCache } from '@/reactions'

const fetchDashboard = vi.hoisted(() => vi.fn())
const fetchReactions = vi.hoisted(() => vi.fn())
vi.mock('@/api', () => ({ fetchDashboard, fetchReactions }))

const chartStub = { setOption: vi.fn(), dispose: vi.fn(), resize: vi.fn() }
const echartsInit = vi.hoisted(() => vi.fn())
vi.mock('echarts/core', () => ({ use: vi.fn(), init: echartsInit }))

import DashboardView from '@/views/DashboardView.vue'

type DashboardWrapper = ReturnType<typeof mount>
let wrapper: DashboardWrapper | undefined
const skeletonAtInit: boolean[] = []

function dashboardFixture(): Dashboard {
  return {
    users: { total: 1200, guests: 300, wechat: 900, banned: 5, new_today: 12 },
    battles: { total: 10, today: 3, wins: 6, avg_duration_ms: 9000 },
    defenses: { total: 20, challenges_today: 4 },
    progression: { avg_max_stage: 42.5, avg_power: 8800, stage_100_clears: 2 },
    economy: { coin_in: 100, coin_out: 40, gem_in: 7, gem_out: 3, orders_paid: 9, orders_pending: 1, sign_ins_today: 0, redeems_today: 0 },
    verification: { checked: 1000, matched: 990, mismatched: 10 },
    reaction_usage: [{ reaction: 'steam_burst', count: 30 }],
    daily_active: [{ date: '2026-01-01', dau: 100 }],
    stage_funnel: [{ level_id: 1, attempts: 500, clears: 300 }],
  }
}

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

async function mountDashboard() {
  wrapper = mount(DashboardView, { global: { plugins: [ElementPlus] } })
  await flushPromises()
  await new Promise((r) => setTimeout(r, 60)) // load() 内部有 30ms 渲染延迟
  await flushPromises()
  return wrapper
}

beforeEach(() => {
  vi.clearAllMocks()
  __resetReactionLabelCache()
  wrapper = undefined
  skeletonAtInit.length = 0
  echartsInit.mockImplementation(() => {
    // 骨架还在 = 图表区被 display:none 隐藏，init 量到的宽度是 0。
    skeletonAtInit.push(!!wrapper?.find('.page-skeleton').exists())
    return chartStub
  })
  fetchDashboard.mockResolvedValue(dashboardFixture())
  fetchReactions.mockResolvedValue([reactionSpec('steam_burst', '蒸汽爆发')])
})

describe('DashboardView 图表初始化与 resize', () => {
  afterEach(() => {
    wrapper?.unmount()
    wrapper = undefined
  })

  it('三张图在骨架撤下之后才 init', async () => {
    await mountDashboard()
    expect(echartsInit).toHaveBeenCalledTimes(3)
    expect(skeletonAtInit).toEqual([false, false, false])
  })

  it('窗口尺寸变化时三张图都重新 resize', async () => {
    await mountDashboard()
    chartStub.resize.mockClear()
    window.dispatchEvent(new Event('resize'))
    expect(chartStub.resize).toHaveBeenCalledTimes(3)
  })
})
