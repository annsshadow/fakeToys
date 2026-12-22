// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 玩家端赛季信息 + 赛季任务入口（t389）组件测试。
 *
 * # 为什么要这些用例
 *
 * 服务端 t369 已经把 `/config` 的 `season` 字段与 `/tasks?scope=season`
 * 做出来了，后台 t376 也有 SeasonsView.vue 能配赛季 —— 但玩家端 miniapp
 * 此前对 season 零接入：后台配了赛季，玩家既看不到、也领不到赛季任务。
 *
 * 这些用例钉住三条可证伪性质：
 *  1. 有 SeasonInfo → 渲染赛季名 + 时间窗（数据来自接口，不硬编码）；
 *  2. 无赛季 / 双闸关（服务端省略 season 字段）→ 整块不渲染且不报错；
 *  3. 点赛季 tab → 真实发出 `fetchTasks('season')`，复用现有任务行与领取交互。
 *
 * 另有一条源码守卫：赛季横幅与赛季 tab 必须受 `v-if="season"` 约束。
 * 把它改成「恒渲染」会让这条守卫和第 2 条组件用例同时变红。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import Signin from './signin.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../../../test/uni-mock'
import { mountPage } from '../../../../test/page'
import { makeConfig } from '../../../../test/fixtures'
import { stripTsComments } from '../../../../testkit/stripComments'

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
  fetchTasks: vi.fn(),
  signIn: vi.fn(),
  claimTask: vi.fn(),
  redeem: vi.fn(),
  fetchSignInCalendar: vi.fn(),
  fetchSignInStatus: vi.fn(),
  offlineRewardStatus: vi.fn(),
  claimOfflineReward: vi.fn(),
}))

const mockApi = vi.mocked(api, true)

const SEASON = {
  code: 's2026w1',
  name: '烈焰试炼',
  starts_on: '2026-12-01',
  ends_on: '2026-12-31',
  enabled: true,
}

const seasonCfg = () => makeConfig({ season: { ...SEASON } } as any)
const noSeasonCfg = () => makeConfig({} as any)

function mountWith(cfg: ReturnType<typeof makeConfig>) {
  // 注入 config 且标记已登录：loadConfig() 开头 `if (config.value) return` 会保留注入值，
  // 于是 season 取值完全由我们控制（不受 fetchConfigIfVersion 影响）。
  return mountPage(Signin, (store) => {
    store.config = cfg
    store.loggedIn = true
  })
}

beforeEach(() => {
  installUniMock()
  mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: {} as any, serverTimeMs: 0 })
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.fetchTasks.mockResolvedValue({ scope: 'daily', items: [] } as any)
  mockApi.fetchSignInCalendar.mockResolvedValue({ days: [] } as any)
  mockApi.fetchSignInStatus.mockResolvedValue({ claimed_count: 0, signed_today: false, can_sign: true } as any)
  mockApi.offlineRewardStatus.mockResolvedValue({
    coin: 0, elapsed_hours: 0, cap_hours: 12, last_claim_at: '',
  } as any)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('玩家端赛季信息展示（t389）', () => {
  it('有 SeasonInfo 时渲染赛季名 + 时间窗，且数值全部来自接口', async () => {
    const { wrapper } = mountWith(seasonCfg())
    await flushPromises()

    const banner = wrapper.find('[data-testid="season-banner"]')
    expect(banner.exists(), '有 season 字段时赛季横幅必须渲染').toBe(true)
    expect(banner.text()).toContain(SEASON.name)
    expect(banner.text()).toContain(SEASON.starts_on)
    expect(banner.text()).toContain(SEASON.ends_on)
    expect(banner.text()).toContain('进行中')
  })

  it('无赛季（双闸关 / 服务端省略 season 字段）时不渲染且不报错', async () => {
    const { wrapper } = mountWith(noSeasonCfg())
    await flushPromises()

    expect(wrapper.find('[data-testid="season-banner"]').exists(), '无 season 时横幅不得渲染').toBe(false)
    expect(wrapper.find('[data-testid="season-tab"]').exists(), '无 season 时赛季 tab 不得渲染').toBe(false)
    // 页面主体仍然正常渲染（没有因缺字段抛错而白屏）
    expect(wrapper.find('.page-root').exists()).toBe(true)
    expect(mockApi.fetchTasks).toHaveBeenCalledWith('daily')
  })
})

describe('赛季任务入口（t389）', () => {
  it('点赛季 tab 真实发出 fetchTasks("season") 并复用现有任务行', async () => {
    mockApi.fetchTasks.mockImplementation((scope?: string) =>
      Promise.resolve({
        scope: scope ?? 'daily',
        items: [
          {
            id: 91,
            code: 'season_kills',
            name: '赛季试炼：击杀 10',
            scope: 'season',
            target: 10,
            metric: 'kills',
            progress: 10,
            reward: { coin: 999 },
            claimed: false,
            done: true,
          },
        ],
      } as any),
    )
    const { wrapper } = mountWith(seasonCfg())
    await flushPromises()

    // 初始是 daily
    expect(mockApi.fetchTasks).toHaveBeenCalledWith('daily')

    const tab = wrapper.find('[data-testid="season-tab"]')
    expect(tab.exists(), '有赛季时赛季 tab 必须出现').toBe(true)
    await tab.trigger('click')
    await flushPromises()

    expect(mockApi.fetchTasks, '点赛季 tab 必须真实发出 scope=season 请求').toHaveBeenCalledWith('season')
    // 复用现有任务行与领取按钮（不新造第二套）
    expect(wrapper.text()).toContain('赛季试炼：击杀 10')
    expect(wrapper.text()).toContain('金币 999')
    expect(wrapper.text()).toContain('领取')
  })
})

describe('赛季 UI 受条件守卫（可证伪性）', () => {
  const src = stripTsComments(readFileSync(resolve(__dirname, 'signin.vue'), 'utf-8'))

  it('赛季横幅与赛季 tab 必须受 v-if="season" 约束 —— 改成恒渲染会变红', () => {
    const banner = src.slice(src.indexOf('season-banner') - 80, src.indexOf('season-banner') + 40)
    expect(banner, '赛季横幅必须 v-if="season"，恒渲染会让无赛季用户看到破版').toContain('v-if="season"')

    const tab = src.slice(src.indexOf('season-tab') - 80, src.indexOf('season-tab') + 40)
    expect(tab, '赛季 tab 必须 v-if="season"，恒渲染会让无赛季用户多出一个空入口').toContain('v-if="season"')
  })

  it('赛季数据来自 store.config.season，前端不硬编码时间窗', () => {
    expect(src, 'season 必须来自 store.config.season（即 /config）').toContain('store.config?.season')
    expect(src, '时间窗必须取 season.starts_on').toContain('season.starts_on')
    expect(src, '时间窗必须取 season.ends_on').toContain('season.ends_on')
    // SCOPES 仍恰好三项，不被塞进第 4 个 season（服务端口径见 task_scope_entry 测试）
    const m = src.match(/const SCOPES = \[([\s\S]*?)\] as const/)
    expect(m).not.toBeNull()
    const keys = [...(m![1].matchAll(/key:\s*'(\w+)'/g))].map((x) => x[1])
    expect(keys).toEqual(['daily', 'weekly', 'achievement'])
  })
})
