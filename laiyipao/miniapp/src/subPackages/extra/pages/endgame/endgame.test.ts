// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 终局与日常页（endgame）：入口跳转的防连点与失败反馈。
 *
 * 该页是全仓唯一没有任何测试的页面（t106 盘点），却承担「签到/任务」和
 * 「邮件」两个子包页面的入口：连点会叠加页面栈，子包下载失败时此前没有任何提示。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Endgame from './endgame.vue'
import { installUniMock } from '../../../../test/uni-mock'
import { mountPage } from '../../../../test/page'
import { track } from '@/utils/telemetry'

vi.mock('@/utils/telemetry', () => ({ track: vi.fn() }))

let um: ReturnType<typeof installUniMock>

beforeEach(() => {
  um = installUniMock()
  vi.clearAllMocks()
})

afterEach(() => {
  vi.useRealTimers()
})

const entryButtons = (wrapper: ReturnType<typeof mountPage>['wrapper']) => wrapper.findAll('.btn-primary')

describe('endgame 终局与日常', () => {
  it('挂载即上报 page_view', async () => {
    mountPage(Endgame)
    await flushPromises()
    expect(track).toHaveBeenCalledWith('page_view', { page: 'endgame' })
  })

  it('「前往签到/任务」跳到签到分包页，「打开邮件」跳到邮件页', async () => {
    vi.useFakeTimers()
    const { wrapper } = mountPage(Endgame)
    const buttons = entryButtons(wrapper)
    expect(buttons).toHaveLength(2)
    await buttons[0].trigger('click')
    // 防连点窗口过后第二个入口才可点
    vi.advanceTimersByTime(601)
    await buttons[1].trigger('click')
    expect(um.mock.navigateTo).toHaveBeenNthCalledWith(1, expect.objectContaining({ url: '/subPackages/extra/pages/signin/signin' }))
    expect(um.mock.navigateTo).toHaveBeenNthCalledWith(2, expect.objectContaining({ url: '/subPackages/extra/pages/mail/mail' }))
  })

  it('连点两次只跳一次（页面栈不叠加）', async () => {
    const { wrapper } = mountPage(Endgame)
    const btn = entryButtons(wrapper)[0]
    await btn.trigger('click')
    await btn.trigger('click')
    expect(um.mock.navigateTo).toHaveBeenCalledTimes(1)
  })

  it('跳转失败 → 明确提示，不静默', async () => {
    um.mock.navigateTo.mockImplementation((opts: any) => {
      opts?.fail?.({ errMsg: 'navigateTo:fail page limit exceeded' })
    })
    const { wrapper } = mountPage(Endgame)
    await entryButtons(wrapper)[0].trigger('click')
    expect(um.mock.showToast).toHaveBeenCalledWith(expect.objectContaining({ title: expect.stringContaining('页面加载失败') }))
  })

  it('防连点窗口结束后可以再次跳转', async () => {
    vi.useFakeTimers()
    const { wrapper } = mountPage(Endgame)
    const btn = entryButtons(wrapper)[0]
    await btn.trigger('click')
    await btn.trigger('click')
    expect(um.mock.navigateTo).toHaveBeenCalledTimes(1)
    vi.advanceTimersByTime(601)
    await btn.trigger('click')
    expect(um.mock.navigateTo).toHaveBeenCalledTimes(2)
  })
})
