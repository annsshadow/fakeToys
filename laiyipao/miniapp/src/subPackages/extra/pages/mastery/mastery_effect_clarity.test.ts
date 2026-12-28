// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 专精「迷迷糊糊」体验修复：明确 8 系同价同效的定位，
 * 并把已点亮节点换算成与服务端 EvaluateMastery 一致的实战属性变化。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Mastery from './mastery.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../../../test/uni-mock'
import { mountPage } from '../../../../test/page'
import { makeConfig } from '../../../../test/fixtures'
import type { MasteryFamily } from '@/game/types'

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
  fetchMastery: vi.fn(),
  allocateMastery: vi.fn(),
  resetMastery: vi.fn(),
}))

const mockApi = vi.mocked(api, true)

function family(code: string, name: string): MasteryFamily {
  const base = code === 'flame' ? 0 : 100
  return {
    family: code,
    name,
    nodes: [
      { id: base + 11, family: code, layer: 1, slot: 0, name: '元素上限', kind: 'element_cap', value: 10, prereq_family: '', prereq_layer: 0 },
      { id: base + 12, family: code, layer: 1, slot: 1, name: '反应倍率', kind: 'reaction_mult', value: 10, prereq_family: '', prereq_layer: 0 },
      { id: base + 13, family: code, layer: 1, slot: 2, name: '热量上限', kind: 'heat_cap', value: 10, prereq_family: '', prereq_layer: 0 },
      { id: base + 14, family: code, layer: 1, slot: 3, name: '额外插槽', kind: 'extra_slot', value: 1, prereq_family: '', prereq_layer: 0 },
    ],
  }
}

beforeEach(() => {
  installUniMock()
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  })
  mockApi.fetchConfigIfVersion.mockResolvedValue({
    status: 'modified',
    config: makeConfig({ mastery_families: [family('flame', '焰'), family('frost', '冰')] }),
    serverTimeMs: 0,
  })
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.fetchMastery.mockResolvedValue({ points: 3, nodes: [11, 12, 13] })
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('mastery.vue 效果透明度', () => {
  it('说明 8 系节点同效与系定位，不制造「选错系」焦虑', async () => {
    const { wrapper } = mountPage(Mastery)
    await flushPromises()
    expect(wrapper.text()).toContain('不存在「加错系」')
    expect(wrapper.text()).toContain('焰系定位')
    expect(wrapper.text()).toContain('节点效果与其余系完全相同')
  })

  it('实战效果按服务端换算展示：heat_cap ×10 为百分比，其余千分比/层数', async () => {
    const { wrapper } = mountPage(Mastery)
    await flushPromises()
    const rows = wrapper.findAll('.effect-row').map((r) => r.text())
    expect(rows).toContain('元素上限+10 层')
    expect(rows).toContain('反应倍率+10‰')
    expect(rows).toContain('热量上限+10%')
    expect(wrapper.text()).toContain('已投入 1/2 系')
  })

  it('出战主动槽数随 extra_slot 节点点亮实时变化，并说明背包同步生效', async () => {
    mockApi.fetchMastery.mockResolvedValue({ points: 3, nodes: [], total_slots: 4 })
    const { wrapper } = mountPage(Mastery)
    await flushPromises()
    expect(wrapper.text()).toContain('出战主动槽：基础 4 + 专精额外 0 = 4 个')

    mockApi.allocateMastery.mockResolvedValue({ points: 1, nodes: [13, 14], total_slots: 5 })
    await wrapper.findAll('.node')[3].trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('出战主动槽：基础 4 + 专精额外 1 = 5 个')
    expect(mockApi.allocateMastery).toHaveBeenCalledWith(14)
  })
})
