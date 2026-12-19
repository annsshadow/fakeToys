// SPDX-License-Identifier: AGPL-3.0-or-later

// @vitest-environment jsdom
/**
 * t535 ④ 操作反馈的组件级验证：选关页「体力不足」不再只弹一次 toast
 * 就结束 —— 按钮会抖动，按钮旁还常驻一行写明「本次/当前/还需」的差额文案。
 *
 * 覆盖：
 *  - 体力不足：按钮出现 shake 类 + 常驻文案（写明本次消耗与当前体力）
 *  - 文案跟随真实钱包：3/6 → 还需 3（不许写死）
 *  - 动画 500ms 后自动摘掉 shake（不会一直抖）
 *  - 体力充足：无 shake、无文案，导航照旧
 *  - 未解锁关卡（不导航）连点两次：shake 可重复触发
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Stage from './stage.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../test/uni-mock'
import { triggerUniHook } from '../../test/uni-app-stub'
import { mountPage } from '../../test/page'
import { makeConfig, makeLevel } from '../../test/fixtures'

vi.mock('@/api/client', () => ({
  guestLogin: vi.fn(),
  fetchConfigIfVersion: vi.fn(),
  fetchLevel: vi.fn(),
  fetchWallet: vi.fn(),
  fetchMe: vi.fn(),
  fetchLoadout: vi.fn(),
  saveLoadout: vi.fn(),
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

let um: ReturnType<typeof installUniMock>

const LEVELS = [
  makeLevel({ id: 1, chapter: 1, energy_cost: 6 }),
  makeLevel({ id: 2, chapter: 1, energy_cost: 6 }),
]

function wallet(energy: number) {
  return { coin: 1, gem: 2, energy, keys: 4, tokens: {} }
}

beforeEach(() => {
  um = installUniMock()
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  })
  mockApi.fetchConfigIfVersion.mockResolvedValue({
    status: 'modified',
    config: makeConfig({ levels: LEVELS }),
    serverTimeMs: 0,
  })
  mockApi.fetchLevel.mockResolvedValue({ level: LEVELS[1], enemies: [], waves: [] } as never)
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.diagnose.mockResolvedValue({
    stage: 'mid_game', confidence: 0, title: '', detail: '', suggestions: [],
    failed_times: 0, stuck: false,
  })
  mockApi.fetchMyStars.mockResolvedValue({ stars: {} })
  mockApi.fetchMyLevelCoach.mockResolvedValue({
    window_days: 30, window_from: '2026-10-25', window_to: '2026-11-24', items: [],
  } as never)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
  vi.useRealTimers()
})

async function open() {
  const { wrapper } = mountPage(Stage)
  await flushPromises()
  triggerUniHook(wrapper.vm, 'onLoad', {})
  await flushPromises()
  return wrapper
}

/** 选中第 index 个关卡格（0 = 第 1 关，默认已解锁）。 */
async function pickLevel(wrapper: any, index = 0) {
  const cells = wrapper.findAll('.level-cell')
  expect(cells.length, '选关页必须有关卡可点的格子').toBeGreaterThan(index)
  await cells[index]!.trigger('click')
  await flushPromises()
}

async function startBtn(wrapper: any) {
  const btn = wrapper.find('.btn-primary.start-btn')
  expect(btn.exists()).toBe(true)
  return btn
}

describe('stage.vue t535 体力开关的可见反馈', () => {
  it('体力不足：按钮 shake + 常驻文案写明本次消耗与当前体力；动画到期自动摘掉', async () => {
    mockApi.fetchWallet.mockResolvedValue(wallet(0) as never)
    const wrapper = await open()
    await pickLevel(wrapper)
    const btn = await startBtn(wrapper)
    vi.useFakeTimers()
    await btn.trigger('click')
    await flushPromises()

    // 视觉反馈落地在按钮上（shake），且不只靠一次 toast
    expect(btn.classes()).toContain('shake')

    const note = wrapper.find('.energy-gate-text')
    expect(note.exists(), '体力不足必须在按钮旁留下可读文案').toBe(true)
    const text = note.text()
    expect(text).toContain('6') // 真实关卡体力消耗
    expect(text).toContain('0') // 真实钱包余额
    expect(text).toMatch(/体力不足/)

    // 500ms 后动画结束，shake 被摘掉（不会一直抖）
    vi.advanceTimersByTime(600)
    await flushPromises()
    expect(wrapper.find('.start-btn').classes()).not.toContain('shake')
  })

  it('文案跟随真实钱包：体力 3 / 关卡 6 → 缺 3（不许写死「体力不足」四个字）', async () => {
    mockApi.fetchWallet.mockResolvedValue(wallet(3) as never)
    const wrapper = await open()
    await pickLevel(wrapper)
    await (await startBtn(wrapper)).trigger('click')
    await flushPromises()

    const text = wrapper.find('.energy-gate-text').text()
    expect(text).toContain('3')
    expect(text).toContain('6')
  })

  it('体力充足：无 shake、无文案，正常导航进战斗页', async () => {
    mockApi.fetchWallet.mockResolvedValue(wallet(30) as never)
    const wrapper = await open()
    await pickLevel(wrapper)
    const btn = await startBtn(wrapper)
    await btn.trigger('click')
    await flushPromises()

    expect(btn.classes()).not.toContain('shake')
    expect(wrapper.find('.energy-gate-text').exists()).toBe(false)
    expect(um.mock.navigateTo).toHaveBeenCalledTimes(1)
  })

  it('未解锁关卡连点两次：shake 可重复触发，且始终不导航', async () => {
    mockApi.fetchWallet.mockResolvedValue(wallet(0) as never)
    const wrapper = await open()
    await pickLevel(wrapper, 1) // 第 2 关默认未解锁 → 不会导航，也就没有在途锁
    vi.useFakeTimers()
    await (await startBtn(wrapper)).trigger('click')
    await flushPromises()
    expect(wrapper.find('.start-btn').classes()).toContain('shake')

    // 让第一轮动画结束
    vi.advanceTimersByTime(600)
    await flushPromises()
    expect(wrapper.find('.start-btn').classes()).not.toContain('shake')

    // 第二次点击必须重新触发（同名类不重放动画 → 实现要先摘再挂）
    await wrapper.find('.start-btn').trigger('click')
    await flushPromises()
    expect(wrapper.find('.start-btn').classes()).toContain('shake')
    expect(um.mock.navigateTo).not.toHaveBeenCalled()
  })
})
