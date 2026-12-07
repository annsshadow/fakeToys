// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const read = (name: string) => readFileSync(resolve(import.meta.dirname, name), 'utf8')

// Baseline after the 2026-09 auto-query pruning pass: every view now issues only
// queries the template actually consumes. Stub blocks that auto-fire on mount
// (placeholder ids, module roots, write handlers, unconsumed mirrors) were removed.
const baseline: Array<[string, number]> = [
  ['AppInfoApp.vue', 0],
  ['BBSForum.vue', 3],
  ['CalendarApp.vue', 1],
  ['CategoryApp.vue', 0],
  ['CmsModuleApp.vue', 1],
  ['CommonApp.vue', 1],
  ['ConfigDesignerApp.vue', 1],
  ['Dashboard.vue', 2],
  ['DesignCenterApp.vue', 0],
  ['DocumentApp.vue', 0],
  ['FormApp.vue', 0],
  ['HotpicApp.vue', 0],
  ['IMChat.vue', 1],
  ['JPushApp.vue', 0],
  ['MeetingApp.vue', 1],
  ['PortalDesigner.vue', 0],
  ['ProcessDesigner.vue', 0],
  ['ProcessWork.vue', 1],
  ['ProgramCenterApp.vue', 0],
  ['QueryManagerDeep.vue', 1],
  ['QueryViewApp.vue', 0],
  ['RoleManager.vue', 0],
  ['ServerApp.vue', 0],
]

describe('view auto-query invariants', () => {
  it('keeps the pruned use-query baseline per view', () => {
    for (const [view, expected] of baseline) {
      const source = read(view)
      const calls = source.match(/= useQuery\(/g)?.length ?? 0
      expect(calls, `${view}: expected ${expected} useQuery calls, found ${calls}`).toBe(expected)
    }
  })

  it('keeps the consumed first-screen queries', () => {
    expect(read('BBSForum.vue')).toContain("api.get('/api/bbs/assemble/control/section/list')")
    expect(read('CalendarApp.vue')).toContain('/api/calendar_assemble_control/event/list/filter')
    // R2 F2 门面化：首屏查询仍由 Dashboard 触发（useQuery 计数仍为 2），
    // 但字面端点平移到 domainFacades；断言改为「视图调门面 + 门面命中真实端点」，查询守恒。
    expect(read('Dashboard.vue')).toContain('workbenchService.countStarted()')
    expect(read('Dashboard.vue')).toContain('workbenchService.unreadCount()')
    const facade = readFileSync(resolve(import.meta.dirname, '../../../../packages/apis/src/domainFacades.ts'), 'utf8')
    expect(facade).toContain('/work/count/currentperson')
    // R3 R2-F1：未读计数改走已注册参数化路径 /api/message/unread/count/{}（im 走路径参数）。
    // 保留「门面命中真实消息计数接口」意图，断言升级为参数化路径 + 禁止字面回退。
    expect(facade).toContain('/api/message/unread/count/${im}')
    expect(facade).not.toContain("'/api/message/unread/count/im'")
    expect(read('IMChat.vue')).toContain('/api/message/assemble/communicate/im/conversation/list/my')
    expect(read('MeetingApp.vue')).toContain('/api/meeting/assemble/control/building/list')
    expect(read('JPushApp.vue')).toContain("api.get('/api/jpush_assemble_control/device/list/jpush')")
    expect(read('JPushApp.vue')).toContain("api.get('/api/jpush/template/list')")
  })

  it('does not auto-query write handlers or placeholder identifiers on mount', () => {
    for (const [view, forbidden] of [
      ['JPushApp.vue', ['/api/jpush/assemble/control/update/control/config']],
      [
        'BBSForum.vue',
        [
          '/api/bbs/assemble/control/topic/create',
          // rev324 论坛治理面板：delete/subject 等写端点由按钮 @click（bbsPost('delSubject')）
          // 用户触发、非挂载自动查询（源码已注释"用户触发，非自动"），故不再列入禁查。
          '/api/bbs/assemble/control/shutup/create',
          '/api/comment/c-1/commend',
        ],
      ],
      ['HotpicApp.vue', ['/api/hotpic/save/hotpic', '/api/hotpic/delete/hotpic']],
      ['DocumentApp.vue', ['/api/document/d-1/update', '/api/document/publish/d-1']],
      ['ServerApp.vue', ['/api/cache/commonscript/flush', '/api/cache/config/flush']],
      ['RoleManager.vue', ['/api/permission/management/refresh/all']],
      ['AppInfoApp.vue', ['/api/appinfo/a-1/permission', '/api/appinfo/a-1/icon/size/64']],
      ['QueryViewApp.vue', ['/api/queryview/query/qf-1', '/api/queryview/importmodel/record/r-1']],
      ['PortalDesigner.vue', ['/api/portal/assemble/designer/get/design-1']],
      ['ProgramCenterApp.vue', ['/api/program_center/market/m-1/install/log']],
      ['ProcessWork.vue', ['/api/processplatform/task/processing/task-001']],
      ['CommonApp.vue', ['/api/general/assemble/control/securityclearance/enable']],
      ['CalendarApp.vue', ['/api/calendar/core/entity/calendar/remove']],
    ] as Array<[string, string[]]>) {
      const source = read(view)
      for (const path of forbidden) {
        expect(source, `${view} must not auto-query ${path}`).not.toContain(`'${path}'`)
      }
    }
  })
})
