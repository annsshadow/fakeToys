// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 真实缺陷回归：同一份服务端 `replay_hash` 在 miniapp 里被叫成三个名字。
 *
 *  - battles.vue / battle.vue 的复制按钮与详情行：「回放哈希」
 *  - me.vue 的防线挑战结果：「重放哈希」
 *  - battles.vue / battle.vue 的养成差值对照：「hash：」（英文原文上屏）
 *
 * 玩家把两页的哈希放在一起对照验真时，看到两个不同的中文名，
 * 会以为它们是两种东西（「重放」和「回放」到底哪个才是我要提交的？）。
 * 术语必须单一来源（labels.ts 的 REPLAY_HASH_NAME），页面不得各写一份。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { nextTick } from 'vue'
import { flushPromises } from '@vue/test-utils'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import Me from './me/me.vue'
import * as api from '@/api/client'
import { installUniMock } from '../test/uni-mock'
import { mountPage } from '../test/page'
import { makeConfig, makeLevel, makeSkill } from '../test/fixtures'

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
  fetchMyEquipment: vi.fn(),
  fetchMastery: vi.fn(),
  fetchDefenses: vi.fn(),
  saveDefense: vi.fn(),
  deleteMyDefense: vi.fn(),
  challengeDefense: vi.fn(),
  fetchLevel: vi.fn(),
  fetchMyStars: vi.fn(),
  myChallengeHistory: vi.fn(),
  myDefenseChallenges: vi.fn(),
  myBattleHistory: vi.fn(),
  myBattleDetail: vi.fn(),
  myPurchases: vi.fn(),
  myRedemptions: vi.fn(),
  myOrders: vi.fn(),
  changePassword: vi.fn(),
  upgradeAccount: vi.fn(),
  updateNickname: vi.fn(),
  logout: vi.fn(),
}))

vi.mock('@/game/defense', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/game/defense')>()
  return {
    runChallenge: vi.fn(),
    validateSnapshot: vi.fn(() => ({ ok: true })),
    isShieldActive: actual.isShieldActive,
  }
})

const mockApi = vi.mocked(api, true)

beforeEach(() => {
  installUniMock()
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  } as any)
  mockApi.fetchConfigIfVersion.mockResolvedValue({
    status: 'modified',
    config: makeConfig({ levels: [makeLevel()], skills: [makeSkill({ id: 1, apply_element: '' })] }),
    serverTimeMs: 0,
  } as any)
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} } as any)
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [1] } as any)
  mockApi.fetchMyEquipment.mockResolvedValue({ items: [] } as any)
  mockApi.fetchMastery.mockResolvedValue({ points: 0, nodes: [], families: [] } as any)
  mockApi.fetchDefenses.mockResolvedValue({ mine: null, candidates: [], attempt_limit: 3 } as any)
  mockApi.fetchMyStars.mockResolvedValue({ stars: {} } as any)
  mockApi.myChallengeHistory.mockResolvedValue({ items: [] } as any)
  mockApi.myDefenseChallenges.mockResolvedValue({ items: [] } as any)
  mockApi.myBattleHistory.mockResolvedValue({ items: [] } as any)
  mockApi.myPurchases.mockResolvedValue({ items: [] } as any)
  mockApi.myRedemptions.mockResolvedValue({ items: [] } as any)
  mockApi.myOrders.mockResolvedValue({ items: [] } as any)
})

afterEach(() => { vi.unstubAllGlobals(); vi.clearAllMocks() })

const src = (rel: string) => readFileSync(resolve(process.cwd(), 'src', rel), 'utf8')

describe('回放哈希术语单一来源', () => {
  it('labels.ts 导出规范名「回放哈希」，页面不得各写一份', () => {
    expect(src('utils/labels.ts')).toContain("export const REPLAY_HASH_NAME = '回放哈希'")
  })

  it('me.vue 防线挑战结果与战报详情用同一个名字，不许写成「重放哈希」', async () => {
    const { wrapper } = mountPage(Me, (st) => {
      st.loggedIn = true
      st.isGuest = false
    })
    await flushPromises()
    ;(wrapper.vm as any).lastChallenge = {
      won: true,
      stats: { kills: 3, leaked: 1, hpLeftPct: 50, durationMs: 1200 },
      report: { replay_hash: 'abcdef0123456789' },
    }
    await nextTick()
    const card = wrapper.findAll('.card').find((c: any) => c.text().includes('挑战结果'))
    expect(card, '应渲染「挑战结果」卡片').toBeTruthy()
    const kv = card!.findAll('.kv').find((k: any) => k.text().includes('abcdef0123456789'))
    expect(kv, '应渲染 replay_hash 行').toBeTruthy()
    expect(kv!.text(), '同一份 replay_hash 必须叫「回放哈希」').toContain('回放哈希')
    expect(kv!.text(), '不得再出现「重放哈希」这个别名').not.toContain('重放哈希')
  })

  it('battles.vue 养成差值对照不把英文 hash 直接上屏', () => {
    const text = src('pages/battles/battles.vue')
    expect(text, 'battles.vue 的差值哈希行').toContain('{{ REPLAY_HASH_NAME }}：{{ growthHashes }}')
    expect(text).not.toContain('hash：{{ growthHashes }}')
  })

  it('battle.vue 养成差值对照不把英文 hash 直接上屏', () => {
    const text = src('pages/battle/battle.vue')
    expect(text, 'battle.vue 的差值哈希行').toContain('{{ REPLAY_HASH_NAME }}：{{ growthHashes }}')
    expect(text).not.toContain('hash：{{ growthHashes }}')
  })
})
