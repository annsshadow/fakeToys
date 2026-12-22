// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t371：跨页「跳用户详情」业务闭环契约。
 *
 * 5 个后台视图（Battles/Economy/Defenses/Content/Recomputes）的 openUserDetail
 * 一律 `router.push({ path: '/users', query: { user_id } })`，期望 UsersView 挂载时
 * 读 query.user_id 自动开详情抽屉。但真实路由表（src/router/index.ts）里用户页是
 * /admin 的 child，完整路径是 /admin/users，末尾有 catch-all → /admin/dashboard。
 * 因此 push('/users') 会被 catch-all 吞掉、重定向到看板，user_id 丢失，
 * 详情抽屉永远打不开 —— 这是「按钮点了没反应」的真实线上缺口。
 *
 * 此前 view 测试的假路由表恰好写了 `{ path: '/users' }`，与错误路径一致，
 * 所以测试全绿却掩盖了 bug。本契约**复刻真实路由表的 catch-all**，
 * 修复前 RED（落在 /admin/dashboard）、修复后 GREEN（落在 /admin/users?user_id=9）。
 */
import { flushPromises, mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'
import { createMemoryHistory, createRouter } from 'vue-router'
import { describe, expect, it, vi } from 'vitest'

const fetchDefenses = vi.hoisted(() => vi.fn())
const fetchAdminDefenseChallenges = vi.hoisted(() => vi.fn())

vi.mock('@/api', () => ({ fetchDefenses, fetchAdminDefenseChallenges }))

import DefensesView from '@/views/DefensesView.vue'

function defenseFixture() {
  return {
    id: 1,
    owner_id: 9,
    owner_name: '铁壁玩家',
    name: '铁壁',
    power: 8000,
    element_coverage: 4,
    mastery_done: 6,
    wins: 50,
    losses: 50,
    shielded_until: '',
    snapshot_hash: 'hash0123456789abcdef',
    updated_at: '2026-01-15T12:00:00Z',
  }
}

/** 复刻真实路由表的关键形状：/admin/users 是 /admin 的 child，且末尾有 catch-all。 */
async function makeRealisticRouter() {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/admin/dashboard', name: 'dashboard', component: { template: '<div />' } },
      {
        path: '/admin',
        component: { template: '<div />' },
        children: [{ path: 'users', name: 'users', component: { template: '<div />' } }],
      },
      // 与 src/router/index.ts:36 一致 —— 未知路径一律吞到看板。
      { path: '/:pathMatch(.*)*', redirect: '/admin/dashboard' },
    ],
  })
  await router.push('/admin/dashboard')
  await router.isReady()
  return router
}

describe('t371 跳用户详情：真实路由表下不可被 catch-all 吞掉', () => {
  it('点属主昵称落在 /admin/users?user_id=9，且 query 完整保留', async () => {
    fetchDefenses.mockResolvedValue({ items: [defenseFixture()], total: 1 })
    const router = await makeRealisticRouter()
    const wrapper = mount(DefensesView, { global: { plugins: [ElementPlus, router] } })
    await flushPromises()

    const link = wrapper.find('.el-table .el-button.is-link')
    expect(link.exists(), '找不到属主列链接').toBe(true)
    await link.trigger('click')
    await flushPromises()

    expect(router.currentRoute.value.path).toBe('/admin/users')
    expect(router.currentRoute.value.query.user_id).toBe('9')
    wrapper.unmount()
  })
})
