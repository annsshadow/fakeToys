// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// 真实业务测试：令牌可用性、本地档案、时间兜底与默认参数的边界分支。
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest'
import {
  hasUsableToken, setTokenInternal, clearTokens, saveProfile, loadProfile,
  saveLastUsername, loadLastUsername, updateNickname, changePassword,
  fetchMyEquipment, saveEquippedEquipment, fetchGems, washGem, equipGem, unequipGem,
  fetchPresets, saveCurrentPreset, deletePreset, setCurrentPreset, fetchLevel,
  fetchMyRank, fetchAnnouncements, myBattleHistory, fetchBattleEfficiency,
  fetchMyLevelCoach, offlineRewardStatus, claimOfflineReward, diagnose,
} from './client'
import { installUniMock } from '../test/uni-mock'

let um: ReturnType<typeof installUniMock>
beforeEach(() => { um = installUniMock() })
afterEach(() => vi.unstubAllGlobals())

const respond = (data: unknown = {}) => {
  um.mock.request.mockImplementation((o: any) => o.success({ statusCode: 200, data }))
}
// request() 统一把 BASE_URL 拼到 path 前面；断言只看路由后缀，不依赖本机地址。
const lastUrl = () => {
  const u = um.mock.request.mock.calls.at(-1)![0].url as string
  return u.slice(u.indexOf('/api/v1') + '/api/v1'.length)
}

describe('客户端本地状态的诚实兜底', () => {
  it('无令牌/无过期时刻/坏过期时刻/已过期/未过期', () => {
    clearTokens()
    expect(hasUsableToken()).toBe(false)
    setTokenInternal('acc', 'ref')
    expect(hasUsableToken()).toBe(true)
    um.mock.setStorageSync('lyp_token_exp', 'bad')
    expect(hasUsableToken()).toBe(true)
    um.mock.setStorageSync('lyp_token_exp', '2020-01-01T00:00:00Z')
    expect(hasUsableToken()).toBe(false)
    um.mock.setStorageSync('lyp_token_exp', '2999-01-01T00:00:00Z')
    expect(hasUsableToken()).toBe(true)
  })

  it('档案与上次用户名：坏 JSON 和错类型一律空态，合法值逐字保留', () => {
    expect(loadProfile()).toBeNull()
    um.mock.setStorageSync('lyp_profile', '{not json')
    expect(loadProfile()).toBeNull()
    um.mock.setStorageSync('lyp_profile', JSON.stringify({ nickname: 42 }))
    expect(loadProfile()).toBeNull()
    saveProfile({ nickname: '玩家', isGuest: true })
    expect(loadProfile()).toEqual({ nickname: '玩家', isGuest: true })
    um.mock.setStorageSync('lyp_profile', JSON.stringify({ nickname: '游客' }))
    expect(loadProfile()).toEqual({ nickname: '游客', isGuest: false })
    saveLastUsername('tester')
    expect(loadLastUsername()).toBe('tester')
  })

  it('令牌过期时刻随写入更新，清除时一并删掉', () => {
    setTokenInternal('acc', 'ref', '2999-01-01T00:00:00Z')
    expect(um.mock.getStorageSync('lyp_token_exp')).toBe('2999-01-01T00:00:00Z')
    setTokenInternal('acc', 'ref')
    expect(um.mock.getStorageSync('lyp_token_exp')).toBe('')
    setTokenInternal('acc', 'ref', '2999-01-01T00:00:00Z')
    clearTokens()
    expect(um.mock.getStorageSync('lyp_token_exp')).toBe('')
  })
})

describe('接口 URL 与默认参数（与 Go 路由逐字对应）', () => {
  it('改昵称/口令与装备、宝石、预设接口的 method 和路径', async () => {
    respond()
    await updateNickname('新昵称')
    expect(lastUrl()).toBe('/me/nickname')
    expect(um.mock.request.mock.calls.at(-1)![0].method).toBe('PUT')
    await changePassword('old', 'new')
    expect(lastUrl()).toBe('/me/password')
    await fetchMyEquipment(); expect(lastUrl()).toBe('/me/equipment')
    await saveEquippedEquipment([1, 2]); expect(lastUrl()).toBe('/me/equipment')
    expect(um.mock.request.mock.calls.at(-1)![0].method).toBe('PUT')
    await fetchGems(); expect(lastUrl()).toBe('/me/gems')
    await washGem(7); expect(lastUrl()).toBe('/me/gems/7/wash')
    await equipGem(7); expect(lastUrl()).toBe('/me/gems/7/equip')
    await unequipGem(7); expect(lastUrl()).toBe('/me/gems/7/unequip')
    await fetchPresets(); expect(lastUrl()).toBe('/me/presets')
    await saveCurrentPreset('p'); expect(lastUrl()).toBe('/me/presets')
    await deletePreset(3); expect(lastUrl()).toBe('/me/presets/3')
    expect(um.mock.request.mock.calls.at(-1)![0].method).toBe('DELETE')
    await setCurrentPreset(3); expect(lastUrl()).toBe('/me/presets/3/current')
    await fetchLevel(9); expect(lastUrl()).toBe('/levels/9')
    await offlineRewardStatus(); expect(lastUrl()).toBe('/me/offline-reward')
    await claimOfflineReward(); expect(lastUrl()).toBe('/me/offline-reward/claim')
    await diagnose(4, 2); expect(lastUrl()).toBe('/diagnose?level_id=4&failed_times=2')
  })

  it('默认参数与条件查询串：分页/筛选/窗口天数', async () => {
    respond()
    await fetchMyRank(); expect(lastUrl()).toContain('/me/rank?type=power')
    await fetchAnnouncements(); expect(lastUrl()).toBe('/announcements?limit=5')
    await fetchBattleEfficiency(); expect(lastUrl()).toBe('/me/battle-efficiency?window_days=30')
    await fetchMyLevelCoach(); expect(lastUrl()).toBe('/me/level-coach?window_days=30')
    await myBattleHistory()
    expect(lastUrl()).toBe('/me/battles?limit=20&offset=0')
    await myBattleHistory(5, 10, 'win', 99)
    expect(lastUrl()).toBe('/me/battles?limit=5&offset=10&result=win&cursor=99')
  })
})
