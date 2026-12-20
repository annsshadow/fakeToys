// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R49 PC 侧栏语义批：按唯一权威六域导航模型逐项断言 label 与路径。
 * 裁撤域（/admin/operations、/admin/logs、/admin/programs 旧别名）已删除，
 * 日志审计唯一权威路径为 /admin/log-viewer。
 *
 * t862：导航侧改为对 `pcPrimaryNavGroups` 真实数据断言（不再读源码文本）；
 * 页头 meta.title 仍读 main.ts 源码（main.ts 有启动副作用，不能直接 import），
 * 正则容忍空白。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

import { pcPrimaryNavGroups } from './pcPrimaryNav'

const mainTs = readFileSync(resolve(import.meta.dirname, '../../../../apps/desktop/src/main.ts'), 'utf8')

const allItems = pcPrimaryNavGroups.flatMap((g) => g.items)
function item(path: string) {
  const found = allItems.find((i) => i.path === path)
  if (!found) throw new Error('导航项缺失: ' + path)
  return found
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
  ['/admin/notifications', '推送运维', '通知设置'],
  ['/org/directory', '通讯录', '人员目录'],
  ['/workbench/messages', '消息', '消息与通知'],
  ['/content/channels', '栏目', '频道'],
]

describe('R49 PC 侧栏语义批：导航 label 按项定位逐字生效', () => {
  it('按唯一权威模型逐项断言新 label 存在且旧 label 归零', () => {
    for (const [path, next, old] of LABEL_CHANGES) {
      expect(item(path).label, path + ' 未使用新文案 ' + next).toBe(next)
      expect(item(path).label, path + ' 仍残留旧文案 ' + old).not.toBe(old)
    }
  })

  it('账号管理保持稳定，不参与本批文案改动', () => {
    expect(item('/org/accounts').label).toBe('账号管理')
  })

  it('六域路径全集锚点原样；裁撤路径不再出现', () => {
    for (const p of [
      '/approval/done', '/content/documents', '/admin/log-viewer',
      '/admin/notifications', '/org/directory', '/workbench/messages', '/content/channels',
    ]) {
      expect(allItems.some((i) => i.path === p), '导航路径被改: ' + p).toBe(true)
    }
    expect(allItems.some((i) => i.path === '/org/accounts')).toBe(true)
    for (const p of ['/admin/operations', '/admin/logs', '/admin/programs', '/studio']) {
      expect(allItems.some((i) => i.path === p), '裁撤路径残留 ' + p).toBe(false)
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
      // 主 ts 有启动副作用不能 import，只能源码正则；容忍空白。
      expect(block, path + ' meta.title 未同步为 ' + title).toMatch(
        new RegExp("title:\\s*'" + title.replace(/[.*+?^${}()|[\]\\]/g, '\\$&') + "'"),
      )
    }
    expect(routeBlock('/content/documents'), '旧文档页头残留').not.toMatch(/title:\s*'内容中心 · 我的文档'/)
    expect(routeBlock('/admin/log-viewer'), '旧日志页头残留').not.toMatch(/title:\s*'运行概览'/)
  })
})
