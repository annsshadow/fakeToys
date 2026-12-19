// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 审批详情「退回」动作接线契约（t474）。
 *
 * 后端：PUT /work/v2/{id}/rollback（processing routes.rs）→ work_v2_id_rollback_core：
 * 状态机守卫（终态 403）、当前任务办理人归属门（403）、回到上一节点重新审批并追加
 * x_record(return)（含退回人/原因/目标节点），历史审批与意见只增不删。
 *
 * 可证伪：删按钮 / 删原因必填 / 删二次确认 / 删错误回显 / 删刷新跳转，本文件都红。
 */
// @vitest-environment node
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const SRC = readFileSync(resolve(import.meta.dirname, 'ApprovalTaskDetail.vue'), 'utf8')
const FACADE = readFileSync(
  resolve(import.meta.dirname, '../../../../packages/apis/src/domainFacades.ts'),
  'utf8',
)

describe('审批详情退回', () => {
  it('门面走真实端点 PUT /work/v2/{id}/rollback 且 body 带 reason', () => {
    expect(FACADE).toMatch(/rollbackTask:\s*\(workId: string, reason: string\)\s*=>/)
    expect(FACADE).toMatch(/api\.put\(`\/processplatform\/service\/processing\/work\/v2\/\$\{encodeURIComponent\(workId\)\}\/rollback`, \{ reason \}\)/)
    expect(SRC).toContain('approvalTaskService.rollbackTask(workId.value, reason)')
  })

  it('只在可办理态显示，且有必填原因与二次确认', () => {
    expect(SRC).toMatch(/v-if="actionable"[^>]*data-testid="task-rollback"|data-testid="task-rollback"[^>]*v-if="actionable"/s)
    expect(SRC).toMatch(/rollbackReason/)
    expect(SRC).toMatch(/function askRollback\(\): void/)
    expect(SRC).toMatch(/if \(submitting\.value \|\| !rollbackReason\.value\.trim\(\)\) return/)
    expect(SRC).toMatch(/<ConfirmDialog[^>]*@confirm="submitRollback"/s)
  })

  it('busy 防重、失败回显服务端原文、成功后刷新并跳转', () => {
    expect(SRC).toMatch(/if \(!workId\.value \|\| submitting\.value \|\| !reason\) return/)
    expect(SRC).toContain("actionError.value = describeFailure('退回失败', error)")
    expect(SRC).toMatch(/invalidateQueries\(\{ queryKey: \['r5', 'approval', 'detail'/)
    expect(SRC).toMatch(/router\.push\(backTarget\.value\)/)
  })
})
