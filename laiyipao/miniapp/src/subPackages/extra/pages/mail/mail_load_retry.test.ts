// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 邮件列表加载失败必须可重试（t971）。
 *
 * 修前 mail.vue 的失败分支只有一行「邮件加载失败，请稍后重试。」，
 * 没有重试入口：用户只能退出页面再进来，且失败原因被吞掉。
 * 这里断言「错误卡（role=alert）→ 点重试 → 再请求一次 → 成功后渲染」。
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
}))

const mockApi = vi.mocked(api, true)

beforeEach(() => {
  installUniMock()
})

afterEach(() => {
  vi.clearAllMocks()
})

describe('邮件列表加载失败可重试（t971）', () => {
  it('失败时显示错误卡与原因；点重试再请求一次，成功后渲染邮件', async () => {
    mockApi.fetchMails
      .mockRejectedValueOnce(new Error('网络开小差'))
      .mockResolvedValueOnce({
        items: [
          {
            id: 1,
            code: 'mail_1',
            title: '补偿邮件',
            body: '正文',
            period: 'daily',
            reward_json: '{"coin":100}',
            claimed: false,
            created_at: '2026-12-21 00:00:00',
          },
        ],
      } as any)

    const { wrapper } = mountPage(Mail)
    await flushPromises()

    const card = wrapper.find('.load-error-card')
    expect(card.exists()).toBe(true)
    expect(card.attributes('role')).toBe('alert')
    expect(card.text()).toContain('邮件加载失败')
    expect(card.text()).toContain('网络开小差')

    await card.find('.load-error-retry').trigger('click')
    await flushPromises()

    expect(mockApi.fetchMails).toHaveBeenCalledTimes(2)
    expect(wrapper.find('.load-error-card').exists()).toBe(false)
    expect(wrapper.find('.mail-card').text()).toContain('补偿邮件')
  })
})
