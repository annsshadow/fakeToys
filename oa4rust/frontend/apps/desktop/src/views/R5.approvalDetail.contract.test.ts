// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R5 P2-02 领域审批详情契约：消除 /app/approval/detail/:id → /app/process 旧混杂巨页。
 * 一页内组织「基本信息→表单/附件→流转记录→审批动作」，数据/动作全走 approvalTaskService，
 * 路由必须真改 component。断言可失败：路由回 redirect、门面篡改均会变红。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const VIEW_DIR = import.meta.dirname
const VIEW = resolve(VIEW_DIR, 'ApprovalTaskDetail.vue')
const MAIN_TS = readFileSync(resolve(VIEW_DIR, '../main.ts'), 'utf8')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')

describe('R5 P2-02 审批详情：一页内闭环', () => {
  it('ApprovalTaskDetail.vue 存在且从路由取 :id', () => {
    expect(has(), '领域专属详情视图必须存在').toBe(true)
    const text = src()
    expect(text).toContain('data-testid="approval-task-detail-view"')
    expect(text, '从路由参数读取任务 ID').toMatch(/useRoute\([^)]*\).*params|route\.params\.id/)
    expect(text).toContain('route.params.id')
  })

  it('一页一职责：基本信息→表单/附件→流转记录→审批动作', () => {
    const text = src()
    expect(text, '任务基本信息').toContain('task-basic')
    expect(text, '表单与附件区块').toContain('task-form-attachments')
    expect(text, '流转记录区块').toContain('task-flow-log')
    expect(text, '审批动作区块').toContain('task-approval-actions')
    expect(text, '同意动作').toContain("submit('approve')")
    expect(text, '驳回动作').toContain("submit('reject')")
  })

  it('详情数据与审批动作走 approvalTaskService 门面，不新增 api 字面端点', () => {
    const text = src()
    expect(text).toContain('approvalTaskService.getTaskDetail')
    expect(text).toContain('approvalTaskService.listAttachments')
    expect(text).toContain('approvalTaskService.listFlowLog')
    expect(text).toContain('approvalTaskService.saveFormData')
    expect(text).toContain('approvalTaskService.approveTask')
    expect(text).toContain('approvalTaskService.rejectTask')
    expect(text, '不得直连 api 字面端点').not.toMatch(/api\.(get|post|put|delete)\(/)
  })
})

describe('R5 路由切换与保护性零回归', () => {
  it('/app/approval/detail/:id 真改 component，不再 redirect 旧巨页', () => {
    expect(MAIN_TS).toMatch(/path: '\/app\/approval\/detail\/:id',\s*name: 'ApprovalTaskDetail',\s*component: \(\) => import\('\.\/views\/ApprovalTaskDetail\.vue'\)/)
    expect(MAIN_TS).not.toMatch(/path: '\/app\/approval\/detail\/:id',\s*redirect:/)
  })

  it('旧 /app/process、58 别名、/login 兜底与其余 5 条 process redirect 零回归', () => {
    expect(MAIN_TS).toContain("path: 'process'")
    const redirects = [...MAIN_TS.matchAll(/redirect: '\/app\/process'/g)]
    // R35 workbench/started 改 component 后 process redirect 全局清零至 0 条；断言不删不软化
    expect(redirects.length, 'R35 workbench/started component 化后 process redirect 全局清零基线 0').toBe(0)
    const aliases = [...MAIN_TS.matchAll(/\{ path: '([^']+)', redirect: '\/app\/admin\/([^']+)' \}/g)]
    expect(aliases.length).toBe(58)
    for (const m of aliases) expect(m[1]).toBe(m[2])
    expect(MAIN_TS).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
  })
})
