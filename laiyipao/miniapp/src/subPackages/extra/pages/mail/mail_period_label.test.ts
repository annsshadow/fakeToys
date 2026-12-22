// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 真实缺陷回归：服务端 /mail 下发的 `period` 是英文 key
 * （daily / weekly / onetime，见 server/internal/service/mail.go:32），
 * 但 mail.vue 曾直接 `{{ m.period }}` 上屏 —— 玩家看到的是
 * "daily" / "weekly" / "onetime"，而不是「每日 / 每周 / 一次性」。
 *
 * 与同目录的 claim_guard 测试一致，这里做行为级挂载：
 * mock 三封不同 period 的邮件，断言 .mail-period 显示中文且英文 key 不上屏。
 * 未知 period 仍须原样返回（不吞掉服务端新增周期）。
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

vi.mock('@/utils/telemetry', () => ({
  track: vi.fn(),
}))

const mockApi = vi.mocked(api, true)

function mail(id: number, period: string) {
  return {
    id,
    code: `mail_${id}`,
    title: `邮件 ${id}`,
    body: '正文',
    period,
    reward_json: '{"coin":100}',
    claimed: false,
    created_at: '2026-12-17 00:00:00',
  }
}

async function mountMail(periods: string[]) {
  mockApi.fetchMails.mockResolvedValue({
    items: periods.map((p, i) => mail(i + 1, p)),
  } as any)
  const { wrapper } = mountPage(Mail)
  await flushPromises()
  return wrapper
}

beforeEach(() => {
  installUniMock()
})

afterEach(() => {
  vi.clearAllMocks()
})

describe('mail.vue 邮件周期中文名', () => {
  it('服务端英文 period 翻成中文，英文 key 不上屏', async () => {
    const wrapper = await mountMail(['daily', 'weekly', 'onetime'])
    const periods = wrapper.findAll('.mail-period')
    expect(periods).toHaveLength(3)
    expect(periods[0]!.text()).toBe('每日')
    expect(periods[1]!.text()).toBe('每周')
    expect(periods[2]!.text()).toBe('一次性')
    const all = periods.map((p) => p.text()).join('|')
    expect(all).not.toContain('daily')
    expect(all).not.toContain('weekly')
    expect(all).not.toContain('onetime')
  })

  it('未知 period 原样返回，不吞掉服务端新增周期', async () => {
    const wrapper = await mountMail(['brand_new_period'])
    expect(wrapper.find('.mail-period').text()).toBe('brand_new_period')
  })
})
