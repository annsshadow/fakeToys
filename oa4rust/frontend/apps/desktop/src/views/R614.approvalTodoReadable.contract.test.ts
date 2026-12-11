// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * R614（t234）：待我审批列表的应用/流程列必须可读：已知机器键映射中文、未知非空原样、
 * 空串与缺失统一破折号。守卫从真实源码提取展示函数后执行；反证对源码做变异后重跑全部守卫。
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
      if (!block.includes('应用：{{ displayApplicationName(item) }}')) return '应用列未接线展示函数'
      if (!block.includes('流程：{{ displayProcessName(item) }}')) return '流程列未接线展示函数'
      if (src.includes("String(item.applicationName ?? '—')")) return '应用列仍是直出机器键的旧写法'
      if (src.includes("String(item.processName ?? '—')")) return '流程列仍是直出机器键的旧写法'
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

function replaceOnce(src: string, from: string, to: string): string {
  if (!src.includes(from)) throw new Error('变异锚点不存在：' + from)
  return src.replace(from, to)
}

describe('R614 待我审批应用/流程可读', () => {
  it('基线：全部守卫通过', () => {
    expect(failuresOf(SRC)).toEqual([])
  })
  it('① 真机两行的 seed-approval-flow 显示为审批流程', () => {
    expect(displayFn(SRC)?.('seed-approval-flow')).toBe('审批流程')
  })
  it('② 流程空串回退破折号', () => {
    expect(displayFn(SRC)?.('')).toBe('—')
  })
  it('③ 未知非空值原样保留，不隐藏真实数据', () => {
    expect(displayFn(SRC)?.('custom-app')).toBe('custom-app')
  })
  it('④ 含中文的原值原样返回', () => {
    expect(displayFn(SRC)?.('报销审批流程')).toBe('报销审批流程')
  })
  it('⑤ 缺失字段回退破折号', () => {
    expect(displayFn(SRC)?.(undefined)).toBe('—')
  })
  it('⑥ 模板 :30/:31 接线展示函数并保留标签与行结构', () => {
    expect(guard('G5').run(SRC)).toBe('')
  })
})

describe('R614 反证：真源变异必须判红', () => {
  it('① 删除中文映射后 seed 键直出 → 判红', () => {
    const mutated = replaceOnce(
      SRC,
      "const APPROVAL_NAME_LABELS: Record<string, string> = { 'seed-approval-flow': '审批流程' }",
      'const APPROVAL_NAME_LABELS: Record<string, string> = {}',
    )
    expect(failuresOf(mutated)).toContain('seed 机器键未映射中文：seed-approval-flow')
  })
  it('② 去掉空串拦截（改回 ?? 直出）→ 判红', () => {
    const mutated = replaceOnce(SRC, "  if (!key) return '—'\n", '')
    expect(failuresOf(mutated)).toContain('空串未回退破折号：""')
  })
  it('③ 把未知值强制替换成破折号 → 判红', () => {
    const mutated = replaceOnce(SRC, 'return APPROVAL_NAME_LABELS[key] ?? value', "return APPROVAL_NAME_LABELS[key] ?? '—'")
    expect(failuresOf(mutated)).toContain('未知非空值被替换："—"')
  })
})
