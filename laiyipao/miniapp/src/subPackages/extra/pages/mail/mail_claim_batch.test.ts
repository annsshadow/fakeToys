// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * #646/#647/#648：邮件一键领取与分页。
 * - #646 批量领取失败项可再次一键重试，已成功项不重复提交；
 * - #647 超过 50 封时不能把当前页当作全量误称「已全部领取」，有分页则能翻到更早未领项；
 * - #648 批量领取统一只刷一次钱包并汇总提示，单封仍单独刷新与提示。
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
  fetchMailsFrom: vi.fn(),
  claimMail: vi.fn(),
  fetchWallet: vi.fn(),
}))

const mockApi = vi.mocked(api, true)

function sample(id: number, over: Record<string, unknown> = {}) {
  return {
    id, code: 'mail_' + id, title: '奖励 ' + id, body: '补给内容', period: 'daily',
    reward_json: '{"coin":100}', claimed: false, created_at: '2026-12-27 00:00:00',
    ...over,
  }
}

beforeEach(() => {
  installUniMock()
  mockApi.fetchMails.mockReset()
  mockApi.fetchMailsFrom.mockReset()
  mockApi.claimMail.mockReset()
  mockApi.fetchWallet.mockResolvedValue({ coin: 0, gem: 0, energy: 30, keys: 0, tokens: {} } as any)
})
afterEach(() => {
  vi.clearAllMocks()
})

describe('#646 一键领取失败项可重试', () => {
  it('全部失败后再点一键领取会重试失败项；已成功项只提交一次', async () => {
    mockApi.fetchMails.mockResolvedValue({ items: [sample(1, { claimed: true }), sample(2), sample(3)] } as any)
    mockApi.claimMail.mockRejectedValueOnce(new Error('临时断网')).mockRejectedValueOnce(new Error('临时断网'))
      .mockResolvedValue({ reward: { coin: 100 } } as any)
    const { wrapper } = mountPage(Mail)
    await flushPromises()

    const cta = () => wrapper.find('.r3-ai-cta')
    expect(cta().text()).toContain('一键领取全部 2 封')
    await cta().trigger('click')
    await flushPromises()
    expect(mockApi.claimMail.mock.calls.map((c) => c[0])).toEqual([2, 3])
    expect(mockApi.fetchWallet).not.toHaveBeenCalled()
    expect(wrapper.text()).toContain('2 封待领')
    expect(cta().text()).toContain('一键领取全部 2 封')

    await cta().trigger('click')
    await flushPromises()
    expect(mockApi.claimMail.mock.calls.map((c) => c[0])).toEqual([2, 3, 2, 3])
    expect(wrapper.text()).not.toContain('领取失败')
    expect(wrapper.text()).toContain('邮件奖励已全部领取')
    expect(mockApi.fetchWallet).toHaveBeenCalledTimes(1)
    wrapper.unmount()
  })

  it('部分失败后第二轮只重试失败项，不重复提交已成功邮件', async () => {
    mockApi.fetchMails.mockResolvedValue({ items: [sample(1), sample(2), sample(3)] } as any)
    mockApi.claimMail.mockImplementation((id: number) =>
      id === 2 ? Promise.reject(new Error('暂时失败')) : Promise.resolve({ reward: {} } as any),
    )
    const { wrapper } = mountPage(Mail)
    await flushPromises()
    await wrapper.find('.r3-ai-cta').trigger('click')
    await flushPromises()
    const first = mockApi.claimMail.mock.calls.map((c) => c[0])
    expect(first).toHaveLength(3)

    mockApi.claimMail.mockClear()
    mockApi.claimMail.mockResolvedValue({ reward: {} } as any)
    await wrapper.find('.result-count .link').trigger('click')
    await flushPromises()
    expect(mockApi.claimMail.mock.calls.map((c) => c[0])).toEqual([2])
    expect(wrapper.text()).toContain('邮件奖励已全部领取')
    wrapper.unmount()
  })
})

