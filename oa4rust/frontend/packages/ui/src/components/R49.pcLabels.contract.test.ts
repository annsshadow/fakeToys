// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

/**
 * R49 PC 侧栏语义批：按唯一权威六域导航模型逐项断言 label 与路径。
 * 裁撤域（/admin/operations、/admin/logs、/admin/programs 旧别名）已删除，
 * 日志审计唯一权威路径为 /admin/log-viewer。
 */
const navSrc = readFileSync(resolve(import.meta.dirname, 'pcPrimaryNav.ts'), 'utf8')
const mainTs = readFileSync(resolve(import.meta.dirname, '../../../../apps/desktop/src/main.ts'), 'utf8')

function itemBlock(path: string): string {
  const at = navSrc.indexOf("path: '" + path + "'")
  if (at < 0) throw new Error('导航项缺失: ' + path)
  const start = navSrc.lastIndexOf('{', at)
  const end = navSrc.indexOf('}', at)
  return navSrc.slice(start, end + 1)
}

function routeBlock(path: string): string {
  const at = mainTs.indexOf("path: '" + path + "'")
  if (at < 0) throw new Error('路由缺失: ' + path)
  const start = mainTs.lastIndexOf('{', at)
  const end = mainTs.indexOf('        },', at)
  return mainTs.slice(start, end < 0 ? mainTs.length : end)
}

const LABEL_CHANGES: ReadonlyArray<[string, string, string]> = [
  ['/approval/done', '已办', '我已办理'],
  ['/content/documents', '文档', '我的文档'],
  ['/admin/log-viewer', '日志与审计', '日志'],
  ['/admin/notifications', '通知设置', '通知配置'],
  ['/org/directory', '通讯录', '人员目录'],
  ['/workbench/messages', '消息', '消息与通知'],
  ['/content/channels', '栏目', '频道'],
]

describe('R49 PC 侧栏语义批：导航 label 按项定位逐字生效', () => {
  it('按唯一权威模型逐项断言新 label 存在且旧 label 归零', () => {
    for (const [path, next, old] of LABEL_CHANGES) {
      const block = itemBlock(path)
      expect(block, path + ' 未使用新文案 ' + next).toContain("label: '" + next + "'")
      expect(block, path + ' 仍残留旧文案 ' + old).not.toContain("label: '" + old + "'")
    }
  })

  it('账号管理保持稳定，不参与本批文案改动', () => {
    expect(itemBlock('/org/accounts')).toContain("label: '账号管理'")
  })

  it('六域路径全集锚点原样；裁撤路径不再出现', () => {
    for (const p of [
      '/approval/done', '/content/documents', '/admin/log-viewer',
      '/admin/notifications', '/org/directory', '/workbench/messages', '/content/channels',
    ]) {
      expect(navSrc, '导航路径被改: ' + p).toContain("path: '" + p + "'")
    }
    expect(navSrc).toContain("path: '/org/accounts'")
    for (const p of ['/admin/operations', '/admin/logs', '/admin/programs', '/studio']) {
      expect(navSrc, '裁撤路径残留 ' + p).not.toContain("path: '" + p + "'")
    }
  })
})

describe('R49 页头 meta.title 与侧栏语义同步（按路由块定位）', () => {
  it('权威路径页头同步新文案', () => {
    const titles: Array<[string, string]> = [
      ['/content/documents', '内容中心 · 文档'],
      ['/admin/log-viewer', '日志与审计'],
      ['/content/channels', '内容中心 · 栏目'],
    ]
    for (const [path, title] of titles) {
      const block = routeBlock(path)
      expect(block, path + ' meta.title 未同步为 ' + title).toContain("title: '" + title + "'")
    }
    expect(routeBlock('/content/documents'), '旧文档页头残留').not.toContain("title: '内容中心 · 我的文档'")
    expect(routeBlock('/admin/log-viewer'), '旧日志页头残留').not.toContain("title: '运行概览'")
  })
})
