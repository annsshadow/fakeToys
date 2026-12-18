// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// @vitest-environment node
/**
 * 登录落地页契约：/dashboard 已裁撤，登录成功与 OAuth 回调都不得再跳过去。
 * R193 锁定的是 resolveSafeRedirect 的同源防护默认值；本契约只在其后追加落地层收敛，不改 R193。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createMemoryHistory, createRouter } from 'vue-router'
import { describe, expect, it } from 'vitest'
import { DEFAULT_LANDING, resolveLandingPath } from './safeRedirect'

const mainPath = resolve(import.meta.dirname, '../../../apps/desktop/src/main.ts')
const loginPath = resolve(import.meta.dirname, '../../ui/src/components/LoginScreen.vue')
const oauthPath = resolve(import.meta.dirname, '../../ui/src/views/OAuthCallback.vue')

function isUsableWithRouter(router: ReturnType<typeof createRouter>, path: string): boolean {
  const resolved = router.resolve(path)
  return typeof resolved.name === 'string' && resolved.name !== 'Login'
}

describe('登录落地页必须是已注册路由', () => {
  it('默认落地页是工作台今日，桌面路由表已注册且不再有 /dashboard', () => {
    expect(DEFAULT_LANDING).toBe('/workbench/today')
    const mainSource = readFileSync(mainPath, 'utf8')
    expect(mainSource).toContain("path: '/workbench/today'")
    expect(mainSource).not.toContain("path: '/dashboard'")
  })

  it('已注册且非登录页的目标原样保留', () => {
    expect(resolveLandingPath('/approval/todo', () => true)).toBe('/approval/todo')
  })

  it('未知/已裁撤目标与登录页自身都回落到默认落地页', () => {
    expect(resolveLandingPath('/dashboard', () => false)).toBe(DEFAULT_LANDING)
    expect(resolveLandingPath('/login', (path) => path !== '/login')).toBe(DEFAULT_LANDING)
  })

  it('真实 router：catch-all 命中的未知路径没有路由名，工作台有', () => {
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [
        { path: '/login', name: 'Login', component: { render: () => null } },
        { path: '/workbench/today', name: 'WorkbenchToday', component: { render: () => null } },
        { path: '/:pathMatch(.*)*', redirect: '/login' },
      ],
    })
    expect(isUsableWithRouter(router, '/workbench/today')).toBe(true)
    expect(isUsableWithRouter(router, '/dashboard')).toBe(false)
    expect(isUsableWithRouter(router, '/login')).toBe(false)
  })

  it('LoginScreen 仍先做同源收敛，再接入落地页收敛', () => {
    const source = readFileSync(loginPath, 'utf8')
    expect(source).toContain('resolveSafeRedirect(route.query.redirect)')
    expect(source).toContain('resolveLandingPath(')
    expect(source).not.toContain("replace('/dashboard')")
  })

  it('OAuth 回调不再硬编码已裁撤的 /dashboard', () => {
    const source = readFileSync(oauthPath, 'utf8')
    expect(source).not.toContain("'/dashboard'")
    expect(source).toContain('DEFAULT_LANDING')
  })

  it('已登录用户经未知路径重定向到登录页时由守卫送回工作台', () => {
    const mainSource = readFileSync(mainPath, 'utf8')
    expect(mainSource).toContain("if (to.name === 'Login' && to.redirectedFrom)")
    expect(mainSource).toContain("if (session.isAuthenticated) return { name: 'WorkbenchToday' }")
  })
})
