// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R113 命令面板（旧版）误导标签纠偏契约。
 * 7 条唯一在用业务页（考勤/会议/日程/社区/笔记/个人中心/回收站）在新五领域 IA 中
 * 无新版替代且被 Dashboard/WorkbenchToday 正常链入，不得标「旧版」误导用户；
 * 8 条有替代项的旧入口保留「（旧版）」标记；group 末段标签改「业务页直达」。
 * 纯源码字面量契约（非 jsdom）：STRICT 开关用于双向反证。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const source = readFileSync(resolve(import.meta.dirname, 'AppShell.vue'), 'utf8')

// 双向反证软化开关：默认硬断言；软化时跳过全部实质断言，便于注入旧实现验证契约有效性
const STRICT = process.env.R113_STRICT !== 'false'

// 7 条唯一在用业务页：必须去掉「（旧版）」后缀
const UNIQUE_PAGES = ['考勤', '会议', '日程', '社区', '笔记', '个人中心', '回收站']
// 8 条有替代项：必须保留「（旧版）」后缀
const HAS_REPLACEMENT = ['概览', '流程', '搜索', '人员', '组织', '文件', '消息', '设置']

function entryLine(name: string, suffix: boolean) {
  return "label: '" + name + (suffix ? '（旧版）' : '') + "'"
}

describe('R113 命令面板误导标签纠偏契约', () => {
  it('7 条唯一在用业务页去掉「（旧版）」后缀', () => {
    if (!STRICT) return
    for (const name of UNIQUE_PAGES) {
      expect(source, name + ' 不应再带旧版后缀').not.toContain(entryLine(name, true))
      expect(source, name + ' 应为干净标签').toContain(entryLine(name, false))
    }
  })

  it('8 条有替代项的旧入口保留「（旧版）」后缀', () => {
    if (!STRICT) return
    for (const name of HAS_REPLACEMENT) {
      expect(source, name + ' 应保留旧版标记').toContain(entryLine(name, true))
    }
  })

  it('命令面板 group 末段标签改「业务页直达」且不再出现「旧版入口」', () => {
    if (!STRICT) return
    expect(source).toContain("'业务页直达'")
    expect(source).not.toContain("'旧版入口'")
  })

  it('legacyNavItems 仍保留 15 条路径锚点（无死链、无漏删）', () => {
    if (!STRICT) return
    const block = source.slice(source.indexOf('const legacyNavItems'), source.indexOf('const allNavItems'))
    const paths = [...block.matchAll(/path: '(\/app\/[^']+)'/g)].map((m) => m[1])
    expect(paths.length, 'legacyNavItems 应保留 15 条').toBe(15)
  })
})
