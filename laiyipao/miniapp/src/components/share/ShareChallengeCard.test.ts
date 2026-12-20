// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 结算页「分享挑战码」入口组件判据（t394）。
 *
 * 可证伪：旧代码没有这个组件 → import 即红；实现后逐条必绿。
 * 覆盖：生成成功展示码+复制按钮 / 无效码服务端 400 可读提示 /
 *       缺签名密钥 500 可读提示 / 生成中不重复请求 / 复制写剪贴板。
 *
 * 合规：组件不接任何微信 SDK / 不诱导分享 / 无奖励文案；只生成码并复制站内链接。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import ShareChallengeCard from './ShareChallengeCard.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../test/uni-mock'

vi.mock('@/api/client', () => {
  class ApiError extends Error {
    constructor(readonly status: number, readonly code: string, message: string) {
      super(message)
      this.name = 'ApiError'
    }
  }
  return {
    ApiError,
    fetchShareCard: vi.fn(),
  }
})

const mockApi = vi.mocked(api, true)
const CODE = 'eyJsdXZlbF9pZCI6NywiVXNlcl9pZCI6MX0.QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVow'
const CARD = { code: CODE, level_id: 7, title: '第 7 关', difficulty: 2, cover: '' }

let um: ReturnType<typeof installUniMock>

function mountCard(levelId = 7) {
  return mount(ShareChallengeCard, { props: { levelId } })
}

/** 结算页的「分享挑战码」按钮（可证伪锚点：文案 + 事件）。 */
function findGenerateButton(wrapper: ReturnType<typeof mountCard>) {
  return wrapper.findAll('[data-test="share-generate"]')[0]
}

beforeEach(() => {
  um = installUniMock()
  // 组件用可选链调 setClipboardData；测试注入桩以便断言复制内容。
  // 共享 uni-mock 不设该桩，这里用断言扩展，避免改动影响其它测试类型。
  ;(um.mock as unknown as Record<string, unknown>).setClipboardData = vi.fn()
  mockApi.fetchShareCard.mockReset()
  mockApi.fetchShareCard.mockResolvedValue(CARD as any)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('pages/share/ShareChallengeCard.vue 结算页分享入口', () => {
  it('生成成功 → 用 levelId 调生成端点，展示分享码与复制按钮', async () => {
    const w = mountCard(7)
    await findGenerateButton(w).trigger('click')
    await flushPromises()
    expect(mockApi.fetchShareCard).toHaveBeenCalledWith(7)
    expect(w.find('[data-test="share-code"]').text()).toContain(CODE)
    expect(w.find('[data-test="share-copy"]').exists()).toBe(true)
  })

  it('服务端 400（无效关卡）→ 可读提示，不展示码', async () => {
    mockApi.fetchShareCard.mockRejectedValue(new api.ApiError(400, 'bad_input', '关卡不存在'))
    const w = mountCard(999)
    await findGenerateButton(w).trigger('click')
    await flushPromises()
    expect(w.find('[data-test="share-code"]').exists()).toBe(false)
    expect(w.find('[data-test="share-tip"]').text()).toContain('分享码生成失败')
  })

  it('服务端 500（缺签名密钥）→ 可读提示，不展示码', async () => {
    mockApi.fetchShareCard.mockRejectedValue(new api.ApiError(500, 'internal', '签名未配置'))
    const w = mountCard(7)
    await findGenerateButton(w).trigger('click')
    await flushPromises()
    expect(w.find('[data-test="share-code"]').exists()).toBe(false)
    expect(w.find('[data-test="share-tip"]').text()).toContain('分享码生成失败')
  })

  it('生成中再次点击 → 不重复请求（防抖）', async () => {
    let resolve!: (v: any) => void
    mockApi.fetchShareCard.mockImplementation(() => new Promise((r) => { resolve = r }))
    const w = mountCard(7)
    const btn = findGenerateButton(w)
    await btn.trigger('click')
    await btn.trigger('click')
    expect(mockApi.fetchShareCard).toHaveBeenCalledTimes(1)
    resolve(CARD)
    await flushPromises()
  })

  it('复制 → 把落地页链接写进剪贴板，含 share_code 参数', async () => {
    const w = mountCard(7)
    await findGenerateButton(w).trigger('click')
    await flushPromises()
    await w.find('[data-test="share-copy"]').trigger('click')
    const clipboard = (um.mock as unknown as Record<string, unknown>).setClipboardData as ReturnType<typeof vi.fn>
    expect(clipboard).toHaveBeenCalledTimes(1)
    const payload = clipboard.mock.calls[0][0].data as string
    expect(payload).toContain('/subPackages/share/pages/share/share?share_code=')
    expect(payload).toContain(CODE)
  })
})
