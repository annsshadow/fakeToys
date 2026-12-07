// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// t401/R129：任务中心流程列读后端真返 work 值；空值兜底「流程任务」；原 workName 兼容不破坏。
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const source = readFileSync(resolve(__dirname, './ProcessTaskCenterApp.vue'), 'utf8')

// 流程列兜底链：workName（兼容旧字段）→ work（后端 task_list 真返）→ 流程任务（空值兜底）
const FLOW_CHAIN = "{{ item.workName || item.work || '流程任务' }}"

describe('R129 任务中心流程列 work 真值兜底契约', () => {
  it('①有 work 真值时流程列显示 work 而非恒占位', () => {
    expect(source).toContain(FLOW_CHAIN)
    expect(source).not.toContain("{{ item.workName || '流程任务' }}")
  })

  it('②work 与 workName 皆空时保留「流程任务」兜底', () => {
    expect(source).toMatch(/item\.work \|\| '流程任务' \}\}/)
  })

  it('③原 workName 兼容：兜底链首仍读 item.workName', () => {
    expect(source).toMatch(/\{\{ item\.workName \|\| item\.work/)
  })
})
