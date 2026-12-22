// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// R302 t29 DR-05: 路由切换播报必须 sr-only（读屏可播、视觉隐藏）。
// @vitest-environment jsdom
//
// t747：原文件 5 条断言都是读 routeAnnouncer.ts 源码的正则。该模块只依赖 DOM，
// 可直接调用 createRouteAnnouncer(document) 真执行 → 改为行为断言。
import { describe, expect, it } from 'vitest'

import { createRouteAnnouncer } from './routeAnnouncer'

const route = (title?: string) => ({ meta: title ? { title } : {} }) as any

describe('R302 路由切换 sr-only 播报（真行为）', () => {
  it('创建 live region：status / polite / atomic + sr-only 样式', () => {
    const announcer = createRouteAnnouncer(document)
    const region = document.getElementById('route-announcer')
    expect(region).not.toBeNull()
    expect(region?.getAttribute('role')).toBe('status')
    expect(region?.getAttribute('aria-live')).toBe('polite')
    expect(region?.getAttribute('aria-atomic')).toBe('true')
    const style = region?.getAttribute('style') ?? ''
    expect(style).toContain('position:absolute')
    expect(style).toContain('width:1px')
    expect(style).toContain('height:1px')
    expect(style).toContain('clip:rect(0,0,0,0)')
    announcer.dispose()
  })

  it('announce 写入标题并把焦点移到 #main-content（tabindex=-1）；无标题时用兜底文案', () => {
    const main = document.createElement('main')
    main.id = 'main-content'
    document.body.appendChild(main)
    const announcer = createRouteAnnouncer(document)

    announcer.announce(route('工作台'))
    expect(document.getElementById('route-announcer')?.textContent).toBe('已切换到：工作台')
    expect(main.getAttribute('tabindex')).toBe('-1')
    expect(document.activeElement).toBe(main)

    announcer.announce(route())
    expect(document.getElementById('route-announcer')?.textContent).toBe('页面已切换')

    announcer.dispose()
    main.remove()
  })

  it('dispose 移除 region 且后续 announce 不再重建', () => {
    const announcer = createRouteAnnouncer(document)
    announcer.dispose()
    expect(document.getElementById('route-announcer')).toBeNull()
    announcer.announce(route('X'))
    expect(document.getElementById('route-announcer')).toBeNull()
  })
})
