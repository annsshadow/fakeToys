// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 邮件领取的失败反馈与在途互斥（行为级回归）。
 *
 * 修前 mail.vue 的 catch 是空的：领取失败（断网 / 服务端 400）后按钮回到「领取」，
 * 页面上没有任何提示，玩家不知道奖励到没到账，只能反复点。
 * 另外在途守卫只记了「当前是哪一个 id」的 claiming 单值：先点 A、再点 B 时，
 * claiming 被 B 覆盖，A 的按钮立刻重新可点，可以再发一次 claimMail(A)；
 * A 先返回时 finally 又把 claiming 清空，把仍在途的 B 也一起解锁。
 * 这里按 id 独立记录在途态，失败原因上屏（role=alert），重试成功后清掉。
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

function mail(id: number, over: Record<string, unknown> = {}) {
  return {
    id,
    code: `mail_${id}`,
    title: `邮件 ${id}`,
    body: '正文',
    period: 'daily',
    reward_json: '{"coin":100}',
    claimed: false,
    created_at: '2026-12-17 00:00:00',
    ...over,
  }
}

interface Deferred<T> {
  promise: Promise<T>
  resolve: (v: T) => void
  reject: (e: unknown) => void
}
function deferred<T>(): Deferred<T> {
  let resolve!: (v: T) => void
  let reject!: (e: unknown) => void
  const promise = new Promise<T>((res, rej) => {
    resolve = res
    reject = rej
  })
  return { promise, resolve, reject }
}

async function mountMail(items: ReturnType<typeof mail>[]) {
  mockApi.fetchMails.mockResolvedValue({ items } as any)
  const { wrapper } = mountPage(Mail)
  await flushPromises()
  return wrapper
}

beforeEach(() => {
  installUniMock()
  mockApi.fetchWallet.mockResolvedValue({ coin: 0, gem: 0, energy: 30, keys: 0, tokens: {} } as any)
})

afterEach(() => {
  vi.clearAllMocks()
})

describe('原生 <button> 键盘可达（t533）', () => {
  it('领取按钮按 Enter 与点击走同一条 claim', async () => {
    // uni-app H5 的 <button> 渲染为不可聚焦的 <uni-button>：补 role/tabindex
    // + keydown 复用 @click 表达式后，键盘用户才能领取。
    mockApi.claimMail.mockResolvedValue({ reward: { coin: 100 } } as any)
    const wrapper = await mountMail([mail(1)])
    const btn = wrapper.find('.btn-primary')
    expect(btn.attributes('role')).toBe('button')
    expect(btn.attributes('tabindex')).toBe('0')
    await btn.trigger('keydown.enter')
    await flushPromises()
    expect(mockApi.claimMail).toHaveBeenCalledWith(1)
  })
})

describe('邮件领取的失败反馈', () => {
  it('领取失败时把原因显示为 alert，按钮恢复可重试；重试成功后提示消失并标为已领取', async () => {
    const d1 = deferred<any>()
    const d2 = deferred<any>()
    mockApi.claimMail.mockReturnValueOnce(d1.promise).mockReturnValueOnce(d2.promise)
    const wrapper = await mountMail([mail(1)])

    const btn = wrapper.find('.mail-card button')
    expect(btn.text()).toBe('领取')
    await btn.trigger('click')

    d1.reject(new Error('邮件不存在或已领取'))
    await flushPromises()

    const alert = wrapper.find('.mail-error')
    expect(alert.exists()).toBe(true)
    expect(alert.attributes('role')).toBe('alert')
    expect(alert.text()).toContain('邮件不存在或已领取')
    expect(btn.text()).toBe('领取')
    expect(btn.attributes('disabled')).toBeUndefined()

    await btn.trigger('click')
    expect(mockApi.claimMail).toHaveBeenCalledTimes(2)
    d2.resolve({ reward: { coin: 100 } })
    await flushPromises()

    expect(wrapper.find('.mail-error').exists()).toBe(false)
    expect(btn.text()).toBe('已领取')
    expect(btn.attributes('disabled')).toBeDefined()
  })
})

