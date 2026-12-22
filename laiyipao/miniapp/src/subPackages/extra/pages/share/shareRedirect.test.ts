// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 旧分享路径兼容壳（t888）。
 *
 * 可证伪点：t881 迁移后旧地址 `/subPackages/extra/pages/share/share`
 * 未注册，30 天 TTL 内的老分享卡片会 404。shim 必须把 query 原样
 * 转给新落地页，且自身不复制解析逻辑。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { mount } from '@vue/test-utils'
import ShareLegacy from './share.vue'
import { buildShareLegacyRedirect } from './shareRedirect'
import { installUniMock } from '../../../../test/uni-mock'
import { triggerUniHook } from '../../../../test/uni-app-stub'

const WELL_SHAPED = 'eyJsdXZlbF9pZCI6NywiVXNlcl9pZCI6MX0.QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVow'
const NEW_PATH = '/subPackages/share/pages/share/share'

describe('buildShareLegacyRedirect 旧路径 query 透传', () => {
  it('share_code 原样带到新路径', () => {
    expect(buildShareLegacyRedirect({ share_code: WELL_SHAPED })).toBe(
      `${NEW_PATH}?share_code=${WELL_SHAPED}`,
    )
  })

  it('未知参数也保留，按原顺序并重新编码', () => {
    expect(buildShareLegacyRedirect({ share_code: WELL_SHAPED, from: '张三', x: 'a b&c' })).toBe(
      `${NEW_PATH}?share_code=${WELL_SHAPED}&from=${encodeURIComponent('张三')}&x=${encodeURIComponent('a b&c')}`,
    )
  })

  it('无 query → 裸新路径，不拼多余的 ?', () => {
    expect(buildShareLegacyRedirect()).toBe(NEW_PATH)
    expect(buildShareLegacyRedirect({})).toBe(NEW_PATH)
    expect(buildShareLegacyRedirect(null)).toBe(NEW_PATH)
  })

  it('同名参数（数组值）逐项保留，不合并', () => {
    expect(buildShareLegacyRedirect({ tag: ['a', 'b'] })).toBe(`${NEW_PATH}?tag=a&tag=b`)
  })
})

describe('旧路径 shim 页面', () => {
  let um: ReturnType<typeof installUniMock>

  beforeEach(() => {
    um = installUniMock()
  })

  afterEach(() => {
    vi.unstubAllGlobals()
    vi.clearAllMocks()
  })

  it('onLoad 拿到 query 后 redirectTo 到新落地页', () => {
    const wrapper = mount(ShareLegacy)
    triggerUniHook(wrapper.vm, 'onLoad', { share_code: WELL_SHAPED, from: 'x' })
    expect(um.mock.redirectTo).toHaveBeenCalledWith(
      expect.objectContaining({ url: `${NEW_PATH}?share_code=${WELL_SHAPED}&from=x` }),
    )
    wrapper.unmount()
  })

  it('redirectTo 失败 → 可读提示，不静默白屏', () => {
    um.mock.redirectTo.mockImplementation((opts: { fail?: (err: unknown) => void }) => {
      opts.fail?.({ errMsg: 'redirectTo:fail' })
    })
    const wrapper = mount(ShareLegacy)
    triggerUniHook(wrapper.vm, 'onLoad', { share_code: WELL_SHAPED })
    expect(um.mock.showToast).toHaveBeenCalledWith(
      expect.objectContaining({ title: expect.stringContaining('失败'), icon: 'none' }),
    )
    wrapper.unmount()
  })
})
