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
    // 平台在跳转结束时回调 complete，守卫据此释放
    um.mock.navigateTo.mockImplementation((opts: any) => { opts?.complete?.({}) })
    const { wrapper } = mountPage(Endgame)
    const buttons = entryButtons(wrapper)
    expect(buttons).toHaveLength(2)
    await buttons[0].trigger('click')
    await buttons[1].trigger('click')
    expect(um.mock.navigateTo).toHaveBeenNthCalledWith(1, expect.objectContaining({ url: '/subPackages/extra/pages/signin/signin' }))
    expect(um.mock.navigateTo).toHaveBeenNthCalledWith(2, expect.objectContaining({ url: '/subPackages/extra/pages/mail/mail' }))
  })

  it('t533 原生 <button> 键盘可达：Enter 与点击走同一跳转路径', async () => {
    um.mock.navigateTo.mockImplementation((opts: any) => { opts?.complete?.({}) })
    const { wrapper } = mountPage(Endgame)
    const btn = entryButtons(wrapper)[0]
    expect(btn.attributes('role')).toBe('button')
    expect(btn.attributes('tabindex')).toBe('0')
    await btn.trigger('keydown.enter')
    expect(um.mock.navigateTo).toHaveBeenCalledWith(expect.objectContaining({ url: '/subPackages/extra/pages/signin/signin' }))
  })

  it('连点两次只跳一次（页面栈不叠加）', async () => {
    const { wrapper } = mountPage(Endgame)
    const btn = entryButtons(wrapper)[0]
    await btn.trigger('click')
    await btn.trigger('click')
    expect(um.mock.navigateTo).toHaveBeenCalledTimes(1)
  })

  it('慢网：分包下载未完成时仍防连点，complete 后才释放', async () => {
    let pending: any = null
    um.mock.navigateTo.mockImplementation((opts: any) => { pending = opts })
    const { wrapper } = mountPage(Endgame)
    const btn = entryButtons(wrapper)[0]
    await btn.trigger('click')
    await btn.trigger('click')
    expect(um.mock.navigateTo).toHaveBeenCalledTimes(1)
    pending?.complete?.({})
    await flushPromises()
    await btn.trigger('click')
    expect(um.mock.navigateTo).toHaveBeenCalledTimes(2)
  })

  it('跳转失败 → 明确提示，且立即释放守卫', async () => {
    um.mock.navigateTo.mockImplementation((opts: any) => {
      opts?.fail?.({ errMsg: 'navigateTo:fail page limit exceeded' })
    })
    const { wrapper } = mountPage(Endgame)
    const btn = entryButtons(wrapper)[0]
    await btn.trigger('click')
    expect(um.mock.showToast).toHaveBeenCalledWith(expect.objectContaining({ title: expect.stringContaining('页面加载失败') }))
    await btn.trigger('click')
    expect(um.mock.navigateTo).toHaveBeenCalledTimes(2)
  })

  it('平台永不回调时，安全超时释放守卫', async () => {
    vi.useFakeTimers()
    um.mock.navigateTo.mockImplementation(() => {})
    const { wrapper } = mountPage(Endgame)
    const btn = entryButtons(wrapper)[0]
    await btn.trigger('click')
    await btn.trigger('click')
    expect(um.mock.navigateTo).toHaveBeenCalledTimes(1)
    // 安全超时 10s（见 endgame.vue），避免 complete 永不回调时入口永久锁死
    vi.advanceTimersByTime(10_001)
    await btn.trigger('click')
    expect(um.mock.navigateTo).toHaveBeenCalledTimes(2)
  })

  it('卸载后迟到的 fail/complete 不弹提示、不复活守卫', async () => {
    let pending: any = null
    um.mock.navigateTo.mockImplementation((opts: any) => { pending = opts })
    const { wrapper } = mountPage(Endgame)
    await entryButtons(wrapper)[0].trigger('click')
    wrapper.unmount()
    pending?.fail?.({ errMsg: 'late' })
    pending?.complete?.({})
    await flushPromises()
    expect(um.mock.showToast).not.toHaveBeenCalled()
  })
})