describe('邮件领取的在途互斥', () => {
  it('先点 A 再点 B 时 A 仍保持领取中且不能再发请求；B 返回也不解除 A 的在途态', async () => {
    const dA = deferred<any>()
    const dB = deferred<any>()
    mockApi.claimMail.mockImplementation((id: number) =>
      id === 1 ? dA.promise : dB.promise,
    )
    const wrapper = await mountMail([mail(1), mail(2)])
    const btns = wrapper.findAll('.mail-card button')
    expect(btns).toHaveLength(2)

    await btns[0]!.trigger('click')
    expect(btns[0]!.attributes('disabled')).toBeDefined()
    expect(btns[0]!.text()).toBe('领取中…')

    // A 仍在途时去领第二封：B 可点，但不得把 A 的按钮/文案解锁
    await btns[1]!.trigger('click')
    expect(btns[1]!.attributes('disabled')).toBeDefined()
    expect(btns[1]!.text()).toBe('领取中…')
    expect(btns[0]!.attributes('disabled')).toBeDefined()
    expect(btns[0]!.text()).toBe('领取中…')

    // 强行再点仍在途的 A（真实浏览器 disabled 已挡，这里验证函数自身也有守卫）
    await btns[0]!.trigger('click')
    expect(mockApi.claimMail.mock.calls.filter((c) => c[0] === 1)).toHaveLength(1)

    // B 先返回：只解锁 B，A 仍进行中
    dB.resolve({ reward: { gem: 20 } })
    await flushPromises()
    expect(btns[1]!.text()).toBe('已领取')
    expect(btns[0]!.attributes('disabled')).toBeDefined()
    expect(btns[0]!.text()).toBe('领取中…')

    // A 失败：解锁并显示原因；B 的状态不受影响
    dA.reject(new Error('网络开小差'))
    await flushPromises()
    expect(btns[0]!.text()).toBe('领取')
    expect(btns[0]!.attributes('disabled')).toBeUndefined()
    expect(wrapper.find('.mail-error').text()).toContain('网络开小差')
    expect(btns[1]!.text()).toBe('已领取')
    expect(mockApi.claimMail).toHaveBeenCalledTimes(2)
  })

  it('已领取的邮件不再发领取请求，失败后重试期间不会重复发起同一封的请求', async () => {
    const d = deferred<any>()
    mockApi.claimMail.mockReturnValueOnce(d.promise)
    const wrapper = await mountMail([mail(3, { claimed: true }), mail(4)])
    const btns = wrapper.findAll('.mail-card button')

    // 已领取行直接 disabled；即使触发点击也不发请求
    expect(btns[0]!.text()).toBe('已领取')
    await btns[0]!.trigger('click')
    expect(mockApi.claimMail).not.toHaveBeenCalled()

    // 第 4 封重试成功，A 成功路径不再残留错误态
    await btns[1]!.trigger('click')
    await btns[1]!.trigger('click')
    expect(mockApi.claimMail).toHaveBeenCalledTimes(1)
    expect(mockApi.claimMail).toHaveBeenCalledWith(4)
    d.resolve({ reward: { coin: 100 } })
    await flushPromises()
    expect(btns[1]!.text()).toBe('已领取')
  })
})

describe('邮件领取后的钱包同步', () => {
  it('claimMail resolve 后刷新钱包恰一次，客户端余额同步服务端入账', async () => {
    mockApi.fetchMails.mockResolvedValue({ items: [mail(5, { reward_json: '{"energy":30}' })] } as any)
    mockApi.claimMail.mockResolvedValue({ reward: { energy: 30 } } as any)
    const { wrapper, store } = mountPage(Mail)
    await flushPromises()
    expect(store.wallet.energy).toBe(0)

    await wrapper.find('.mail-card button').trigger('click')
    await flushPromises()

    expect(mockApi.fetchWallet).toHaveBeenCalledTimes(1)
    expect(store.wallet.energy).toBe(30)
    expect(wrapper.find('.mail-card button').text()).toBe('已领取')
  })

  it('claimMail reject 时不刷新钱包，也不残留已领取状态', async () => {
    mockApi.fetchMails.mockResolvedValue({ items: [mail(6)] } as any)
    mockApi.claimMail.mockRejectedValue(new Error('邮件不存在或已领取'))
    const { wrapper, store } = mountPage(Mail)
    await flushPromises()

    await wrapper.find('.mail-card button').trigger('click')
    await flushPromises()

    expect(mockApi.fetchWallet).not.toHaveBeenCalled()
    expect(store.wallet.energy).toBe(0)
    expect(wrapper.find('.mail-card button').text()).toBe('领取')
    expect(wrapper.find('.mail-error').text()).toContain('邮件不存在或已领取')
  })
})
