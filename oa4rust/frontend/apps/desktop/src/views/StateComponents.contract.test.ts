// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * t454：桌面端状态组件统一。
 *
 * WorkbenchToday / MessageCenterView 的加载/错误/空态必须走共享
 * AsyncState / EmptyState，且不得再保留各自手写的状态块与 CSS。
 * 注入反证见 note：把错误分支改回手写 banner → 本文件必红。
 */

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const VDIR = import.meta.dirname
const read = (name: string) => readFileSync(resolve(VDIR, name), 'utf8')

describe('t454 状态组件统一', () => {
  for (const name of ['WorkbenchToday.vue', 'MessageCenterView.vue']) {
    it(`${name} 用共享 AsyncState 且无手写状态 CSS`, () => {
      const src = read(name)
      expect(src, '必须使用共享 AsyncState').toContain('<AsyncState')
      expect(src, '不得保留手写状态类').not.toContain('mc-state')
      expect(src, '不得保留手写错误 banner').not.toContain('mc-error-banner')
    })
  }

  it('MessageCenterView 空态用共享 EmptyState', () => {
    expect(read('MessageCenterView.vue')).toContain('<EmptyState')
  })

  it('ApprovalCcView 用共享 AsyncState/EmptyState 且无手写状态 CSS（t563）', () => {
    const src = read('ApprovalCcView.vue')
    expect(src, '必须使用共享 AsyncState').toContain('<AsyncState')
    expect(src, '空态必须用共享 EmptyState').toContain('<EmptyState')
    expect(src, '不得保留手写状态类').not.toContain('cc-state')
  })

  it('ApprovalTodo / ApprovalTaskDetail 用共享 AsyncState（t567）', () => {
    const todo = read('ApprovalTodo.vue')
    expect(todo, 'ApprovalTodo 必须使用共享 AsyncState').toContain('<AsyncState')
    expect(todo, 'ApprovalTodo 空态必须用共享 EmptyState').toContain('<EmptyState')
    expect(todo, 'ApprovalTodo 不得保留手写状态 CSS').not.toContain('.state {')
    const detail = read('ApprovalTaskDetail.vue')
    expect(detail, 'ApprovalTaskDetail 必须使用共享 AsyncState').toContain('<AsyncState')
    expect(detail, '附件空态须用 EmptyState（t570）').toContain(
      '<EmptyState v-else-if="attachments.length === 0" title="暂无附件" />',
    )
    expect(detail, '流转空态须用 EmptyState（t570）').toMatch(
      /<EmptyState\s+v-(?:else-)?if="flowLogs\.length === 0"\s+title="暂无流转记录"\s*\/>/,
    )
  })

  it('AsyncState 默认契约不变（AccountManagementView 既有用法）', () => {
    const src = readFileSync(
      resolve(VDIR, '../../../../packages/ui/src/components/AsyncState.vue'),
      'utf8',
    )
    expect(src).toContain("retryLabel: '重试'")
    expect(src).toContain('retryable: true')
    expect(src).toContain('role="alert"')
    expect(src).toContain('role="status"')
  })

  it('AttendanceApp / CalendarApp 状态块用共享组件且保留原文案（t572）', () => {
    const att = read('AttendanceApp.vue')
    expect(att, '请假错误态须用 AsyncState').toContain('<AsyncState v-if="leaveError"')
    expect(att, '请假空态须用 EmptyState 且保留原文案').toContain(
      '<EmptyState v-else-if="appeals.length===0" title="暂无请假申请" />',
    )
    const cal = read('CalendarApp.vue')
    expect(cal, '留言加载/错误态须用 AsyncState').toContain('<AsyncState')
    expect(cal, '留言空态须用 EmptyState 且保留原文案').toContain(
      '<EmptyState v-else-if="calMessages.length === 0" title="暂无留言。选中日历后可以写下第一条留言。" />',
    )
  })
})
