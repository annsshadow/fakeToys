// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t620 提交类操作防重复（背包页写入口）。
 *
 * 审计发现：bag.vue 的 doUpgrade / doSynthesize 都用 `upgrading`/`synthesizing`
 * 做「在 await 之前同步置位、finally 复位」的 pending 门，但现有测试只覆盖了
 * 洗练/装备/预设的交叉写在途窗口，**没有**覆盖「同一按钮双击只发一次请求」。
 * 这两条守卫一旦被顺手删掉（改用按钮文案/禁用态代替 return），弱网下双击会发出
 * 两次 UpgradeSkill / SynthesizeSkills：
 *   - UpgradeSkill 重复升级 → 扣两次升级金币；
 *   - SynthesizeSkills 重复熔炼 → 材料被第二次消耗（服务端必拒，但第一次已落账）。
 * 本测试把首发请求挂起，双击第二次点击 / 首发失败后再点各断言一次。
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

let um: ReturnType<typeof installUniMock>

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
    composite_skills: [makeSkill({ id: 101, name: '蒸汽弹', element: 'fire' as any, family: 'flame' })],
    recipes: [{ a: 1, b: 2, output: 101 } as any],
    equipment: [],
    gems: [],
  } as any)
}

function deferred<T>() {
  let resolve!: (v: T) => void
  let reject!: (e: unknown) => void
  const promise = new Promise<T>((res, rej) => {
    resolve = res
    reject = rej
  })
  return { promise, resolve, reject }
}

function equipmentFixture() {
  return { items: [] }
}

beforeEach(() => {
  um = installUniMock()
  // t446：熔炼是不可逆消耗，已加二次确认；本用例测在途防重，默认确认。
  um.mock.showModal.mockImplementation((o: any) => o.success?.({ confirm: true, cancel: false }))
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a',
    refresh_token: 'r',
    expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  } as any)
  mockApi.fetchConfigIfVersion.mockResolvedValue({
    status: 'modified',
    config: bagConfig(),
    serverTimeMs: 0,
  } as any)
  mockApi.fetchWallet.mockResolvedValue({ coin: 9000, gem: 2, energy: 3, keys: 4, tokens: {} } as any)
  mockApi.fetchMe.mockResolvedValue({
    user_id: 7,
    build: { skills: owned(1, 2, 3) },
    build_rating: null,
    power: 9,
  } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [1] } as any)
  mockApi.fetchGems.mockResolvedValue({ gems: [] } as any)
  mockApi.fetchMyEquipment.mockResolvedValue(equipmentFixture() as any)
  mockApi.fetchPresets.mockResolvedValue({ presets: [] } as any)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('bag.vue 升级/熔炼在途防重（t620）', () => {
  vi.setConfig({ testTimeout: 15000 })

  it('升级在途双击只发一次 upgradeSkill；失败后可再点', async () => {
    const first = deferred<any>()
    let calls = 0
    mockApi.upgradeSkill.mockImplementation((() => {
      calls += 1
      if (calls === 1) return first.promise
      return Promise.reject(new Error('金币不足'))
    }) as any)

    const { wrapper } = mountPage(Bag)
    await flushPromises()

    const firstRun = (wrapper.vm as any).doUpgrade(1)
    void (wrapper.vm as any).doUpgrade(1) // 双击的第二下：在途守卫必须挡住
    await flushPromises()
    expect(mockApi.upgradeSkill).toHaveBeenCalledTimes(1)
    expect(mockApi.upgradeSkill).toHaveBeenCalledWith(1)

    // 首发失败 → 文案透传（服务端/接口错误原文），守卫在 finally 复位
    first.reject(new Error('金币不足'))
    await firstRun
    await flushPromises()
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '金币不足', icon: 'none' })

    // 守卫已复位 → 失败后可以再点，第二次真的发出请求
    await (wrapper.vm as any).doUpgrade(1)
    await flushPromises()
    expect(mockApi.upgradeSkill).toHaveBeenCalledTimes(2)
  })

  it('熔炼在途双击只发一次 synthesizeSkills；失败后可再点', async () => {
    const first = deferred<any>()
    let calls = 0
    mockApi.synthesizeSkills.mockImplementation((() => {
      calls += 1
      if (calls === 1) return first.promise
      return Promise.reject(new Error('材料不足'))
    }) as any)

    const { wrapper } = mountPage(Bag)
    await flushPromises()

    const r = { a: 1, b: 2, output: 101 }
    const firstRun = (wrapper.vm as any).doSynthesize(r)
    void (wrapper.vm as any).doSynthesize(r) // 双击的第二下：在途守卫必须挡住
    await flushPromises()
    expect(mockApi.synthesizeSkills).toHaveBeenCalledTimes(1)
    expect(mockApi.synthesizeSkills).toHaveBeenCalledWith(1, 2)

    // 首发失败 → 文案透传 + 守卫复位
    first.reject(new Error('材料不足'))
    await firstRun
    await flushPromises()
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '材料不足', icon: 'none' })

    // 失败后可再点，第二次真的发出请求
    await (wrapper.vm as any).doSynthesize(r)
    await flushPromises()
    expect(mockApi.synthesizeSkills).toHaveBeenCalledTimes(2)
  })
})
