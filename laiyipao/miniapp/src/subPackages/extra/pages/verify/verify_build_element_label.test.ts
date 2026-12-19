// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 真实缺陷回归：验真页「复现信息 → 构筑技能」把服务端冻结快照里的元素
 * **英文 key**（fire / ice）直接上屏（`#0 燃烧弹(fire)`），玩家看到的是
 * fire/ice 而不是「焰/冰」。同页 r17 反应名、battles.vue 元素名都已翻中文，
 * 唯独这里漏了。未知元素 key 仍须原样返回（不吞掉服务端新增元素）。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Verify from './verify.vue'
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
  saveLastUsername: vi.fn(),
  getReplay: vi.fn(),
  verifyReplay: vi.fn(),
}))

vi.mock('@/game/replay', () => ({
  replay: vi.fn(),
  prettyHash: vi.fn((h: string) => `pretty(${h})`),
  prettyDuration: vi.fn((ms: number) => `${ms}ms`),
}))

const mockApi = vi.mocked(api, true)

function replayInfo(skills: Record<string, any>) {
  return {
    battle_id: 9,
    level_id: 3,
    level: { wave_count: 2 },
    seed: '42',
    build: {
      skills,
      attacker: { attack: 100, crit_permille: 50, element_coef_permille: 400 },
    },
    created_at: '2026-01-01T00:00:00Z',
    expected_hash: 'abcdef0123456789',
  }
}

beforeEach(() => {
  installUniMock()
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  })
  mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: makeConfig(), serverTimeMs: 0 })
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

async function fetchInfo(wrapper: any) {
  const input = wrapper.find('input')
  ;(input.element as HTMLInputElement).value = '9'
  await input.trigger('input')
  await wrapper.findAll('.btn').find((b: any) => b.text() === '取复现信息')!.trigger('click')
  await flushPromises()
}

function buildSkillText(wrapper: any): string {
  const kv = wrapper.findAll('.kv').find((k: any) => k.text().includes('构筑技能'))
  expect(kv, '应渲染「构筑技能」字段').toBeTruthy()
  return kv!.text()
}

describe('verify.vue 复现信息构筑技能元素中文名', () => {
  it('已知元素 key 翻成中文，英文 key 不上屏', async () => {
    mockApi.getReplay.mockResolvedValue(replayInfo({
      a: { slot: 1, name: '冰霜弹', element: 'ice' },
      d: { slot: 0, name: '燃烧弹', element: 'fire' },
    }) as any)
    const { wrapper } = mountPage(Verify)
    await flushPromises()
    await fetchInfo(wrapper)
    const t = buildSkillText(wrapper)
    // 按槽位排序 + 中文元素名
    expect(t).toContain('#0 燃烧弹(焰) · #1 冰霜弹(冰)')
    // 英文 key 不得上屏
    expect(t).not.toMatch(/\bfire\b/)
    expect(t).not.toMatch(/\bice\b/)
  })

  it('未知元素 key 原样返回，不吞掉服务端新增元素', async () => {
    mockApi.getReplay.mockResolvedValue(replayInfo({
      x: { slot: 0, name: '实验技能', element: 'plasma' },
    }) as any)
    const { wrapper } = mountPage(Verify)
    await flushPromises()
    await fetchInfo(wrapper)
    const t = buildSkillText(wrapper)
    expect(t).toContain('#0 实验技能(plasma)')
  })
})
