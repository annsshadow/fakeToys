// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * 「结算 → 终局与日常 → 邮件领取」可达性守卫（2026-12-19 t396）。
 *
 * 取证：mail 页有服务端真实发放的每日/周常奖励（ensurePeriodicMails +
 * ClaimMail 入账），但客户端唯一能进入 mail 页的是 endgame 页；而 endgame
 * 页在全部业务 .vue 中 0 引用，e2e 只能靠 page.goto 直接跳。玩家在游戏里
 * 无从到达邮件页 → 周期奖励领不到，端到端断裂。
 *
 * 契约 mail_closure_feature.test.ts 明确「不改首页既有菜单」，故不往首页
 * 加 mail 入口；最小修复是在战斗结算面板加一个通往 endgame 的入口，正好
 * 对齐 e2e critical-flow 的「结算 → 终局 → 邮件领取」流程。
 *
 * 该功能消失时编译照过、现有测试全绿（少一个按钮不报错），
 * 所以用源码扫描把它变成结构约束。
 */

import { describe, it, expect } from 'vitest'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

const BATTLE_VUE = join(__dirname, '../pages/battle/battle.vue')
const ENDGAME_VUE = join(__dirname, '../subPackages/extra/pages/endgame/endgame.vue')
const PAGES_JSON = join(__dirname, '../pages.json')

describe('结算 → 终局与日常 → 邮件领取 可达性守卫', () => {
  it('battle.vue 结算面板必须提供通往 endgame 的入口，且只挂成功结算', () => {
    const src = readFileSync(BATTLE_VUE, 'utf-8')
    // 入口文案与跳转目标
    expect(src).toContain('终局与日常')
    expect(src).toContain("'/subPackages/extra/pages/endgame/endgame'")
    expect(src).toContain('function goEndgame()')
    // 只在成功结算时给入口（失败局无可分享战绩，同样无终局奖励入口）。
    // 模板里 @click / v-if / 文案分属多行，取按钮所在 view 块做断言。
    const clickAt = src.indexOf('@click="goEndgame()"')
    expect(clickAt).toBeGreaterThan(-1)
    const block = src.slice(Math.max(0, clickAt - 200), clickAt + 200)
    expect(block).toContain('终局与日常')
    expect(block).toContain('v-if="!settleFailed"')
  })

  it('endgame 页必须提供通往 mail 页的入口', () => {
    const src = readFileSync(ENDGAME_VUE, 'utf-8')
    expect(src).toContain("'/subPackages/extra/pages/mail/mail'")
    expect(src).toContain('打开邮件')
  })

  it('endgame 与 mail 页都必须在 pages.json 注册', () => {
    const pages = readFileSync(PAGES_JSON, 'utf-8')
    expect(pages).toContain('"path": "pages/endgame/endgame"')
    expect(pages).toContain('"path": "pages/mail/mail"')
  })
})
