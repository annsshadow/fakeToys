// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 合成技能卡必须与普通技能卡一样展示描述与数值。
 *
 * 服务端 /config.composite_skills 下发的是完整 SeedSkill（描述、伤害、
 * 热量、冷却、解锁等级），此前图鉴的合成专区只渲染名称与材料，玩家
 * 在决定要不要攒材料前看不到产物强度。
 */
import { describe, it, expect, vi, beforeEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Skills from './skills.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../../../test/uni-mock'
import { mountPage } from '../../../../test/page'
import { makeConfig } from '../../../../test/fixtures'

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
}))

const mockApi = vi.mocked(api, true)

beforeEach(() => {
  installUniMock()
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [] } as any)
  mockApi.fetchConfigIfVersion.mockResolvedValue({
    status: 'modified',
    config: makeConfig({
      composite_skills: [{
        id: 31, code: 'cmp_ember', name: '灼热弹幕', family: 'flame',
        element: 'fire', kind: 'active', descr: '范围燃烧且层数叠加更快。',
        base_damage: 260, heat_cost: 46, cooldown_ms: 1900, pierce: 0,
        aoe_radius: 190, apply_element: 'fire', apply_stacks: 3,
        projectile_speed: 52000, chain: 1, unlock_level: 30,
      }],
      recipes: [{ output: 31, a: 1, b: 2, out_tier: 2 }],
    }),
    serverTimeMs: 0,
  } as any)
})

describe('skills.vue 合成技能详情', () => {
  it('合成技能卡展示描述、伤害、热量、冷却与解锁等级', async () => {
    const { wrapper } = mountPage(Skills, (store) => {
      store.loggedIn = true
    })
    await flushPromises()
    const card = wrapper.find('.rxn.composite')
    expect(card.exists()).toBe(true)
    const text = card.text()
    expect(text).toContain('灼热弹幕')
    expect(text).toContain('范围燃烧且层数叠加更快。')
    expect(text).toContain('基础伤害 260')
    expect(text).toContain('热量 46')
    expect(text).toContain('冷却 1.9s')
    expect(text).toContain('溅射 190')
    expect(text).toContain('施加焰 ×3 层')
    expect(text).toContain('需 Lv.30')
    const uni = (globalThis as any).uni
    await card.find('.r3-ai-cta').trigger('click')
    expect(uni.navigateTo).toHaveBeenCalledWith({
      url: '/pages/bag/bag?tab=skills&skill=31',
      fail: expect.any(Function),
    })
  })
})
