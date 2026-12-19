// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t441（选项 C）：指派/转办的语义增量契约。
 *
 * 后端：POST /task/{id}/transfer/{person}（task_transfer）授权面 =
 * 当前办理人 ∪ 发起人 ∪ 上游办理人 ∪ admin；状态守卫 active/pending/processing；
 * 响应带 fromPerson/toPerson/person；x_record 记 action/fromPerson/toPerson/operator。
 *
 * 可证伪：把可见性、目录选人、二次确认、刷新、当前处理人展示任一拆掉，本文件红。
 */
// @vitest-environment node
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const SRC = readFileSync(resolve(import.meta.dirname, 'ApprovalTaskDetail.vue'), 'utf8')

describe('t441 指派/转办', () => {
  it('①可见性按角色：当前办理人 / 发起人 / admin 才显示', () => {
    // 会话来源与角色判定
    expect(SRC).toContain("from '@oa4rust/sdk/vue'")
    expect(SRC).toMatch(/const canAssign = computed\(/)
    expect(SRC).toMatch(/actionable\.value\s*\|\|/)
    expect(SRC).toMatch(/isAdminRole\.value/)
    expect(SRC).toMatch(/initiator\.value === me\.value/)
    // 发起人取自任务详情里的 creator，不是猜
    expect(SRC).toMatch(/basic\.value\.creator/)
    // 面板挂在 canAssign 下
    expect(SRC).toMatch(/v-if="canAssign"/)
    // 当前处理人展示（姓名解析复用组织人员详情端点）
    expect(SRC).toContain('data-testid="transfer-current-person"')
    expect(SRC).toContain('orgPersonService.getPersonDetail(')
  })

  it('②目标人从人员目录选 + 二次确认 + 提交真实端点', () => {
    // 目录搜索，而不是手输 id
    expect(SRC).toContain('<OrganizationSelector')
    expect(SRC).toContain(':searcher="searchAssignPersons"')
    expect(SRC).toMatch(/orgPersonService\.searchPeople\(/)
    // 过滤自己
    expect(SRC).toMatch(/id === me\.value/)
    // 二次确认：按钮只打开确认框，真正提交由 ConfirmDialog 触发
    expect(SRC).toMatch(/function askTransfer\(\)/)
    expect(SRC).toMatch(/transferConfirmOpen\.value = true/)
    // t578：本页有两个 ConfirmDialog，裸标签断言在删掉其中一个时仍绿（已注入实证）。
    // 逐字钉住转办那一个的关键绑定，而不是「存在某个确认框」。
    expect(SRC).toContain(':open="transferConfirmOpen"')
    expect(SRC).toContain('confirm-text="确认指派"')
    expect(SRC).toMatch(/@confirm="submitTransfer"/)
    // 提交走门面的真实端点（路径参数 person）
    expect(SRC).toContain('approvalTaskService.transferTask(taskId.value, person)')
    // busy 防重复
    expect(SRC).toMatch(/if \(!taskId\.value \|\| submitting\.value \|\| !person\) return/)
  })

  it('③成功后刷新详情与列表', () => {
    expect(SRC).toMatch(/invalidateQueries\(\{ queryKey: \['r5', 'approval', 'detail'/)
    expect(SRC).toMatch(/invalidateQueries\(\{ queryKey: \['r4', 'approval', 'todo'\] \}\)/)
    expect(SRC).toMatch(/invalidateQueries\(\{ queryKey: \['r14', 'workbench', 'todo'\] \}\)/)
    // 失败透传服务端原文
    expect(SRC).toContain("describeFailure('转办失败', error)")
  })
})
