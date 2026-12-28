// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 邮件页体验闭环：统一指标带 / AI 建议 / 筛选 / 一键批量领取 / 统一空态。
 * 批量领取必须沿用 per-id 在途与失败原因隔离，不能因为一封失败吞掉其余成功。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Mail from './mail.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../../../test/uni-mock'
import { mountPage } from '../../../../test/page'

vi.mock('@/api/client', () => ({
  request: vi.fn(() => Promise.resolve({})),
  hasUsableToken: vi.fn(() => false),
  onAuthFailure: vi.fn(() => () => {}),
  fetchMails: vi.fn(),
  claimMail: vi.fn(),
  fetchWallet: vi.fn(),
}))

const mockApi = vi.mocked(api, true)

function sample(id: number, over: Record<string, unknown> = {}) {
  return {
    id,
    code: `mail_${id}`,
    title: `奖励 ${id}`,
    body: '补给内容',
    period: 'daily',
    reward_json: '{"coin":100}',
    claimed: false,
    created_at: '2026-12-27 00:00:00',
    ...over,
  }
}

beforeEach(() => {
  installUniMock()
  mockApi.fetchWallet.mockResolvedValue({ coin: 0, gem: 0, energy: 30, keys: 0, tokens: {} } as any)
})

afterEach(() => {
  vi.clearAllMocks()
})

describe('mail.vue 指标带 / 筛选 / 批量领取', () => {
  it('展示待领统计与 AI 建议；按周期和领取状态筛选结果准确', async () => {
    mockApi.fetchMails.mockResolvedValue({
      items: [
        sample(1, { period: 'daily', claimed: true }),
        sample(2, { period: 'weekly', reward_json: '{"gem":20}' }),
        sample(3, { period: 'onetime' }),
      ],
    } as any)
    const { wrapper } = mountPage(Mail)
    await flushPromises()

    expect(wrapper.text()).toContain('2 封待领')
    expect(wrapper.text()).toContain('AI 领取提醒')
    expect(wrapper.text()).toContain('一键领取全部 2 封')
    expect(wrapper.findAll('.mail-card')).toHaveLength(3)

    const chips = wrapper.findAll('.filter-chip')
    expect(chips).toHaveLength(5)
    await chips[1]!.trigger('click') // 待领取
    expect(wrapper.findAll('.mail-card')).toHaveLength(2)
    await chips[3]!.trigger('click') // 每周
    expect(wrapper.findAll('.mail-card')).toHaveLength(1)
    expect(wrapper.find('.mail-card').text()).toContain('每周')
  })

  it('一键领取全部未领取邮件，已领取的不重复请求；单封失败不影响其余入账', async () => {
    mockApi.fetchMails.mockResolvedValue({
      items: [sample(1, { claimed: true }), sample(2), sample(3)],
    } as any)
    mockApi.claimMail.mockImplementation((id: number) =>
      id === 3 ? Promise.reject(new Error('网络开小差')) : Promise.resolve({ reward: { coin: 100 } } as any),
    )
    const { wrapper } = mountPage(Mail)
    await flushPromises()

    await wrapper.find('.r3-ai-cta').trigger('click')
    await flushPromises()

    expect(mockApi.claimMail).toHaveBeenCalledTimes(2)
    expect(mockApi.claimMail).toHaveBeenCalledWith(2)
    expect(mockApi.claimMail).toHaveBeenCalledWith(3)
    expect(mockApi.fetchWallet).toHaveBeenCalledTimes(1)
    expect(wrapper.text()).toContain('1 封待领')
    expect(wrapper.find('.mail-error').text()).toContain('网络开小差')
    const btns = wrapper.findAll('.mail-card button')
    expect(btns[1]!.text()).toBe('已领取')
    expect(btns[2]!.text()).toBe('领取')
  })

  it('没有邮件时显示统一 r3-empty 空态，并提供去签到入口', async () => {
    mockApi.fetchMails.mockResolvedValue({ items: [] } as any)
    const { wrapper } = mountPage(Mail)
    await flushPromises()
    expect(wrapper.find('.r3-empty').exists()).toBe(true)
    expect(wrapper.find('.r3-empty-title').text()).toBe('暂无邮件')
    await wrapper.find('.r3-empty-action').trigger('click')
    expect(uni.navigateTo).toHaveBeenCalledWith(
      expect.objectContaining({ url: '/subPackages/extra/pages/signin/signin' }),
    )
  })
})
