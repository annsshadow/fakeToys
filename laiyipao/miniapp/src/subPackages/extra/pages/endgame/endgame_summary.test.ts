// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 终局与日常页：今日待办汇总与建议必须来自真实接口，而不是两张静态跳转卡。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Endgame from './endgame.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../../../test/uni-mock'
import { mountPage } from '../../../../test/page'

vi.mock('@/api/client', () => ({
  request: vi.fn(() => Promise.resolve({})),
  hasUsableToken: vi.fn(() => false),
  onAuthFailure: vi.fn(() => () => {}),
  guestLogin: vi.fn(),
  fetchSignInStatus: vi.fn(),
  fetchTasks: vi.fn(),
  fetchMails: vi.fn(),
  offlineRewardStatus: vi.fn(),
}))

const mockApi = vi.mocked(api, true)

beforeEach(() => {
  installUniMock()
  mockApi.fetchSignInStatus.mockResolvedValue({ claimed_count: 2, signed_today: false, can_sign: true })
    mockApi.fetchTasks.mockImplementation((scope = 'daily') =>
      Promise.resolve({
        items: scope === 'daily' ? [{ id: 1, done: true, claimed: false }] : [],
      } as any),
    )
  mockApi.fetchMails.mockResolvedValue({ items: [{ id: 1, claimed: false }, { id: 2, claimed: true }] } as any)
  mockApi.offlineRewardStatus.mockResolvedValue({ coin: 120, elapsed_hours: 2, cap_hours: 8 } as any)
})

afterEach(() => {
  vi.clearAllMocks()
})

describe('endgame.vue 今日待办汇总', () => {
  it('汇总签到、任务、邮件与离线收益并为待办提供可执行建议', async () => {
    const { wrapper } = mountPage(Endgame)
    await flushPromises()

    expect(wrapper.text()).toContain('4 项待领')
    expect(wrapper.text()).toContain('1 项任务奖励可领')
    expect(wrapper.text()).toContain('1 封邮件含待领奖励')
    expect(wrapper.text()).toContain('挂机积累 120 金币待领取')
    expect(wrapper.text()).toContain('今天的签到奖励还没领')
    expect(wrapper.findAll('.todo-row')).toHaveLength(4)
  })

  it('全部领完时展示已清空状态与推进建议', async () => {
    mockApi.fetchSignInStatus.mockResolvedValue({ claimed_count: 3, signed_today: true, can_sign: false })
    mockApi.fetchTasks.mockResolvedValue({ items: [] } as any)
    mockApi.fetchMails.mockResolvedValue({ items: [] } as any)
    mockApi.offlineRewardStatus.mockResolvedValue({ coin: 0, elapsed_hours: 0, cap_hours: 8 } as any)
    const { wrapper } = mountPage(Endgame)
    await flushPromises()

    expect(wrapper.text()).toContain('0 项待领')
    expect(wrapper.text()).toContain('今日奖励已全部收齐')
    expect(wrapper.findAll('.todo-row.done')).toHaveLength(4)
  })

  it('赛季任务可领奖励一并计入今日待办', async () => {
    mockApi.fetchTasks.mockImplementation((scope = 'daily') =>
      Promise.resolve({
        items: scope === 'season' ? [{ id: 9, done: true, claimed: false }] : [],
      } as any),
    )
    const { wrapper } = mountPage(Endgame)
    await flushPromises()
    expect(mockApi.fetchTasks).toHaveBeenCalledWith('season')
    expect(wrapper.text()).toContain('1 项任务奖励可领')
  })

  it('接口失败不影响两个原entry按钮可达', async () => {
    mockApi.fetchSignInStatus.mockRejectedValue(new Error('断网'))
    mockApi.fetchTasks.mockRejectedValue(new Error('断网'))
    mockApi.fetchMails.mockRejectedValue(new Error('断网'))
    mockApi.offlineRewardStatus.mockRejectedValue(new Error('断网'))
    const { wrapper } = mountPage(Endgame)
    await flushPromises()
    expect(wrapper.findAll('.btn-primary')).toHaveLength(2)
    expect(wrapper.text()).toContain('今日待办刷新失败')
    expect(wrapper.text()).not.toContain('0 项待领')
    // 重试成功后必须把失败提示清掉，并按真实数据重算
    mockApi.fetchSignInStatus.mockResolvedValue({ claimed_count: 2, signed_today: false, can_sign: true })
    mockApi.fetchTasks.mockImplementation((scope = 'daily') =>
      Promise.resolve({ items: scope === 'daily' ? [{ id: 1, done: true, claimed: false }] : [] } as any),
    )
    mockApi.fetchMails.mockResolvedValue({ items: [{ id: 1, claimed: false }] } as any)
    mockApi.offlineRewardStatus.mockResolvedValue({ coin: 120, elapsed_hours: 2, cap_hours: 8 } as any)
    await wrapper.find('[role="alert"] [role="button"]').trigger('click')
    await flushPromises()
    expect(wrapper.text()).not.toContain('今日待办刷新失败')
    expect(wrapper.text()).toContain('4 项待领')
  })
})