describe('#648 批量领取只刷一次钱包并汇总提示', () => {
  it('3 封全成功：3 次 claimMail、1 次钱包刷新、1 次成功提示；单封领取仍单独刷新与提示', async () => {
    mockApi.fetchMails.mockResolvedValue({ items: [sample(1), sample(2), sample(3)] } as any)
    mockApi.claimMail.mockResolvedValue({ reward: {} } as any)
    const { wrapper } = mountPage(Mail)
    await flushPromises()
    ;(uni.showToast as ReturnType<typeof vi.fn>).mockClear()

    await wrapper.find('.r3-ai-cta').trigger('click')
    await flushPromises()
    expect(mockApi.claimMail).toHaveBeenCalledTimes(3)
    expect(mockApi.fetchWallet).toHaveBeenCalledTimes(1)
    expect(uni.showToast).toHaveBeenCalledTimes(1)
    expect(uni.showToast).toHaveBeenCalledWith(expect.objectContaining({ title: '已领取 3 封' }))

    // 新出现一封单独领取：仍走单封刷新与单封提示
    mockApi.fetchMails.mockResolvedValue({ items: [sample(1, { claimed: true }), sample(2, { claimed: true }), sample(3, { claimed: true }), sample(4)] } as any)
    await (wrapper.vm as any).loadMails()
    await flushPromises()
    mockApi.fetchWallet.mockClear()
    ;(uni.showToast as ReturnType<typeof vi.fn>).mockClear()
    await wrapper.find('.mail-card:last-child button').trigger('click')
    await flushPromises()
    expect(mockApi.fetchWallet).toHaveBeenCalledTimes(1)
    expect(uni.showToast).toHaveBeenCalledWith(expect.objectContaining({ title: '已领取 金币 ×100' }))
    wrapper.unmount()
  })

  it('2 成 1 败统一刷一次钱包并汇总成功/失败数；全失败不刷钱包', async () => {
    mockApi.fetchMails.mockResolvedValue({ items: [sample(1), sample(2), sample(3)] } as any)
    mockApi.claimMail.mockImplementation((id: number) =>
      id === 3 ? Promise.reject(new Error('网络错误')) : Promise.resolve({ reward: {} } as any),
    )
    const { wrapper } = mountPage(Mail)
    await flushPromises()
    ;(uni.showToast as ReturnType<typeof vi.fn>).mockClear()
    await wrapper.find('.r3-ai-cta').trigger('click')
    await flushPromises()
    expect(mockApi.fetchWallet).toHaveBeenCalledTimes(1)
    expect(uni.showToast).toHaveBeenCalledWith(expect.objectContaining({ title: '已领取 2 封，1 封失败' }))
    expect(wrapper.find('.mail-error').text()).toContain('网络错误')
    wrapper.unmount()
  })
})

describe('#647 超过 50 封时不谎称全部领完', () => {
  it('50 封已领 + 更早 1 封未领：先如实提示并翻页，领完最后一封才出现完成提示', async () => {
    const recent50 = Array.from({ length: 50 }, (_, i) => sample(51 + i, { claimed: true }))
    mockApi.fetchMails
      .mockResolvedValueOnce({
        items: recent50, has_more: true, next_cursor: 51, unclaimed_count: 1, total: 51,
      } as any)
    mockApi.fetchMailsFrom.mockResolvedValueOnce({
      items: [sample(1, { claimed: false })], has_more: false, next_cursor: 0, unclaimed_count: 1, total: 51,
    } as any)
    mockApi.claimMail.mockResolvedValue({ reward: {} } as any)
    const { wrapper } = mountPage(Mail)
    await flushPromises()

    expect(wrapper.text()).toContain('1 封待领')
    expect(wrapper.text()).toContain('共 51 封')
    expect(wrapper.text()).not.toContain('邮件奖励已全部领取')
    expect(wrapper.find('.load-more').text()).toContain('加载更早邮件')

    await wrapper.find('.load-more').trigger('click')
    await flushPromises()
    expect(mockApi.fetchMailsFrom).toHaveBeenCalledWith(51)
    expect(wrapper.findAll('.mail-card')).toHaveLength(51)
    expect(wrapper.text()).toContain('还有 1 封「奖励 1」奖励待领取')

    await wrapper.find('.result-count .link').trigger('click')
    await flushPromises()
    expect(mockApi.claimMail).toHaveBeenCalledWith(1)
    expect(wrapper.text()).toContain('邮件奖励已全部领取')
    expect(wrapper.find('.load-more').exists()).toBe(false)
    wrapper.unmount()
  })

  it('旧接口只给 50 条无分页信息时，也不把当前页误报为全部领完', async () => {
    const recent50 = Array.from({ length: 50 }, (_, i) => sample(51 + i, { claimed: true }))
    mockApi.fetchMails.mockResolvedValue({ items: recent50 } as any)
    const { wrapper } = mountPage(Mail)
    await flushPromises()
    expect(wrapper.text()).not.toContain('邮件奖励已全部领取')
    expect(wrapper.text()).toContain('更早邮件暂不可见')
    wrapper.unmount()
  })
})
