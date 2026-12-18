// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 审批详情页动作面：只保留后端**真实**的 approve/reject。
 *
 * 语义核对见 docs/work/cross/notes/2026-12-19-013-approval-actions-batch1.md：
 * work/v2/{id}/retract|rollback|terminate|terminate/manage 四个 handler 是空壳
 * （只 SELECT、无权限门、无状态变更），给它们加按钮等于假交互；
 * 真实的 /work/v3/retract 是发起人侧动作，放在 StartedWorkView。
 *
 * 反证（必须判红）：删掉驳回/通过按钮，或在 action-bar 里加任何第三个动作按钮。
 */
// @vitest-environment node
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const SRC = readFileSync(resolve(import.meta.dirname, 'ApprovalTaskDetail.vue'), 'utf8')

/** action-bar 里的按钮源码片段。 */
function actionBar(): string {
  const start = SRC.indexOf('class="action-bar"')
  if (start < 0) throw new Error('找不到 action-bar')
  return SRC.slice(start, SRC.indexOf('</div>', start))
}

describe('审批详情页动作面', () => {
  it('保留既有 approve/reject 两钮，且仍走 taskId + payload', () => {
    expect(SRC).toContain("@click=\"submit('reject')\"")
    expect(SRC).toContain("@click=\"submit('approve')\"")
    expect(SRC).toContain('approvalTaskService.approveTask(taskId.value, payload)')
    expect(SRC).toContain('approvalTaskService.rejectTask(taskId.value, payload)')
  })

  it('action-bar 恰好两个按钮，不引入后端空壳动作（retract/rollback/terminate）', () => {
    const bar = actionBar()
    expect((bar.match(/<button/g) ?? []).length).toBe(2)
    for (const action of ['retract', 'rollback', 'terminate']) {
      expect(SRC.toLowerCase()).not.toContain(`submit('${action}')`)
    }
  })

  it('错误仍经 describeFailure 回显服务端文案', () => {
    expect(SRC).toContain("actionError.value = describeFailure('提交失败', error)")
  })
})
