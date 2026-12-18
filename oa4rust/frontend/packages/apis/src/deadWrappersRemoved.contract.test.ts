// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t384 死 API 包装清理守卫。
 *
 * 被删的方法**不得再出现在导出里**（复活即红）；同时钉住几个仍被使用的包装，
 * 防止「清理」误删真实入口。
 *
 * 复核口径见 docs/work/cross/notes/2026-12-19-015-dead-api-wrapper-cleanup.md：
 * 每个被删方法都满足「前端 0 调用」且「后端无对应端点」，或整组零引用。
 */
import { describe, expect, it } from 'vitest'

describe('t384 死 API 包装清理', () => {
  it('整组删除的服务对象不再导出', async () => {
    const m = await import('./index.ts')
    for (const name of ['processplatformSurfaceApi', 'extraApis', 'meetingControlApi']) {
      expect((m as Record<string, unknown>)[name], `${name} 应已删除`).toBeUndefined()
    }
    const facades = await import('./domainFacades.ts')
    expect((facades as Record<string, unknown>).systemAdminService).toBeUndefined()
  })

  it('逐方法删除的包装不再存在', async () => {
    const m = (await import('./index.ts')) as any
    const gone: Array<[string, string]> = [
      ['programCenterApi', 'agentCreate'],
      ['documentApi', 'list'],
      ['calendarDeepApi', 'calendarList'],
      ['attendanceControlApi', 'attendanceadmin'],
      ['queryDesignerApi', 'create'],
      ['imApi', 'conversationList'],
      ['roleApi', 'list'],
      ['attachmentApi', 'upload'],
    ]
    for (const [obj, meth] of gone) {
      expect(m[obj]?.[meth], `${obj}.${meth} 应已删除`).toBeUndefined()
    }
    const facades = (await import('./domainFacades.ts')) as any
    expect(facades.workbenchService?.countCompleted).toBeUndefined()
    expect(facades.fileAdminService?.uploadFile).toBeUndefined()
  })

  it('仍被使用的包装保留（防误删）', async () => {
    const m = (await import('./index.ts')) as any
    expect(typeof m.authApi.login).toBe('function')
    expect(typeof m.processApi.taskHandle).toBe('function')
    expect(typeof m.orgApi.personList).toBe('function')
    const facades = (await import('./domainFacades.ts')) as any
    expect(typeof facades.approvalTaskService.approveTask).toBe('function')
    expect(typeof facades.approvalTaskService.retractTasks).toBe('function')
    // t392：unreadCount 曾被 t384 误删，但 WorkbenchToday.vue / MessageCenterView.vue
    // 真调用它，后端 inbox/unread/count 也是活端点（R27 锁签名与端点）。
    expect(typeof facades.workbenchService.unreadCount).toBe('function')
    // t395：同一判据的其它误删——前端有 receiver 限定调用点，且后端路由存在。
    // （fileApi.fileList 曾在上面的「应已删除」清单里，现移回本组。）
    expect(typeof m.fileApi.fileList).toBe('function')
    expect(typeof m.orgApi.groupList).toBe('function')
    expect(typeof m.processApi.completedList).toBe('function')
    expect(typeof facades.orgPersonService.listLoginAccounts).toBe('function')
    expect(typeof facades.orgPersonService.listTeamAttendanceExceptions).toBe('function')
    expect(typeof facades.orgPersonService.resetPersonPassword).toBe('function')
  })
})
