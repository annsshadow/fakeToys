// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const SRC = readFileSync(resolve(import.meta.dirname, 'AttendanceApp.vue'), 'utf8')

const GROUP_KEYS = ['summary', 'schedule', 'records', 'appeal', 'stat', 'admin', 'import', 'other']

const HANDLERS = [
  'attWrite3', 'attV2Write', 'attCoreEntity', 'attV2Ops', 'attStatFilters', 'attAppealWrite',
  'importLeave', 'importAttV2Records', 'exportData', 'loadAttOrg', 'loadAttOverview',
  'addWorkplace', 'removeWorkplace', 'addSetting', 'removeSetting', 'detailInfo', 'analyseOne',
  'archiveOne', 'deleteDetail', 'addGroup', 'addShift', 'addLeave', 'addSelfHoliday', 'addCycle',
  'viewMore', 'deleteMore', 'syncDingding', 'syncQywx', 'statDingdingPerson', 'syncGroupSchedule',
]

const M = {
  fold: '①高级操作面板未改用 EndpointFold',
  slot: (key: string) => `②缺少分组插槽 #group-${key}`,
  count: (n: number) => `③.eb 调试按钮数量不是 84：${n}`,
  panel: '④源码仍有未受 dev 守卫的高级操作面板标记',
  handler: (name: string) => `⑤缺少 handler 函数定义 ${name}`,
  subtitle: '⑥副标题仍承诺可展开高级操作',
  viewMore: '⑦v2group 详情未展示真实字段或其它分支文案被改',
  business: (what: string) => `⑧真实业务入口缺失：${what}`,
}

function templateSection(source: string): string {
  const end = source.indexOf('\n<script')
  return end < 0 ? source : source.slice(0, end)
}

function sliceFunction(source: string, name: string): string {
  const start = source.indexOf(`function ${name}(`)
  if (start < 0) throw new Error(`未找到函数 ${name}`)
  const end = source.indexOf('\n}', start)
  if (end < 0) throw new Error(`未找到函数 ${name} 的结束`)
  return source.slice(start, end + 2)
}

function failuresOf(source: string): string[] {
  const failures: string[] = []
  const tpl = templateSection(source)
  if (!tpl.includes('<EndpointFold')) failures.push(M.fold)
  for (const key of GROUP_KEYS) if (!tpl.includes(`#group-${key}`)) failures.push(M.slot(key))
  const ebCount = (tpl.match(/class="eb"/g) ?? []).length
  if (ebCount !== 84) failures.push(M.count(ebCount))
  if (source.includes('showAdvanced') || source.includes('advanced-operations-toggle') || source.includes('advanced-operations-panel')) {
    failures.push(M.panel)
  }
  for (const name of HANDLERS) if (!source.includes(`function ${name}(`)) failures.push(M.handler(name))
  if (source.includes('可展开高级操作')) failures.push(M.subtitle)
  const vm = sliceFunction(source, 'viewMore')
  const vmFields = ['groupName', 'checkType', 'participateList', 'shiftId', '参与人数', '未设置']
  if (
    !vm.includes("moreTab.value === 'v2group'") ||
    !vmFields.every((field) => vm.includes(field)) ||
    !vm.includes('d.groupName || d.shiftName || d.personId || d.workDate || it.name || it.id')
  ) {
    failures.push(M.viewMore)
  }
  const header = tpl.slice(tpl.indexOf('<header'), tpl.indexOf('</header>'))
  const entries: Array<[string, boolean]> = [
    ['月份选择', tpl.includes('v-model="month" type="month"')],
    ['导出', header.includes('@click="exportData"')],
    ['汇总', header.includes('@click="loadAttOverview"')],
    ['明细四按钮', ['detailInfo(r)', 'analyseOne(r)', 'archiveOne(r)', 'deleteDetail(r)'].every((h) => tpl.includes(`@click="${h}"`))],
    ['分页', tpl.includes('class="pagination"')],
    ['请假审核按钮', ["audit(a,'approved')", "audit(a,'rejected')", "auditAppealV2(a,'approved')", 'checkAppeal(a)', "updateAppealStatus(a,'processing')", 'archiveAppeal(a)'].every((h) => tpl.includes(h))],
    ['打卡地点区', tpl.includes('data-testid="attendance-workplaces"')],
    ['考勤设置区', tpl.includes('data-testid="attendance-settings"')],
    ['外部同步四按钮', ['syncDingding', 'syncQywx', 'statDingdingPerson', 'syncGroupSchedule'].every((h) => tpl.includes(`@click="${h}"`))],
  ]
  for (const [what, ok] of entries) if (!ok) failures.push(M.business(what))
  return failures
}

