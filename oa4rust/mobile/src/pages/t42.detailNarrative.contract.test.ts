// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * t42 / R11 行为级契约：移动审批详情弹窗从「附件/流转/日志平铺」重组为
 * 「概要 → 表单/附件 → 流转记录 → 审批动作大按钮」一屏叙事闭环（拇指优先）。
 * 逐字锚点切片 + 区块顺序 + a11y 双通道 + 禁硬编码；顺序打乱/改回平铺即变红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const src = resolve(import.meta.dirname, '..')
const read = (rel: string): string => readFileSync(resolve(src, rel), 'utf8')
const P = read('pages/process/process.vue')

function between(source: string, start: string, end: string): string {
  const a = source.indexOf(start)
  const b = source.indexOf(end, a + 1)
  expect(a, 'missing start anchor: ' + start).toBeGreaterThanOrEqual(0)
  expect(b, 'missing end anchor: ' + end).toBeGreaterThan(a)
  return source.slice(a, b)
}
function linesWith(source: string, needle: string): string[] {
  return source.split('\n').filter((l) => l.includes(needle))
}
function expectPressable(line: string, label: string): void {
  expect(line).toContain('role="button"')
  expect(line).toContain('tabindex="0"')
  expect(line).toContain('aria-label="' + label + '"')
  expect(line).toContain('@tap=')
  expect(line).toContain('@keydown.enter=')
  expect(line).toContain('@keydown.space.prevent=')
}

describe('t42 R11 移动审批详情弹窗叙事闭环契约', () => {
  const body = between(P, '<scroll-view v-else scroll-y class="sheet-body">', '</scroll-view>')

  it('DETAIL 区块顺序：概要 → 表单/附件 → 流转记录 → 动作大按钮（拇指优先）', () => {
    const summary = body.indexOf('class="o2-kv"')
    const attach = body.indexOf('>人员 / 组织<')
    const records = body.indexOf('>流程信息<')
    const actions = body.indexOf('class="o2-action-bar"')
    expect(summary, 'missing o2-kv 概要').toBeGreaterThanOrEqual(0)
    expect(attach, 'missing 人员/组织 区块').toBeGreaterThan(summary)
    expect(records, 'missing 流程信息 区块').toBeGreaterThan(attach)
    expect(actions, 'missing o2-action-bar 审批动作').toBeGreaterThan(records)
    expect(body).toMatch(/class="o2-kv"[\s\S]*人员 \/ 组织[\s\S]*流程信息[\s\S]*class="o2-action-bar"/)
  })

  it('概要真消费详情状态：标题/状态/应用名称 + 空态 role=alert 不造假', () => {
    const summary = between(body, 'class="o2-kv"', '人员 / 组织')
    expect(summary).toContain('detailSummary.status')
    expect(summary).toContain('detailSummary.applicant')
    expect(summary).toContain('状态')
    expect(summary).toContain('应用名称')
    expect(summary).not.toContain('发起人：')
    expect(summary).not.toContain('{{ 待审批 }}')
    expect(summary).not.toContain('{{ 张三 }}')
    expect(summary).toContain('暂无可展示的关键字段')
    expect(P).toContain('class="o2-detail-title" data-testid="h5-process-detail-title"')
  })

  it('概要状态/应用名称按字段名真读取 detailTarget 行数据（禁位置拆分造假）', () => {
    const script = P.slice(0, P.indexOf('<template>'))
    expect(script).toContain('const detailSummary = computed(() => {')
    expect(script).toContain('detailTarget.value?.row')
    expect(script).toContain('metaOf(')
    expect(script).toContain('function actDetail(')
    expect(script).toContain('act(row, action)')
    // F1/F2 收紧：必须按字段名显式读取，metaOf 仅供列表展示，禁按 ' · ' 位置拆分
    expect(script).toContain("row.taskStatus ?? row.workStatus")
    expect(script).toContain("row.applicationName")
    expect(script).toContain("typeof row.applicationName === 'string'")
    expect(script).toContain("typeof status === 'string'")
    expect(script.indexOf('const detailSummary = computed(() => {')).toBeGreaterThanOrEqual(0)
    expect(script.indexOf('function actDetail(')).toBeGreaterThan(script.indexOf('const detailSummary = computed(() => {'))
    const detailSummaryBlock = script.slice(script.indexOf('const detailSummary = computed(() => {'), script.indexOf('function actDetail('))
    expect(detailSummaryBlock).not.toContain(".split(' · ')")
    expect(detailSummaryBlock).not.toContain('parts[1]')
    expect(detailSummaryBlock).not.toContain('parts[0]')
  })

  it('表单/附件 + 流转记录真消费既有数据，无造假占位', () => {
    const form = between(body, '>人员 / 组织<', '>流程信息<')
    expect(form).toContain('detailAttachments.length')
    expect(form).toContain("textOf(a, ['name', 'id'], '附件')")
    const flow = between(body, '>流程信息<', 'class="o2-action-bar"')
    expect(flow).toContain('detailRecords.length')
    expect(flow).toContain("textOf(rc, ['title', 'id'], '记录')")
    expect(flow).toContain('detailWorklogs.length')
    expect(flow).toContain("textOf(w, ['activityName', 'title', 'id'], '日志')")
    expect(flow).toContain('无流转记录')
    expect(flow).toContain('无工作日志')
  })

  it('审批动作大按钮复用 actDetail 并重入既有 act，完整 a11y 且触控 >=44px', () => {
    const actions = body.slice(body.indexOf('class="o2-action-bar"'))
    const reject = linesWith(actions, 'actDetail(\'reject\')').find((l) => l.includes('@tap')) ?? ''
    const approve = linesWith(actions, 'actDetail(\'approve\')').find((l) => l.includes('@tap')) ?? ''
    expect(reject).toContain('class="o2-cta-btn is-danger"')
    expect(reject).toContain('role="button"')
    expect(reject).toContain('tabindex="0"')
    expect(reject).toContain('@tap.stop="actDetail(\'reject\')"')
    expect(reject).toContain('@keydown.enter.stop="actDetail(\'reject\')"')
    expect(approve).toContain('class="o2-cta-btn"')
    expect(approve).toContain('role="button"')
    expect(approve).toContain('tabindex="0"')
    expect(approve).toContain('@tap.stop="actDetail(\'approve\')"')
    expect(approve).toContain('@keydown.enter.stop="actDetail(\'approve\')"')
    const css = read('theme/mobile-components.css')
    expect(css).toMatch(/\.o2-cta-btn[^{]*\{[^}]*min-height:\s*var\(--touch-target-min\)/)
    expect(P).toContain('class="o2-action-bar"')
  })

  it('守卫零破坏：detailGate/openDetail/closeDetail 与 R544 原生按钮锚点保留', () => {
    expect(P).toContain('const detailGate = createLatestGate()')
    expect(P).toContain('const token = detailGate.begin()')
    expect(P).toContain('function closeDetail() {\n  detailGate.begin()')
    expect(P).toContain('async function openDetail(row: Record<string, unknown>, i: number)')
    expect(P).toContain('@tap="closeDetail"')
    expect(P).not.toContain('api/processplatform')
  })
});
