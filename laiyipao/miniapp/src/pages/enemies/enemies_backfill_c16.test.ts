// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * C16 覆盖率回补（2026-12-15 Now 层）：敌人图鉴页真实交互分支。
 *
 * 现有 enemies_fresh_load.test.ts 只覆盖冷启动加载一条路径；搜索/类别筛选、
 * 元素克制排行切换、抗性雷达展开/收起、AI 克制诊断跳转这些分支此前没有任何
 * 断言。本测试通过 UI 触发它们，确保「覆盖率回补」是可失败的真实用例，
 * 而不是空壳测试，也不改动业务源码或 vitest 阈值。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import type { Element } from '@/game/elements'

import Enemies from './enemies.vue'
import { installUniMock } from '../../test/uni-mock'
import { mountPage } from '../../test/page'
import { makeConfig, makeEnemy } from '../../test/fixtures'

const fetchConfigIfVersion = vi.hoisted(() => vi.fn())

vi.mock('@/api/client', () => ({
  guestLogin: vi.fn(),
  fetchConfigIfVersion,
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
}))

let uniMock: ReturnType<typeof installUniMock>

beforeEach(() => {
  uniMock = installUniMock()
  vi.clearAllMocks()
})

afterEach(() => {
  vi.unstubAllGlobals()
})

function makeIntelConfig() {
  return makeConfig({
    version: 'c16-intel-fixture01',
    enemies: [
      makeEnemy({
        id: 1,
        name: '游荡者',
        category: 'normal',
        hp: 100,
        resist: { fire: 300, ice: -100, lightning: 0, corrosion: 0, kinetic: 0 },
      }),
      makeEnemy({
        id: 2,
        name: '霜翼',
        category: 'flying',
        hp: 200,
        resist: { fire: -200, ice: 400, lightning: 0, corrosion: 0, kinetic: 0 },
      }),
      makeEnemy({
        id: 3,
        name: '熔岩巨兽',
        category: 'boss',
        hp: 900,
        is_boss: true,
        resist: { fire: 500, ice: -300, lightning: 0, corrosion: 0, kinetic: 0 },
      }),
    ],
  })
}

/** 已登录 + 配置已就绪，跳过冷启动异步路径，直接测交互分支。 */
function mountIntel() {
  const cfg = makeIntelConfig()
  return mountPage(Enemies, (s) => {
    s.loggedIn = true
    s.config = cfg
  })
}