function replaceOnce(source: string, needle: string, replacement: string): string {
  const first = source.indexOf(needle)
  expect(first, `变异锚点未找到：${needle}`).toBeGreaterThanOrEqual(0)
  expect(source.indexOf(needle, first + 1), `变异锚点不唯一：${needle}`).toBe(-1)
  return source.slice(0, first) + replacement + source.slice(first + needle.length)
}

describe('R583 考勤页后端调试端点只对开发构建可见', () => {
  it('基线：守门条件全部满足', () => {
    expect(failuresOf(SRC)).toEqual([])
  })

  it('① 高级操作面板改用单一来源组件 EndpointFold', () => {
    expect(templateSection(SRC)).toContain('<EndpointFold')
    expect(SRC).toContain("import { EndpointFold } from '../components/admin'")
  })

  it('② 八个分组的具名插槽全部存在', () => {
    for (const key of GROUP_KEYS) expect(templateSection(SRC), key).toContain(`#group-${key}`)
  })

  it('③ 84 个 .eb 调试按钮一个不少', () => {
    expect((templateSection(SRC).match(/class="eb"/g) ?? []).length).toBe(84)
  })

  it('④ showAdvanced 调试开关与面板标记已从源码消失', () => {
    expect(SRC).not.toContain('showAdvanced')
    expect(SRC).not.toContain('advanced-operations-toggle')
    expect(SRC).not.toContain('advanced-operations-panel')
  })

  it('⑤ 30 个 handler 函数定义逐字保留', () => {
    for (const name of HANDLERS) expect(SRC, name).toContain(`function ${name}(`)
  })

  it('⑥ 副标题不再承诺高级操作', () => {
    expect(SRC).not.toContain('可展开高级操作')
    expect(templateSection(SRC)).toContain('并维护打卡地点与考勤设置')
  })

  it('⑦ viewMore 的 v2group 详情展示真实字段，其它分支文案不变', () => {
    const vm = sliceFunction(SRC, 'viewMore')
    expect(vm).toContain("moreTab.value === 'v2group'")
    for (const field of ['groupName', 'checkType', 'participateList', 'shiftId', '参与人数', '未设置']) expect(vm, field).toContain(field)
    expect(vm).toContain('d.groupName || d.shiftName || d.personId || d.workDate || it.name || it.id')
  })

  it('⑧ 真实业务入口仍在默认视图', () => {
    const tpl = templateSection(SRC)
    expect(tpl).toContain('v-model="month" type="month"')
    expect(tpl).toContain('data-testid="attendance-workplaces"')
    expect(tpl).toContain('data-testid="attendance-settings"')
    expect(tpl).toContain('data-testid="attendance-external-sync"')
    expect(tpl).toContain('class="pagination"')
  })

  it('反证⑥：换成裸 div v-if="showAdvanced" 时①与④判红', () => {
    const mutated = replaceOnce(SRC, '<EndpointFold', '<div v-if="showAdvanced">')
    expect(failuresOf(mutated)).toEqual([M.fold, M.panel])
  })

  it('反证⑦：删掉一个分组插槽时②判红', () => {
    const mutated = replaceOnce(SRC, '#group-import', '#group-removed')
    expect(failuresOf(mutated)).toEqual([M.slot('import')])
  })

  it('反证⑧：删掉一个 .eb 按钮时③判红', () => {
    const mutated = SRC.replace(/^ *<button class="eb"[^\n]*\n/m, '')
    expect((mutated.match(/class="eb"/g) ?? []).length).toBe(83)
    expect(failuresOf(mutated)).toEqual([M.count(83)])
  })

  it('反证⑨：删掉一个 handler 函数时⑤判红', () => {
    const mutated = replaceOnce(SRC, 'function deleteMore(', 'function deleteMoreRenamed(')
    expect(failuresOf(mutated)).toEqual([M.handler('deleteMore')])
  })
})
