// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R-DIAG 线上白屏回归：AppShell 设计器中心块（v-if=studioVisible）的
 * :aria-current 曾写成 isActive(item.path)，但 item 只在上方两个 v-for 内有效，
 * 块内 item 编译为 _ctx.item === undefined，读 .path 抛 TypeError。
 * 仅 admin/designer 角色（studioVisible=true）触发，导致 PC 首页白屏。
 *
 * 本契约用 jsdom 真挂载 SFC，捕获 Vue render 错误并断言设计器中心 nav-item
 * 的 aria-current 行为；不是源码级 toContain 自证。
 */
import { createApp, h, type App, type Component, type VNode } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import AppShell from './AppShell.vue'
import { studioNav } from './pcPrimaryNav'

// 双向反证软化开关：改为 false 时决定性断言整体失效，旧实现也应全绿。
const STRICT = true

const harness = vi.hoisted(() => ({
  roles: ['admin'] as string[],
  routePath: '/app/studio' as string,
}))

vi.mock('@oa4rust/sdk', () => ({
  useSession: () => ({ state: { user: { name: '测试管理员', roles: harness.roles.slice() } } }),
  useTheme: () => ({ theme: { value: 'dark' }, toggleTheme: () => {} }),
}))

vi.mock('vue-router', () => ({
  useRoute: () => ({ path: harness.routePath, meta: {} }),
  useRouter: () => ({ push: () => {}, replace: () => {} }),
}))

type Mounted = { app: App; host: HTMLElement; errors: unknown[] }
const mounted: Mounted[] = []

function mountShell(roles: string[], routePath: string): Mounted {
  harness.roles = roles
  harness.routePath = routePath
  const host = document.createElement('div')
  document.body.appendChild(host)
  const errors: unknown[] = []
  const app = createApp(AppShell)
  app.config.errorHandler = (err: unknown) => { errors.push(err) }
  app.component('router-link', {
    props: ['to'],
    setup(_props: Record<string, unknown>, { slots }: { slots: { default?: () => VNode[] } }) {
      return () => h('a', null, slots.default?.())
    },
  })
  app.component('router-view', {
    setup(_props: Record<string, unknown>, { slots }: { slots: { default?: (props: { Component: Component }) => VNode[] } }) {
      return () => slots.default?.({ Component: { render: () => null } }) ?? null
    },
  })
  try {
    app.mount(host)
  } catch (err) {
    errors.push(err)
  }
  const entry: Mounted = { app, host, errors }
  mounted.push(entry)
  return entry
}

function studioItem(host: HTMLElement): HTMLElement | null {
  const items = Array.from(host.querySelectorAll<HTMLElement>('.nav-item'))
  return items.find((el) => (el.textContent ?? '').includes('设计器中心')) ?? null
}

beforeEach(() => {
  document.body.innerHTML = ''
  mounted.length = 0
})

afterEach(() => {
  for (const entry of mounted) entry.app.unmount()
  document.body.innerHTML = ''
})

describe('R-DIAG AppShell 设计器中心 aria-current 越界变量崩溃', () => {
  it('admin 角色真挂载不抛错，设计器中心 aria-current 由 studioNav.path 决定', () => {
    const { host, errors } = mountShell(['admin'], '/app/studio')
    if (STRICT) {
      expect(errors, 'render 不得抛 TypeError（旧实现读 _ctx.item.path）').toEqual([])
    }
    const item = studioItem(host)
    if (STRICT) {
      expect(item, '设计器中心 nav-item 必须真实渲染').not.toBeNull()
      expect(studioNav.path).toBe('/app/studio')
      expect(item?.getAttribute('aria-current')).toBe('page')
    }
  })

  it('designer 角色在子路由下同样不崩，且 aria-current 命中父级设计器中心', () => {
    const { host, errors } = mountShell(['designer'], '/app/studio/config')
    if (STRICT) {
      expect(errors, 'designer 角色同样不应触发越界变量').toEqual([])
      const item = studioItem(host)
      expect(item, '设计器中心 nav-item 必须真实渲染').not.toBeNull()
      expect(item?.getAttribute('aria-current')).toBe('page')
    }
  })

  it('普通角色不渲染设计器中心块（对照组：旧实现本就通过）', () => {
    const { host, errors } = mountShell(['viewer'], '/app/dashboard')
    expect(errors).toEqual([])
    expect(studioItem(host)).toBeNull()
  })

  it('离开设计器路由后 aria-current 消失，证明不是恒定常量', () => {
    const { host, errors } = mountShell(['admin'], '/app/workbench/today')
    if (STRICT) {
      expect(errors, '普通路由下同样不应抛错').toEqual([])
      const item = studioItem(host)
      expect(item, '设计器中心 nav-item 必须真实渲染').not.toBeNull()
      expect(item?.getAttribute('aria-current')).toBeNull()
    }
  })
})
