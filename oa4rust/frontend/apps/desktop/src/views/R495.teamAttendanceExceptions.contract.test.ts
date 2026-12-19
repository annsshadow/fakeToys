// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R495：我的团队「出勤异常摘要」必须读真实考勤明细端点，不再把缺陷写成空态。
 * 反证：把区块回退成旧的 unavailable EmptyState 后，① 与 ② 必红（实跑结果见任务报告）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const VDIR = import.meta.dirname
const VIEW_SRC = readFileSync(resolve(VDIR, 'MyTeamView.vue'), 'utf8')
const FACADE_SRC = readFileSync(resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts'), 'utf8')
const ASYNC_SRC = readFileSync(resolve(VDIR, '../../../../packages/ui/src/components/AsyncState.vue'), 'utf8')

describe('R495 我的团队出勤异常摘要', () => {
  it('① 不再把缺陷写成特性：源码没有「数据源暂不可用」，也不再是无数据的 unavailable 空态', () => {
    expect(VIEW_SRC).not.toContain('数据源暂不可用')
    expect(VIEW_SRC).not.toContain('title="出勤异常摘要数据源')
  })

  it('② 真实请求考勤明细端点：门面只新增一个方法，视图用 useQuery 消费', () => {
    expect(FACADE_SRC).toContain('listTeamAttendanceExceptions: () =>')
    expect(FACADE_SRC).toContain("guardEnvelope(api.get('/attendance/assemble/control/attendancedetail/filter/list'))")
    expect(VIEW_SRC).toContain('orgPersonService.listTeamAttendanceExceptions()')
    expect(VIEW_SRC).toContain("useQuery({\n  queryKey: ['r45', 'org', 'team-attendance']")
    expect(VIEW_SRC).toContain('queryFn: async () => asRows(await orgPersonService.listTeamAttendanceExceptions())')
    // 门面不得改动既有团队成员方法
    expect(FACADE_SRC).toContain("teamMembers: () => guardEnvelope(api.get('/org/team/members'))")
    expect(FACADE_SRC).toContain("addTeamMembers: (personList: string[], extra: { teamName?: string; leaderId?: string } = {}) =>")
  })

  it('③ 非 normal 计为异常、normal 不计入，状态经中文 StatusTag 展示（不直出英文枚举）', () => {
    expect(VIEW_SRC).toContain('function isAttendanceException(row: Row): boolean')
    expect(VIEW_SRC).toContain("s !== 'normal'")
    expect(VIEW_SRC).toContain('.filter(isAttendanceException)')
    expect(VIEW_SRC).toContain('<StatusTag')
    expect(VIEW_SRC, 't585: prop 级注入证明裸标签断言不够').toContain(':tone-map="ATTENDANCE_TONES"')
    expect(VIEW_SRC).toContain(':status="attendanceStatusKey(row)"')
    expect(VIEW_SRC).not.toContain(':status="row.status"')
    expect(VIEW_SRC).toContain(':label-map="ATTENDANCE_LABELS"')
    expect(VIEW_SRC).toMatch(/ATTENDANCE_LABELS[^=]*=\s*\{[^}]*normal:\s*'正常'/)
  })

  it('④ 三态齐备：AsyncState 承载加载/失败/空，失败 role=alert + 可重试，空态是诚实文案', () => {
    expect(VIEW_SRC).toContain('<AsyncState :loading="attendanceQuery.isLoading.value" :error="attendanceLoadError" @retry="reloadAttendance">')
    expect(VIEW_SRC).toContain('title="近 30 天无出勤异常"')
    expect(ASYNC_SRC).toContain('role="alert"')
    expect(ASYNC_SRC).toContain("emit('retry')")
  })

  it('⑤ 行渲染日期/人员/中文状态，并保留摘要区块的 aria-label 与角色', () => {
    expect(VIEW_SRC).toContain('aria-label="出勤异常摘要"')
    expect(VIEW_SRC).toContain('role="region"')
    expect(VIEW_SRC).toContain('{{ String(row.date ?? \'—\') }}')
    expect(VIEW_SRC).toContain('{{ String(row.personId ?? \'—\') }}')
    expect(VIEW_SRC).toContain('data-testid="mt-attendance-row"')
  })
})
