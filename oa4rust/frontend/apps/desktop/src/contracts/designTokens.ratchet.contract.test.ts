// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 设计 token 棘轮（t557）：桌面端源码里的硬编码色值**只降不升**。
 *
 * 权威 token 在 `../styles/o2-design.css`（@theme + :root 别名）。本条契约不做像素对比
 * （无设计稿/截图基线，像素差无法证伪），只钉住「不得新增魔法色值」这一可证伪的事实。
 * 每条允许项都带理由；修掉一条就从表里删一条。
 */

import { readdirSync, readFileSync } from 'node:fs'
import { join, relative, resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const SRC = resolve(import.meta.dirname, '..')
const HEX = /#[0-9a-fA-F]{3,8}\b/g

/** 允许的硬编码色值（键：`相对路径:#hex`）：只降不升。 */
const ALLOWED: Record<string, string> = {
  "components/EChartsView.vue:#64748b": "编辑器/图表内置调色板",
  "components/ScriptWorkbench.vue:#fff": "品牌色底上的白字",
  "components/SqlEditor.vue:#7fdbca": "编辑器/图表内置调色板",
  "views/AnnouncementAdmin.vue:#2563eb": "token fallback（var(--x, #..) 防御性兜底）",
  "views/AnnouncementAdmin.vue:#52525b": "token fallback（var(--x, #..) 防御性兜底）",
  "views/AnnouncementAdmin.vue:#71717a": "token fallback（var(--x, #..) 防御性兜底）",
  "views/AnnouncementAdmin.vue:#b91c1c": "token fallback（var(--x, #..) 防御性兜底）",
  "views/AnnouncementAdmin.vue:#d4d4d8": "token fallback（var(--x, #..) 防御性兜底）",
  "views/AnnouncementAdmin.vue:#e4e4e7": "token fallback（var(--x, #..) 防御性兜底）",
  "views/AnnouncementAdmin.vue:#fff": "品牌色底上的白字",
  "views/AttendanceApp.vue:#fff": "品牌色底上的白字",
  "views/CalendarApp.vue:#1462be": "待收口（本轮未改）",
  "views/CalendarApp.vue:#fff": "品牌色底上的白字",
  "views/ListLoadError.vue:#c0392b": "token fallback（var(--x, #..) 防御性兜底）",
  "views/RecycleApp.vue:#000": "待收口（本轮未改）",
  "views/RecycleApp.vue:#fff": "品牌色底上的白字",
}

function walk(dir: string): string[] {
  const out: string[] = []
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name)
    if (entry.isDirectory()) {
      if (entry.name === 'node_modules') continue
      out.push(...walk(full))
    } else if (entry.name.endsWith('.vue') || entry.name.endsWith('.css')) {
      out.push(full)
    }
  }
  return out
}

function scan(): string[] {
  const found: string[] = []
  for (const file of walk(SRC)) {
    const rel = relative(SRC, file).replaceAll('\\', '/')
    if (rel === 'styles/o2-design.css') continue // 权威 token 文件本身
    for (const line of readFileSync(file, 'utf8').split('\n')) {
      for (const match of line.matchAll(HEX)) found.push(`${rel}:${match[0]}`)
    }
  }
  return [...new Set(found)].sort()
}

describe('设计 token 棘轮', () => {
  it('硬编码色值不得新增（只降不升）', () => {
    const unexpected = scan().filter((key) => !(key in ALLOWED))
    expect(unexpected, JSON.stringify(unexpected, null, 2)).toEqual([])
  })
})
