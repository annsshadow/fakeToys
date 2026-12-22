// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t441 指派/转办：只保留无法从行为观测的断言。
 *
 * 其余 23 条（可见性按角色、当前处理人姓名、目录选人与过滤自己/当前处理人、
 * 二次确认、真实端点参数、busy 防重、三类查询刷新、失败原文）已迁移到
 * ApprovalTaskDetail.assign.behavior.test.ts（真挂载 + mock 门面/vue-query）。
 *
 * 保留理由：会话必须来自 SDK 的 vue 入口，而不是直接读 localStorage 或自建 store。
 * 这是模块来源约束，不是运行时行为（行为面已由测试注入会话证明），只能源码断言。
 */
// @vitest-environment node
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const SRC = readFileSync(resolve(import.meta.dirname, 'ApprovalTaskDetail.vue'), 'utf8')

describe('t441 指派/转办（来源约束）', () => {
  it('会话来自 SDK 的 vue 入口', () => {
    expect(SRC).toContain("from '@oa4rust/sdk/vue'")
  })
})
