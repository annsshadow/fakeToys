// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * R614（t234）：待我审批列表的应用/流程列必须可读：已知机器键映射中文、未知非空原样、
 * 空串与缺失统一破折号。展示函数从真实源码提取函数体执行；模板接线用容忍空白/引号的正则；
 * 反证改真实源文件实跑判红、SHA256 还原。
 */
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import ts from 'typescript'
import { describe, expect, it } from 'vitest'

const SRC = readFileSync(fileURLToPath(new URL('./ApprovalTodo.vue', import.meta.url)), 'utf8')

function jsOf(src: string): string {
  const script = src.match(/<script setup[^>]*>([\s\S]*?)<\/script>/)?.[1] ?? ''
  return ts.transpileModule(script, {
    compilerOptions: { target: ts.ScriptTarget.ES2020, module: ts.ModuleKind.ESNext },
  }).outputText
}

function extractBlock(js: string, marker: string): string {
  const i = js.indexOf(marker)
  if (i < 0) return ''
  const open = js.indexOf('{', i)
  if (open < 0) return ''
  let depth = 0
  for (let p = open; p < js.length; p++) {
    if (js[p] === '{') depth++
    else if (js[p] === '}') {
      depth--
      if (depth === 0) return js.slice(i, p + 1)
    }
  }
  return ''
}

type DisplayFn = (raw?: string) => string

function displayFn(src: string): DisplayFn | null {
  const js = jsOf(src)
  const labels = extractBlock(js, 'const APPROVAL_NAME_LABELS')
  const fn = extractBlock(js, 'function displayApprovalName(')
  if (!labels || !fn) return null
  return new Function(labels + ';\n' + fn + ';\nreturn displayApprovalName;')() as DisplayFn
}

function rowSubBlock(src: string): string {
  const i = src.indexOf('<div class="o2-row-sub">')
  if (i < 0) return ''
  const end = src.indexOf('</div>', i)
  return src.slice(i, end < 0 ? src.length : end)
}

// 模板接线用容忍空白/引号的正则：格式变化不应判红，语义变化才判红。
const APP_FMT_RE = /应用：\s*\{\{\s*displayApplicationName\s*\(\s*item\s*\)\s*\}\}/
const PROC_FMT_RE = /流程：\s*\{\{\s*displayProcessName\s*\(\s*item\s*\)\s*\}\}/
const APP_RAW_RE = /String\s*\(\s*item\.applicationName\s*\?\?\s*['"]—['"]\s*\)/
const PROC_RAW_RE = /String\s*\(\s*item\.processName\s*\?\?\s*['"]—['"]\s*\)/

type Guard = { id: string; run: (src: string) => string }

const GUARDS: Guard[] = [
  {
    id: 'G1',
    run: (src) => {
      const display = displayFn(src)
      if (!display) return '缺少 displayApprovalName'
      const shown = display('seed-approval-flow')
      return shown === '审批流程' ? '' : 'seed 机器键未映射中文：' + shown
    },
  },
  {
    id: 'G2',
    run: (src) => {
      const display = displayFn(src)
      if (!display) return '缺少 displayApprovalName'
      if (display('') !== '—') return '空串未回退破折号：' + JSON.stringify(display(''))
      if (display(undefined) !== '—') return '缺失值未回退破折号：' + JSON.stringify(display(undefined))
      return ''
    },
  },
  {
    id: 'G3',
    run: (src) => {
      const display = displayFn(src)
      if (!display) return '缺少 displayApprovalName'
      const shown = display('custom-app')
      return shown === 'custom-app' ? '' : '未知非空值被替换：' + JSON.stringify(shown)
    },
  },
  {
    id: 'G4',
    run: (src) => {
      const display = displayFn(src)
      if (!display) return '缺少 displayApprovalName'
      const shown = display('报销审批流程')
      return shown === '报销审批流程' ? '' : '中文原值被改写：' + JSON.stringify(shown)
    },
  },
  {
    id: 'G5',
    run: (src) => {
      const block = rowSubBlock(src)
      if (!block) return '缺少 o2-row-sub 行结构'
      if (!APP_FMT_RE.test(block)) return '应用列未接线展示函数'
      if (!PROC_FMT_RE.test(block)) return '流程列未接线展示函数'
      if (APP_RAW_RE.test(src)) return '应用列仍是直出机器键的旧写法'
      if (PROC_RAW_RE.test(src)) return '流程列仍是直出机器键的旧写法'
      return ''
    },
  },
]

function failuresOf(src: string): string[] {
  const out: string[] = []
  for (const g of GUARDS) {
    const msg = g.run(src)
    if (msg) out.push(msg)
  }
  return out
}

function guard(id: string): Guard {
  const g = GUARDS.find((x) => x.id === id)
  if (!g) throw new Error('缺少守卫 ' + id)
  return g
}

describe('R614 待我审批应用/流程可读（每个保留原意独立 it）', () => {
  it('基线：全部守卫通过', () => {
    expect(failuresOf(SRC)).toEqual([])
  })
  it('① seed-approval-flow 映射为审批流程（G1）', () => {
    expect(guard('G1').run(SRC)).toBe('')
  })
  it('② 流程空串与缺失值回退破折号（G2）', () => {
    expect(guard('G2').run(SRC)).toBe('')
  })
  it('③ 未知非空值原样保留，不隐藏真实数据（G3）', () => {
    expect(guard('G3').run(SRC)).toBe('')
  })
  it('④ 含中文的原值原样返回（G4）', () => {
    expect(guard('G4').run(SRC)).toBe('')
  })
  it('⑤ 模板接线展示函数、无直出机器键、保留行结构（G5）', () => {
    expect(guard('G5').run(SRC)).toBe('')
  })
})
