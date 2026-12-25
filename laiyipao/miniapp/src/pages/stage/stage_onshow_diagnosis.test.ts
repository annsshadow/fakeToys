// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t646（t640-1）：从战斗页 navigateBack 复用选关页实例返回时，
 * onShow 必须连同卡关诊断与个人卡点教练一起刷新，不能只刷星级。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'

import Stage from './stage.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../test/uni-mock'
import { mountPage } from '../../test/page'
import { triggerUniHook } from '../../test/uni-app-stub'
import { makeConfig, makeLevel } from '../../test/fixtures'

vi.mock('@/api/client', () => ({
  guestLogin: vi.fn(),
  fetchConfigIfVersion: vi.fn(),
  fetchWallet: vi.fn(),
  fetchMe: vi.fn(),
  fetchLoadout: vi.fn(),
  saveLoadout: vi.fn(),
  fetchLevel: vi.fn(),
  setTokenInternal: vi.fn(),
  hasUsableToken: vi.fn(() => false),
  onAuthFailure: vi.fn(() => () => {}),
  loadProfile: vi.fn(() => null),
  saveProfile: vi.fn(),
  login: vi.fn(),
  saveLastUsername: vi.fn(),
  diagnose: vi.fn(),
  fetchMyStars: vi.fn(),
  fetchMyLevelCoach: vi.fn(),
}))

const mockApi = vi.mocked(api, true)

const LEVELS = [
  makeLevel({ id: 1, chapter: 1, energy_cost: 6 }),
  makeLevel({ id: 2, chapter: 1, energy_cost: 6 }),
]

beforeEach(() => {
  installUniMock()
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  } as never)
  mockApi.fetchConfigIfVersion.mockResolvedValue({
    status: 'modified', config: makeConfig({ levels: LEVELS }), serverTimeMs: 0,
  } as never)
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as never)
  mockApi.fetchMyStars.mockResolvedValue({ stars: {} } as never)
  mockApi.diagnose.mockResolvedValue({
    stage: 'mid_game', confidence: 0, title: '', detail: '', suggestions: [],
    failed_times: 0, stuck: false,
  } as never)
  mockApi.fetchMyLevelCoach.mockResolvedValue({
    window_days: 30, window_from: '2026-10-25', window_to: '2026-11-24', items: [],
  } as never)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('stage.vue onShow 刷新卡关诊断与个人教练（t646）', () => {
  it('从战斗返回触发 onShow 后，诊断卡与个人教练卡更新为新读数', async () => {
    const { wrapper } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', {})
    await flushPromises()
    expect(wrapper.find('.diag-title').exists()).toBe(false)
    expect(wrapper.find('.r21-coach-window').text()).toContain('2026-10-25')

    mockApi.diagnose.mockResolvedValue({
      stage: 'stuck', confidence: 88, title: '卡在液氮关',
      detail: '连续失败 3 次', suggestions: ['先补冰伤'], failed_times: 3, stuck: true,
    } as never)
    mockApi.fetchMyLevelCoach.mockResolvedValue({
      window_days: 30, window_from: '2026-12-01', window_to: '2026-12-24',
      items: [{
        level_id: 2, attempts: 5, wins: 2, best_wave: 7.5, stuck: true,
        coach: { title: '先补冰伤', detail: '连续失利 3 次', suggestions: ['带冰系技能'], confidence: 80 },
      }],
    } as never)

    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()

    expect(mockApi.diagnose).toHaveBeenCalledTimes(2)
    expect(mockApi.fetchMyLevelCoach).toHaveBeenCalledTimes(2)
    expect(wrapper.find('.diag-title').text()).toBe('卡在液氮关')
    expect(wrapper.find('.r21-coach-window').text()).toContain('2026-12-01')
    expect(wrapper.find('.r21-coach-row').exists()).toBe(true)
  })

  it('首屏 onLoad 与 onShow 同时到达时诊断/教练只请求一次', async () => {
    const { wrapper } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', {})
    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()
    expect(mockApi.diagnose).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchMyLevelCoach).toHaveBeenCalledTimes(1)
  })
})
