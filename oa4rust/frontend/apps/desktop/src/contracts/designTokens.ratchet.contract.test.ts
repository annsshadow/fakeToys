// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 设计 token 棘轮（t557 色值；t562 扩到间距/字号/圆角）。
 *
 * 权威 token 在 `../styles/o2-design.css`（@theme + :root 别名）。本条契约不做像素对比
 * （无设计稿/截图基线，像素差无法证伪），只钉住两件可证伪的事实：
 *  1. 硬编码色值只降不升（键 `相对路径:#hex`，每条带理由）；
 *  2. 每个文件的硬编码 px/rem 数量只降不升（间距/字号/圆角/阴影都走 token 时自然下降）。
 * 修掉一条就从表里删一条。
 */

import { readdirSync, readFileSync } from 'node:fs'
import { join, relative, resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const SRC = resolve(import.meta.dirname, '..')
const HEX = /#[0-9a-fA-F]{3,8}\b/g
const PX = /\b\d+(?:\.\d+)?(?:px|rem)\b/g

/** 允许的硬编码色值（键：`相对路径:#hex`）：只降不升。 */
const ALLOWED: Record<string, string> = {
  "components/EChartsView.vue:#64748b": "编辑器/图表内置调色板",
  "components/ScriptWorkbench.vue:#fff": "品牌色底上的白字",
  "components/SqlEditor.vue:#7fdbca": "编辑器/图表内置调色板",
  "views/AnnouncementAdmin.vue:#2563eb": "token fallback（var(--x, #..) 防御性兜底）",
  "views/AnnouncementAdmin.vue:#fff": "品牌色底上的白字",
  "views/AttendanceApp.vue:#fff": "品牌色底上的白字",
  "views/CalendarApp.vue:#1462be": "待收口（本轮未改）",
  "views/CalendarApp.vue:#fff": "品牌色底上的白字",
  "views/RecycleApp.vue:#000": "待收口（本轮未改）",
  "views/RecycleApp.vue:#fff": "品牌色底上的白字",
}

/** 每文件允许的硬编码 px/rem 数量：只降不升（新增文件默认 0）。 */
const PX_MAX: Record<string, number> = {
  "components/EChartsView.vue": 4,
  "components/ScriptCodeEditor.vue": 4,
  "components/ScriptWorkbench.vue": 44,
  "components/SqlEditor.vue": 5,
  "components/XformRuntime.vue": 8,
  "components/admin/AdminFormSection.vue": 3,
  "components/admin/AdminPageHeader.vue": 3,
  "components/admin/AdminTable.vue": 12,
  "components/admin/AdminToolbar.vue": 4,
  "components/admin/EndpointFold.vue": 21,
  "views/AccountManagementView.vue": 2,
  "views/AnnouncementAdmin.vue": 30,
  "views/ApprovalCcView.vue": 4,
  "views/ApprovalDoneView.vue": 7,
  "views/ApprovalTaskDetail.vue": 7,
  "views/ApprovalTodo.vue": 2,
  "views/AttendanceApp.vue": 150,
  "views/CalendarApp.vue": 100,
  "views/CollectView.vue": 7,
  "views/ContentChannelsView.vue": 6,
  "views/ContentDetailView.vue": 1,
  "views/ContentDocumentsView.vue": 1,
  "views/ContentFilesView.vue": 19,
  "views/ContentReviewView.vue": 8,
  "views/DraftBoxView.vue": 4,
  "views/JPushApp.vue": 27,
  "views/ListLoadError.vue": 12,
  "views/LogViewerApp.vue": 40,
  "views/MessageCenterView.vue": 2,
  "views/MyTeamView.vue": 5,
  "views/OrgDirectoryView.vue": 28,
  "views/PersonDetailView.vue": 4,
  "views/Personal.vue": 85,
  "views/RecycleApp.vue": 60,
  "views/SearchApp.vue": 14,
  "views/Settings.vue": 58,
  "views/StartProcessView.vue": 10,
  "views/StartedWorkView.vue": 9,
  "views/WorkbenchToday.vue": 5,
  "views/WorkbenchTodo.vue": 3,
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

function sources(): Array<{ rel: string; text: string }> {
  return walk(SRC)
    .map((file) => ({ rel: relative(SRC, file).replaceAll('\\', '/'), text: readFileSync(file, 'utf8') }))
    .filter(({ rel }) => rel !== 'styles/o2-design.css') // 权威 token 文件本身
}

describe('设计 token 棘轮', () => {
  it('硬编码色值不得新增（只降不升）', () => {
    const found = new Set<string>()
    for (const { rel, text } of sources()) {
      for (const match of text.matchAll(HEX)) found.add(`${rel}:${match[0]}`)
    }
    const unexpected = [...found].filter((key) => !(key in ALLOWED)).sort()
    expect(unexpected, JSON.stringify(unexpected, null, 2)).toEqual([])
  })

  it('每文件硬编码 px/rem 数量不得增加（只降不升）', () => {
    const violations: Array<{ file: string; now: number; max: number }> = []
    for (const { rel, text } of sources()) {
      const now = (text.match(PX) ?? []).length
      const max = PX_MAX[rel] ?? 0
      if (now > max) violations.push({ file: rel, now, max })
    }
    expect(violations, JSON.stringify(violations, null, 2)).toEqual([])
  })
})
