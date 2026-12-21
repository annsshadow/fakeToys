// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * SeasonsView 测试（t13）。
 *
 * 赛季页的启停与改期都走同一个 applyPatch 写路径。按钮在 readonly 下隐藏，
 * 但隐藏不是权限边界 —— 直接调用写函数（键盘快捷键 / 状态竞态 / 未来代码路径）
 * 时也必须 fail-closed，否则只读账号仍能发出 PUT。
 */
import { describe, expect, it, vi, beforeEach } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'
import { computed, ref } from 'vue'
import type { SeasonPatch, SeasonView } from '@/api'
import { ADMIN_ROLE_KEY } from '@/utils/adminRole'

const fetchSeasons = vi.hoisted(() => vi.fn())
const updateSeason = vi.hoisted(() => vi.fn())

vi.mock('@/api', () => ({ fetchSeasons, updateSeason }))

import SeasonsView from '@/views/SeasonsView.vue'

function seasonFixture(over: Partial<SeasonView> = {}): SeasonView {
  return {
    id: 1,
    code: 'S1',
    name: '第一赛季',
    starts_on: '2026-01-01T00:00:00Z',
    ends_on: '2026-03-31T00:00:00Z',
    enabled: false,
    ...over,
  }
}

async function mountSeasons(isReadonly: boolean) {
  fetchSeasons.mockResolvedValue({ items: [seasonFixture()] })
  return mount(SeasonsView, {
    global: {
      plugins: [ElementPlus],
      provide: {
        [ADMIN_ROLE_KEY]: {
          role: ref(isReadonly ? 'readonly' : 'admin'),
          name: ref(isReadonly ? '只读账号' : '管理员'),
          isReadonly: computed(() => isReadonly),
        },
      },
    },
  })
}

beforeEach(() => {
  fetchSeasons.mockReset()
  updateSeason.mockReset()
  updateSeason.mockResolvedValue({ item: seasonFixture() })
})

describe('SeasonsView 写路径 readonly 守卫（t13）', () => {
  it('readonly 账号直接调用 applyPatch：不发 PUT', async () => {
    const wrapper = await mountSeasons(true)
    await flushPromises()
    const vm = wrapper.vm as unknown as {
      applyPatch: (row: SeasonView, patch: SeasonPatch, okText: string) => Promise<void>
    }

    await vm.applyPatch(seasonFixture(), { enabled: false }, '已停用赛季')
    await flushPromises()

    expect(updateSeason, '只读账号不得发出赛季写请求，守卫必须在函数级 fail-closed')
      .not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('可写账号仍可调用 applyPatch：正常发一次 PUT', async () => {
    const wrapper = await mountSeasons(false)
    await flushPromises()
    const vm = wrapper.vm as unknown as {
      applyPatch: (row: SeasonView, patch: SeasonPatch, okText: string) => Promise<void>
    }

    await vm.applyPatch(seasonFixture(), { enabled: true }, '已启用赛季')
    await flushPromises()

    expect(updateSeason).toHaveBeenCalledTimes(1)
    expect(updateSeason).toHaveBeenCalledWith(1, { enabled: true })
    wrapper.unmount()
  })
})
