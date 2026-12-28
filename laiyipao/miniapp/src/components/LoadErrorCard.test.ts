// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 加载失败卡的可访问性键盘入口：Enter / Space 与点击等价触发重试。
 */
import { describe, it, expect, beforeEach } from 'vitest'
import { mount } from '@vue/test-utils'
import { installUniMock } from '../test/uni-mock'
import LoadErrorCard from './LoadErrorCard.vue'

beforeEach(() => {
  installUniMock()
})

describe('LoadErrorCard 键盘可操作性', () => {
  it('alert 角色与 Enter/Space 重试入口均可用', async () => {
    const wrapper = mount(LoadErrorCard, { props: { title: '配置加载失败', message: '网络断了' } })
    expect(wrapper.find('.load-error-card').attributes('role')).toBe('alert')
    const retry = wrapper.find('.load-error-retry')
    expect(retry.attributes('tabindex')).toBe('0')
    await retry.trigger('keydown.enter')
    await retry.trigger('keydown.space')
    expect(wrapper.emitted('retry')).toHaveLength(2)
  })
})
