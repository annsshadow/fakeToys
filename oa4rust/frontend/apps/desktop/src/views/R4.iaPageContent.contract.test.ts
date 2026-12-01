// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R4 五领域页面内容实质契约（P1-01 今日概览 / P2-01 待我审批）。
 * 用户核心诉求：菜单划分 + 板块内容可用，点进五领域菜单不再看到旧混杂巨页。
 * 断言可失败：篡改视图门面调用、角色裁剪或路由 component 即变红。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const VIEW_DIR = import.meta.dirname
const MAIN_TS = readFileSync(resolve(VIEW_DIR, '../main.ts'), 'utf8')
const read = (name: string) => readFileSync(resolve(VIEW_DIR, name), 'utf8')
const has = (name: string) => existsSync(resolve(VIEW_DIR, name))

describe('R4 P1-01 今日概览：一屏回答「我今天要做什么」', () => {
  it('WorkbenchToday.vue 存在，一屏一职责且按四角色裁剪', () => {
    expect(has('WorkbenchToday.vue'), '领域专属视图必须存在').toBe(true)
    const src = read('WorkbenchToday.vue')
    expect(src).toContain('data-testid="workbench-today-view"')
    expect(src).toMatch(/<h1[^>]*>/)
    // 四角色裁剪：按 roles 判定，卡片集合按角色计算，不堆叠所有卡片
    expect(src, '必须读取当前用户角色').toContain('state.user?.roles')
    expect(src, '必须有按角色裁剪的卡片集合').toContain('roleCards')
    for (const role of ['员工', '主管', '管理员', 'IT']) expect(src, role).toContain(role)
  })

  it('P1-01 数据走 workbenchService 门面，不直连字面端点', () => {
    const src = read('WorkbenchToday.vue')
    expect(src).toContain('workbenchService.listMyTodos')
    expect(src).toContain('workbenchService.unreadCount')
    expect(src).toContain('workbenchService.listRecentMessages')
    expect(src).not.toContain("api.get('/api/message/unread/count")
  })
})

describe('R4 P2-01 待我审批：只做列表+批量+筛选', () => {
  it('ApprovalTodo.vue 存在，列表/批量/筛选三件套且点开进详情', () => {
    expect(has('ApprovalTodo.vue'), '领域专属视图必须存在').toBe(true)
    const src = read('ApprovalTodo.vue')
    expect(src).toContain('data-testid="approval-todo-view"')
    expect(src).toContain('approvalTaskService.listTodo()')
    expect(src, '批量选择').toContain('type="checkbox"')
    expect(src, '筛选').toContain('filter')
    expect(src, '点开进详情').toContain('/app/approval/detail/')
  })

  it('P2-01 不承担表单与流转（无 approve/reject 提交、无表单 modal）', () => {
    const src = read('ApprovalTodo.vue')
    expect(src).not.toMatch(/submit\((['"])(approve|reject)\1\)/)
    expect(src).not.toContain('modal-overlay')
  })
})

describe('R4 路由切换与保护性零回归', () => {
  it('两条目标 IA 路由改为 component 指向新视图', () => {
    expect(MAIN_TS).toMatch(/path: '\/app\/workbench\/today',\s*name:[^\n]*\n\s*component:[^\n]*WorkbenchToday/)
    expect(MAIN_TS).toMatch(/path: '\/app\/approval\/todo',\s*name:[^\n]*\n\s*component:[^\n]*ApprovalTodo/)
  })

  it('58 旧别名 + /login 兜底 + 目标 IA 路径全集保留', () => {
    const aliases = [...MAIN_TS.matchAll(/\{ path: '([^']+)', redirect: '\/app\/admin\/([^']+)' \}/g)]
    expect(aliases.length).toBe(58)
    for (const m of aliases) expect(m[1]).toBe(m[2])
    expect(MAIN_TS).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
    for (const p of ['/app/workbench/today', '/app/approval/todo']) expect(MAIN_TS).toContain(p)
  })
})