describe('enemies.vue 敌人图鉴交互回补（C16）', () => {
  it('类别 chip 与关键词搜索叠加过滤敌人列表', async () => {
    const { wrapper } = mountIntel()
    await wrapper.vm.$nextTick()
    expect(wrapper.findAll('.rxn.enemy')).toHaveLength(3)

    // 类别 chip「飞行」：只留飞行敌人
    const chips = wrapper.findAll('.r3-filter .chip')
    const flying = chips.find((c) => c.text() === '飞行')
    expect(flying).toBeTruthy()
    await flying!.trigger('click')
    expect(wrapper.findAll('.rxn.enemy')).toHaveLength(1)
    expect(wrapper.text()).toContain('霜翼')

    // 在该类别下搜索不存在的词 → 空结果 + 清除入口
    const input = wrapper.find('input.search-inp')
    await input.setValue('不可能匹配XYZ')
    expect(wrapper.findAll('.rxn.enemy')).toHaveLength(0)
    expect(wrapper.text()).toContain('没有匹配')
    expect(wrapper.text()).toContain('显示 0 / 共 3 条')

    // 清除搜索 → 恢复该类别下的条目
    await wrapper.find('.clear-search').trigger('click')
    expect(wrapper.findAll('.rxn.enemy')).toHaveLength(1)
  })

  it('按名称/类别中文/类别英文搜索都能命中', async () => {
    const { wrapper } = mountIntel()
    await wrapper.vm.$nextTick()
    const input = wrapper.find('input.search-inp')

    await input.setValue('巨兽')
    expect(wrapper.findAll('.rxn.enemy')).toHaveLength(1)
    expect(wrapper.text()).toContain('熔岩巨兽')

    await input.setValue('飞行')
    expect(wrapper.findAll('.rxn.enemy')).toHaveLength(1)
    expect(wrapper.text()).toContain('霜翼')

    await input.setValue('BOSS')
    expect(wrapper.findAll('.rxn.enemy')).toHaveLength(1)
    expect(wrapper.text()).toContain('熔岩巨兽')
  })

  it('元素克制排行按所选元素抗性升序，AI 诊断与跳转可用', async () => {
    const { wrapper, store } = mountIntel()
    await wrapper.vm.$nextTick()
    const vm = wrapper.vm as any

    // 默认元素 fire：抗性升序 -200(霜翼) < 300(游荡者) < 500(巨兽)
    const ranking = vm.counterRanking as Array<{ name: string; resist: number }>
    expect(ranking.map((r) => r.name)).toEqual(['霜翼', '游荡者', '熔岩巨兽'])

    // 切到冰元素：冰抗 -300(巨兽) < -100(游荡者) < 400(霜翼)
    const iceChip = wrapper
      .findAll('.counter-box .chip')
      .find((c) => c.attributes('aria-label') === '冰')
    expect(iceChip).toBeTruthy()
    await iceChip!.trigger('click')
    expect((vm.counterRanking as Array<{ name: string }>).map((r) => r.name)).toEqual([
      '熔岩巨兽',
      '游荡者',
      '霜翼',
    ])

    // AI 诊断给出最易伤目标；点击 CTA 把当前元素切到诊断目标并滚动定位
    expect(vm.r4AiEnemy).toBeTruthy()
    expect(vm.r4AiEnemy.target).toBe('ice')
    expect(vm.r4AiEnemy.conclusion).toContain('熔岩巨兽')
    uniMock.mock.pageScrollTo.mockClear()
    await wrapper.find('.r3-ai-cta').trigger('click')
    expect(uniMock.mock.pageScrollTo).toHaveBeenCalledWith(
      expect.objectContaining({ selector: '.counter-box' }),
    )

    // 装备技能的元素优先于当前选中元素参与诊断：
    // 当前 counterElement 已是 ice，但装备焰系技能(id=1)后诊断目标应切回 fire。
    store.loadout = [1]
    await flushPromises()
    expect(vm.r4AiEnemy).toBeTruthy()
    expect(vm.r4AiEnemy.target).toBe('fire')
  })

  it('抗性雷达展开/收起与 hp 分布统计真实渲染', async () => {
    const { wrapper } = mountIntel()
    await wrapper.vm.$nextTick()
    expect(wrapper.findAll('.resist-radar')).toHaveLength(0)

    const toggle = wrapper.find('.resist-toggle')
    await toggle.trigger('click')
    expect(wrapper.findAll('.resist-radar')).toHaveLength(1)
    expect(wrapper.find('.resist-radar polygon.rr-shape').attributes('points')).toBeTruthy()

    // 再点收起
    await wrapper.find('.resist-toggle').trigger('click')
    expect(wrapper.findAll('.resist-radar')).toHaveLength(0)

    // hp 分布 5 档渲染，Boss 单独计数
    expect(wrapper.findAll('.hd-row')).toHaveLength(5)
    expect(wrapper.text()).toContain('血量分布（含 BOSS 计数）')
    const vm = wrapper.vm as any
    const dist = vm.hpDistribution as Array<{ count: number; boss: number; pct: number }>
    expect(dist.reduce((n, b) => n + b.count, 0)).toBe(3)
    expect(dist.reduce((n, b) => n + b.boss, 0)).toBe(1)
  })

  it('配置为空且未登录时展示空态，未加载时不伪造克制结论', async () => {
    const fetch = vi.fn().mockResolvedValue({ status: 'not_modified', config: null, serverTimeMs: 0 })
    fetchConfigIfVersion.mockImplementation(fetch)
    const { wrapper } = mountPage(Enemies, (s) => {
      s.loggedIn = false
      s.config = null
    })
    await flushPromises()
    expect(wrapper.text()).toContain('敌人表还没加载出来')
    expect(wrapper.find('.r4-ai').exists()).toBe(false)
  })
})
