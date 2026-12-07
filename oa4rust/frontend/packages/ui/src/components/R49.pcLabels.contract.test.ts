// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

/**
 * R49 PC 侧栏语义批：纯 label 文案更新，按导航项 path 定位，禁全局模糊匹配。
 * 每条改动须同时证明新文案存在 + 旧文案从该导航项归零；meta.title 不一致项同步。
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
  ['/app/approval/done', '我已办理', '已办'],
  ['/app/content/documents', '我的文档', '文档'],
  ['/app/admin/operations', '运行概览', '运行总览'],
  ['/app/admin/logs', '日志与审计', '日志'],
  ['/app/admin/notifications', '通知与推送', '通知配置'],
  ['/app/admin/programs', '程序与部署', '项目配置'],
  ['/app/org/directory', '通讯录', '人员目录'],
  ['/app/workbench/messages', '消息与通知', '我的消息'],
  ['/app/content/channels', '栏目', '频道'],
]

describe('R49 PC 侧栏语义批：导航 label 按项定位逐字生效', () => {
  it('T-05~T-10 九项新 label 各自存在且旧 label 从对应项归零', () => {
    for (const [path, next, old] of LABEL_CHANGES) {
      const block = itemBlock(path)
      expect(block, path + ' 未使用新文案 ' + next).toContain("label: '" + next + "'")
      expect(block, path + ' 仍残留旧文案 ' + old).not.toContain("label: '" + old + "'")
    }
  })

  it('T-09 账号管理保持稳定，不参与本批文案改动', () => {
    expect(itemBlock('/app/org/accounts')).toContain("label: '账号管理'")
  })

  it('零路由变更：目标路由全集与五领域路径锚点原样', () => {
    for (const p of [
      '/app/approval/done', '/app/content/documents', '/app/admin/operations',
      '/app/admin/logs', '/app/admin/notifications', '/app/admin/programs',
      '/app/org/directory', '/app/workbench/messages', '/app/content/channels',
    ]) {
      expect(navSrc, '导航路径被改: ' + p).toContain("path: '" + p + "'")
    }
    expect(navSrc).toContain("path: '/app/org/accounts'")
  })
})

describe('R49 页头 meta.title 与侧栏语义同步（按路由块定位）', () => {
  it('文档与运行概览页头同步新文案；栏目页头已是目标文案无需改', () => {
    const titles: Array<[string, string]> = [
      ['/app/content/documents', '内容中心 · 我的文档'],
      ['/app/admin/operations', '运行概览'],
      ['/app/content/channels', '内容中心 · 栏目'],
    ]
    for (const [path, title] of titles) {
      const block = routeBlock(path)
      expect(block, path + ' meta.title 未同步为 ' + title).toContain("title: '" + title + "'")
    }
    expect(routeBlock('/app/content/documents'), '旧文档页头残留').not.toContain("title: '内容中心 · 文档'")
    expect(routeBlock('/app/admin/operations'), '旧运行总览页头残留').not.toContain("title: '系统运行概览'")
  })
})
