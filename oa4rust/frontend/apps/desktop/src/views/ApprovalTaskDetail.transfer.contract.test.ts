// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 审批详情页「转办」动作接线契约（t418）。
 *
 * 后端真实实现：`POST /task/{id}/transfer/{person}`（processing routes.rs:61 →
 * lib.rs task_transfer）：会话门 + 行锁 + `u4_require_actor` 归属门 + 状态守卫
 * （只允许 active/pending/processing，否则 400「task status is …，无法转办」）
 * + 更新 x_task.person + 写 x_record(type=transfer) + 返回 {id,newPerson}。
 *
 * 可证伪：删掉转办按钮/请求/错误回显任何一块，本文件就红。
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

describe('审批详情页转办', () => {
  it('门面走真实端点 POST /task/{id}/transfer/{person}', () => {
    expect(FACADE).toMatch(/transferTask:\s*\(taskId: string, person: string\)\s*=>/)
    expect(FACADE).toMatch(
      /\/task\/\$\{encodeURIComponent\(taskId\)\}\/transfer\/\$\{encodeURIComponent\(person\)\}/,
    )
    expect(SRC, '详情页必须调用门面而不是直连 api').toContain(
      'approvalTaskService.transferTask(',
    )
  })

  it('有转办入口，且带防重复提交与可办理守卫', () => {
    expect(SRC).toContain('data-testid="task-transfer"')
    // 输入面板默认收起：不污染表单字段的 input 计数（R538/R547 运行时断言）。
    expect(SRC).toContain('v-if="transferOpen"')
    expect(SRC).toMatch(/transferPerson/)
    expect(SRC).toMatch(/async function submitTransfer\(\)/)
    expect(SRC, '必须复用 submitting 防重复').toMatch(/submitting\.value/)
    expect(SRC, '不可办理时不得发请求').toMatch(/if \(!actionable\.value\)/)
  })

  it('失败回显服务端原文（describeFailure），成功后刷新详情与待办', () => {
    expect(SRC).toContain("actionError.value = describeFailure('转办失败', error)")
    expect(SRC).toMatch(/invalidateQueries\(\{ queryKey: \['r5', 'approval', 'detail'/)
    expect(SRC).toMatch(/invalidateQueries\(\{ queryKey: \['r4', 'approval', 'todo'\] \}\)/)
  })

  it('目标人为空时不发请求', () => {
    // 守卫是复合条件：!taskId || submitting || !person → return。
    expect(SRC).toMatch(/if \([^)]*!person\)\s*return/)
  })
})
