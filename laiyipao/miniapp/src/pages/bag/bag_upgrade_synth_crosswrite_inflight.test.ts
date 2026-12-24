// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t630（t619-2）：bag.vue doUpgrade / doSynthesize 漏接 presetWriteBusy 共享写守卫。
 *
 * 升级会写 wallet/build，熔炼会写 gems/build/loadout；两者在途时若点应用预设、
 * 洗练、穿戴等入口，会用旧快照交叉覆写同一批资源（注释宣称的互斥语义不成立）。
 * 本用例挂起首个写构造在途窗口，交叉点击另一入口，断言第二笔写为 0。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Bag from './bag.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../test/uni-mock'
import { mountPage } from '../../test/page'
import { makeConfig, makeSkill } from '../../test/fixtures'
import type { GameConfig } from '@/api/client'

vi.mock('@/api/client', () => ({
  guestLogin: vi.fn(),
  fetchConfigIfVersion: vi.fn(),
  fetchWallet: vi.fn(),
  fetchMe: vi.fn(),
  fetchLoadout: vi.fn(),
  saveLoadout: vi.fn(),
  upgradeSkill: vi.fn(),
  synthesizeSkills: vi.fn(),
  fetchGems: vi.fn(),
  washGem: vi.fn(),
  equipGem: vi.fn(),
  unequipGem: vi.fn(),
  fetchPresets: vi.fn(),
  saveCurrentPreset: vi.fn(),
  deletePreset: vi.fn(),
  setCurrentPreset: vi.fn(),
  setTokenInternal: vi.fn(),
  hasUsableToken: vi.fn(() => false),
  onAuthFailure: vi.fn(() => () => {}),
  loadProfile: vi.fn(() => null),
  saveProfile: vi.fn(),
  login: vi.fn(),
  saveLastUsername: vi.fn(),
  fetchMyEquipment: vi.fn(),
  saveEquippedEquipment: vi.fn(),
}))

const mockApi = vi.mocked(api, true)

function owned(...ids: number[]): Record<string, { id: number; level: number; slot: number }> {
  return Object.fromEntries(ids.map((id) => [String(id), { id, level: 1, slot: -1 }]))
}

function bagConfig(): GameConfig {
  return makeConfig({
    skills: [
      makeSkill({ id: 1, name: '燃烧弹', element: 'fire' as any, family: 'flame' }),
      makeSkill({ id: 2, name: '冰霜弹', element: 'ice' as any, family: 'frost' }),
      makeSkill({ id: 3, name: '穿甲弹', element: 'kinetic' as any, family: 'kinetic' }),
    ],
    composite_skills: [],
    equipment: [],
    gems: [],
  })
}

const gem = () => ({
  id: 7, gem_id: 3, code: 'gem_crit', name: '暴击石', descr: '',
  quality: 'gold', affixes: [{ affix: 'crit', value: 100 }], equipped_slot: '',
})

const preset = () => ({
  id: 1,
  name: '套A',
  slots: { skills: [1], equipment: [1], gems: [7] },
  is_current: true,
  created_at: '2026-01-01T00:00:00Z',
})

function deferred<T>() {
  let resolve!: (v: T) => void
  const promise = new Promise<T>((res) => { resolve = res })
  return { promise, resolve }
}

let releaseFirst: ((v: unknown) => void) | null = null

