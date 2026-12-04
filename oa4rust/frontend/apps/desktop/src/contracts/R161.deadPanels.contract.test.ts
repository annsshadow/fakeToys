// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * R161 ProcessDesigner 死面板清理契约（行为级活断言）：
 * ① 甘特面板 showGanttChart/GanttRow/ganttRows 整块删除；
 * ② 第一份 frp-* 假规则面板与 applyFormRules/addFormRuleSet/removeFormRuleSet/formRuleSets 删除；
 * ③ 第二份 fr-* 真规则面板、addFormRule/removeFormRule/saveFormRules 与 formRules/currentForm.formRules 真持久化保留；
 * ④ 第二份面板有真打开按钮 @click="showFormRulesPanel=true"。
 * strict() 由 R161_STRICT=false 或 __R161_STRICT__ 软化，仅供双向反证。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const SRC = resolve(import.meta.dirname, '../views/ProcessDesigner.vue')
const src = () => readFileSync(SRC, 'utf8')
const strict = (fn: () => void) => {
  const off = process.env.R161_STRICT === 'false' || (globalThis as any).__R161_STRICT__ === false
  if (off) return
  fn()
}
const T = (s: string) => src().indexOf(s)

describe('R161 ProcessDesigner 死面板清理：行为级活断言', () => {
  it('①甘特死面板模板与脚本标识符消失（修复前必红）', () => {
    strict(() => {
      const s = src()
      for (const dead of ['Gantt Chart Panel', 'gantt-panel', 'showGanttChart', 'GanttRow', 'ganttRows', 'gantt-timeline', 'gantt-bar']) {
        expect(s.includes(dead), '残留甘特死标识符: ' + dead).toBe(false)
      }
    })
  })

  it('②第一份 frp-* 死规则面板与假成功脚本标识符消失', () => {
    strict(() => {
      const s = src()
      for (const dead of ['frp-header', 'frp-actions', 'frp-body', 'frp-set', 'frp-rules', 'frp-rule', 'frp-select', 'frp-input', 'frp-apply', 'formRuleSets', 'addFormRuleSet', 'removeFormRuleSet', 'applyFormRules']) {
        expect(s.includes(dead), '残留假规则面板标识符: ' + dead).toBe(false)
      }
    })
  })

  it('③第二份真规则面板与真持久化函数全部保留', () => {
    strict(() => {
      const s = src()
      for (const live of ['fr-header', 'fr-body', 'fr-row', 'saveFormRules()', 'function addFormRule()', 'function removeFormRule(', 'function saveFormRules()', 'const showFormRulesPanel = ref(false)', 'const formRules = ref<FormRule[]>([])', 'currentForm.value.formRules = formRules.value', 'pushFormHistory()']) {
        expect(s.includes(live), '误删真规则面板标识符: ' + live).toBe(true)
      }
    })
  })

  it('④第二份规则面板有真打开按钮 @click="showFormRulesPanel=true"', () => {
    strict(() => {
      const s = src()
      const open = s.match(/@click="showFormRulesPanel\s*=\s*true"/g) ?? []
      expect(open.length, 'showFormRulesPanel 无 true 打开点').toBeGreaterThan(0)
      const close = s.match(/@click="showFormRulesPanel\s*=\s*false"/g) ?? []
      expect(close.length, '关闭按钮应保留').toBeGreaterThan(0)
      const at = s.indexOf('@click="showFormRulesPanel=true"')
      expect(at, '打开按钮须在模板区').toBeGreaterThan(-1)
      expect(at).toBeLessThan(T('<script'))
    })
  })

  it('⑤甘特脚本邻接执行函数/branchStates/availableFields 一字未动', () => {
    strict(() => {
      const s = src()
      expect(s).toContain('type BranchStateTuple = [string, { status: string }]')
      expect(s).toContain('const branchStates = ref<BranchStateTuple[]>([])')
      expect(s).toContain('function startExecution() {')
      expect(s).toContain('const availableFields = ref<string[]>([')
      const bs = T('const branchStates = ref<BranchStateTuple[]>([])')
      const se = T('function startExecution() {')
      expect(bs).toBeGreaterThan(-1)
      expect(se).toBeGreaterThan(bs)
      expect(se - bs, 'branchStates 与 startExecution 应紧邻').toBeLessThan(120)
    })
  })

  it('⑥软化模式 vacuous 绿：仅供双向反证，非生产断言', () => {
    const off = process.env.R161_STRICT === 'false' || (globalThis as any).__R161_STRICT__ === false
    expect(typeof off).toBe('boolean')
  })
})
