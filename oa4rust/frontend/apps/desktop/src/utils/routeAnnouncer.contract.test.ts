// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
import fs from 'node:fs'
import path from 'node:path'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { RouteLocationNormalized } from 'vue-router'
import { createRouteAnnouncer } from './routeAnnouncer'

function route(title?: string): RouteLocationNormalized {
  return { meta: title === undefined ? {} : { title } } as RouteLocationNormalized
}

function announcer() {
  return createRouteAnnouncer(document)
}

let dispose: (() => void) | undefined

beforeEach(() => {
  document.body.innerHTML = ''
  vi.useRealTimers()
})

afterEach(() => {
  dispose?.()
  dispose = undefined
  document.body.innerHTML = ''
  vi.useRealTimers()
})

function region(): HTMLElement | null {
  return document.getElementById('route-announcer')
}

describe('routeAnnouncer 路由导航无障碍（WCAG 2.4.3 / 4.1.3）', () => {
  it('导航后把「已切换到：<title>」写入 polite live region', () => {
    const a = announcer()
    dispose = a.dispose
    a.announce(route('工作台'))
    const live = region()
    expect(live).not.toBeNull()
    expect(live!.getAttribute('role')).toBe('status')
    expect(live!.getAttribute('aria-live')).toBe('polite')
    expect(live!.getAttribute('aria-atomic')).toBe('true')
    expect(live!.textContent).toBe('已切换到：工作台')
  })

  it('焦点移到 #main-content 并补 tabindex=-1', () => {
    const main = document.createElement('main')
    main.id = 'main-content'
    document.body.appendChild(main)
    const a = announcer()
    dispose = a.dispose
    a.announce(route('组织架构'))
    expect(main.getAttribute('tabindex')).toBe('-1')
    expect(document.activeElement).toBe(main)
  })

  it('后续导航更新同一 live region 的文案；无 title 使用兜底文案', () => {
    const a = announcer()
    dispose = a.dispose
    a.announce(route('工作台'))
    a.announce(route('文件管理'))
    expect(region()!.textContent).toBe('已切换到：文件管理')
    a.announce(route())
    expect(region()!.textContent).toBe('页面已切换')
  })

  it('无 #main-content（登录/SSO 路由）时仅播报、不抛错', () => {
    const a = announcer()
    dispose = a.dispose
    expect(() => a.announce(route('登录'))).not.toThrow()
    expect(region()!.textContent).toBe('已切换到：登录')
    expect(document.activeElement).toBe(document.body)
  })

  it('#main-content 延迟挂载时重试聚焦', () => {
    vi.useFakeTimers()
    const a = announcer()
    dispose = a.dispose
    a.announce(route('工作台')) // 此刻无 main
    const main = document.createElement('main')
    main.id = 'main-content'
    document.body.appendChild(main)
    vi.advanceTimersByTime(100)
    expect(document.activeElement).toBe(main)
  })

  it('dispose 移除 live region，且取消待执行的重试聚焦', () => {
    vi.useFakeTimers()
    const a = announcer()
    a.announce(route('工作台')) // 无 main → 排队重试
    a.dispose()
    expect(region()).toBeNull()
    const main = document.createElement('main')
    main.id = 'main-content'
    document.body.appendChild(main)
    vi.advanceTimersByTime(1000)
    expect(document.activeElement).not.toBe(main)
  })

  // main.ts 是装配入口（import 即启动 app、routes 内联未 export），createApp 挂载范式不适用；
  // 保留配置源码断言，但用容忍空白/引号的正则（note 167 收口，与 t812/t814/t820/t832/t851/t855 同口径）。
  it('main.ts import 并创建 routeAnnouncer 实例（容忍空白/引号）', () => {
    const main = fs.readFileSync(path.resolve(__dirname, '../main.ts'), 'utf8')
    expect(main, 'import routeAnnouncer').toMatch(/from\s+['"]\.\/utils\/routeAnnouncer['"]/)
    expect(main, '创建实例').toMatch(/createRouteAnnouncer\s*\(\s*\)/)
  })

  it('main.ts 在 router.afterEach 内先设 title 再 announce（容忍空白/引号）', () => {
    const main = fs.readFileSync(path.resolve(__dirname, '../main.ts'), 'utf8')
    const afterEachAt = main.search(/router\s*\.\s*afterEach\s*\(/)
    const titleAt = main.search(/document\s*\.\s*title\s*=\s*title\s*\?/)
    const announceAt = main.search(/routeAnnouncer\s*\.\s*announce\s*\(\s*to\s*\)/)
    expect(afterEachAt).toBeGreaterThan(-1)
    expect(titleAt).toBeGreaterThan(afterEachAt)
    expect(announceAt).toBeGreaterThan(titleAt)
  })
})