beforeEach(() => {
  const uniMock = installUniMock()
  // 熔炼是不可逆消耗，有二次确认；本用例默认确认，只测在途互斥。
  uniMock.mock.showModal.mockImplementation((o: any) => o.success?.({ confirm: true, cancel: false }))
  releaseFirst = null
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  } as any)
  mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: bagConfig(), serverTimeMs: 0 } as any)
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: { gem_wash_token: 1 } } as any)
  mockApi.fetchMe.mockResolvedValue({
    user_id: 7, build: { skills: owned(1, 2, 3) }, build_rating: null, power: 9,
  } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [1, 2] } as any)
  mockApi.fetchGems.mockResolvedValue({ gems: [gem()] } as any)
  mockApi.fetchMyEquipment.mockResolvedValue({ items: [] } as any)
  mockApi.fetchPresets.mockResolvedValue({ presets: [preset()] } as any)
  mockApi.saveEquippedEquipment.mockResolvedValue({ items: [] } as any)
  mockApi.equipGem.mockResolvedValue({} as any)
  mockApi.unequipGem.mockResolvedValue({} as any)
  mockApi.washGem.mockResolvedValue({ gem: gem() } as any)
  mockApi.saveLoadout.mockResolvedValue({ skill_ids: [1] } as any)
  // 首个写挂起，构造在途窗口；后续直返，避免基线缺陷下卡死而拿不到断言失败。
  let upgradeCalls = 0
  mockApi.upgradeSkill.mockImplementation(((() => {
    upgradeCalls += 1
    if (upgradeCalls === 1) {
      const d = deferred<any>()
      releaseFirst = d.resolve
      return d.promise
    }
    return Promise.resolve({ level: 2, wallet: { coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} } })
  })) as any)
  let synthCalls = 0
  mockApi.synthesizeSkills.mockImplementation(((() => {
    synthCalls += 1
    if (synthCalls === 1) {
      const d = deferred<any>()
      releaseFirst = d.resolve
      return d.promise
    }
    return Promise.resolve({ output: 101 })
  })) as any)
})

afterEach(async () => {
  releaseFirst?.({ level: 2, output: 101, wallet: { coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} } })
  await flushPromises()
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('bag.vue 升级/熔炼写共享守卫（t630）', () => {
  vi.setConfig({ testTimeout: 15000 })

  it('升级在途时应用预设/洗练/穿戴均不交叉写', async () => {
    const { wrapper } = mountPage(Bag)
    await flushPromises()

    void (wrapper.vm as any).doUpgrade(1)
    await flushPromises()
    expect(mockApi.upgradeSkill).toHaveBeenCalledTimes(1)
    expect(releaseFirst).not.toBeNull()

    await wrapper.find('.preset-apply')!.trigger('click')
    void (wrapper.vm as any).doWash(gem())
    void (wrapper.vm as any).equip(7)
    await flushPromises()
    expect(mockApi.saveLoadout).not.toHaveBeenCalled()
    expect(mockApi.washGem).not.toHaveBeenCalled()
    expect(mockApi.saveEquippedEquipment).not.toHaveBeenCalled()

    releaseFirst?.({ level: 2, wallet: { coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} } })
    await flushPromises()
  })

  it('熔炼在途时应用预设/洗练不交叉写', async () => {
    const { wrapper } = mountPage(Bag)
    await flushPromises()

    void (wrapper.vm as any).doSynthesize({ a: 1, b: 2, output: 101 })
    await flushPromises()
    expect(mockApi.synthesizeSkills).toHaveBeenCalledTimes(1)
    expect(releaseFirst).not.toBeNull()

    await wrapper.find('.preset-apply')!.trigger('click')
    void (wrapper.vm as any).doWash(gem())
    await flushPromises()
    expect(mockApi.saveLoadout).not.toHaveBeenCalled()
    expect(mockApi.washGem).not.toHaveBeenCalled()

    releaseFirst?.({ output: 101 })
    await flushPromises()
  })

  it('应用预设在途时升级/熔炼不交叉写', async () => {
    const firstLoadout = deferred<any>()
    mockApi.saveLoadout.mockImplementation(((() => firstLoadout.promise)) as any)
    const { wrapper } = mountPage(Bag)
    await flushPromises()

    await wrapper.find('.preset-apply')!.trigger('click')
    await flushPromises()
    expect(mockApi.saveLoadout).toHaveBeenCalledTimes(1)

    void (wrapper.vm as any).doUpgrade(1)
    void (wrapper.vm as any).doSynthesize({ a: 1, b: 2, output: 101 })
    await flushPromises()
    expect(mockApi.upgradeSkill).not.toHaveBeenCalled()
    expect(mockApi.synthesizeSkills).not.toHaveBeenCalled()

    firstLoadout.resolve({ skill_ids: [1] })
    await flushPromises()
  })
})
