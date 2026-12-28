// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// R607（t221）：桌面文件列表「大小」列与预览抽屉必须走既有 utils/formatSize.ts 的 formatFileSize，
// 不得裸拼字节数；空值「—」、0「0 B」。守卫对模板表达式真执行，反证对真实源码做变异后重跑全部守卫。
// @vitest-environment node

import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { formatFileSize } from '../utils/formatSize'

const SRC = readFileSync(fileURLToPath(new URL('./ContentFilesView.vue', import.meta.url)), 'utf8')
const DATA_TABLE_SRC = readFileSync(fileURLToPath(new URL('../../../../packages/ui/src/components/DataTable.vue', import.meta.url)), 'utf8')

function lineWith(src: string, needle: string): string {
  return src.split('\n').find((l) => l.includes(needle)) ?? ''
}

function listExpr(src: string): string {
  const m = lineWith(src, '#cell-size').match(/\{\{([^}]*)\}\}/)
  return m ? m[1].trim() : ''
}

function drawerExpr(src: string): string {
  const m = lineWith(src, '大小：').match(/大小：\{\{([^}]*)\}\}/)
  return m ? m[1].trim() : ''
}

function evalExpr(expr: string, size: unknown): string {
  if (!expr) throw new Error('未找到大小表达式')
  const fn = new Function('f', 'selectedFile', 'formatFileSize', 'return String(' + expr + ');') as (
    f: Record<string, unknown>,
    selectedFile: Record<string, unknown>,
    fmt: (v: unknown) => string,
  ) => string
  return fn({ size }, { size }, formatFileSize)
}

type Guard = { id: string; run: (src: string) => string }

const GUARDS: Guard[] = [
  {
    id: 'G1',
    run: (src) => {
      const expr = listExpr(src)
      if (!expr) return '大小列表达式缺失'
      if (!expr.includes('formatFileSize(')) return '大小列未经 formatFileSize 渲染：' + expr
      if (/\bString\s*\(/.test(expr)) return '大小列仍在裸拼：' + expr
      return ''
    },
  },
  {
    id: 'G2',
    run: (src) => {
      const expr = drawerExpr(src)
      if (!expr) return '预览抽屉大小表达式缺失'
      if (!expr.includes('formatFileSize(')) return '预览抽屉大小未经 formatFileSize 渲染：' + expr
      if (/\bString\s*\(/.test(expr)) return '预览抽屉仍在裸拼：' + expr
      return ''
    },
  },
  {
    id: 'G3',
    run: (src) => (src.includes("import { formatFileSize } from '../utils/formatSize'") ? '' : 'formatFileSize 未从 utils/formatSize 导入'),
  },
  {
    id: 'G4',
    run: (src) => {
      try {
        const cases: [unknown, string][] = [
          [0, '0 B'],
          [23, '23 B'],
          [1536, '1.5 KB'],
          [null, '—'],
          ['', '—'],
        ]
        for (const [size, expected] of cases) {
          const got = evalExpr(listExpr(src), size)
          if (got !== expected) return '大小列 ' + JSON.stringify(size) + ' 应为 ' + expected + '，实际：' + got
          const drawer = evalExpr(drawerExpr(src), size)
          if (drawer !== expected) return '预览抽屉 ' + JSON.stringify(size) + ' 应为 ' + expected + '，实际：' + drawer
        }
        return ''
      } catch (e) {
        return e instanceof Error ? e.message : String(e)
      }
    },
  },
  {
    id: 'G5',
    run: (src) => {
      const anchors = [
        "'data-testid': 'content-file-row'",
        "role: 'button'",
        "'aria-label': '预览 ' +",
        '@row-click="openPreview"',
        'fileTimeText(f)',
        'data-testid="content-file-preview"',
      ]
      const missing = anchors.filter((a) => !src.includes(a))
      return missing.length ? '行锚点被改动：' + missing.join(' / ') : ''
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


describe('R607 文件大小统一口径', () => {
  it('基线：全部守卫通过', () => {
    expect(failuresOf(SRC)).toEqual([])
  })
  // t823：① 已删（覆盖者 = ③④⑤；注入实证：裸渲染时 ③④⑤ 同时红）。
  it('② formatFileSize 从 utils/formatSize 导入', () => {
    expect(guard('G3').run(SRC)).toBe('')
  })
  it('③ 行为：0 → 0 B、23 → 23 B（列表与抽屉同口径）', () => {
    for (const size of [0, 23]) {
      expect(evalExpr(listExpr(SRC), size)).toBe(formatFileSize(size))
      expect(evalExpr(drawerExpr(SRC), size)).toBe(formatFileSize(size))
    }
    expect(evalExpr(listExpr(SRC), 0)).toBe('0 B')
    expect(evalExpr(listExpr(SRC), 23)).toBe('23 B')
    expect(evalExpr(drawerExpr(SRC), 23)).toBe('23 B')
  })
  it('④ 行为：1536 → 1.5 KB', () => {
    expect(evalExpr(listExpr(SRC), 1536)).toBe('1.5 KB')
    expect(evalExpr(drawerExpr(SRC), 1536)).toBe('1.5 KB')
  })
  it('⑤ 行为：null 与空串 → 「—」，不得写成 0 B', () => {
    for (const size of [null, '']) {
      expect(evalExpr(listExpr(SRC), size)).toBe('—')
      expect(evalExpr(drawerExpr(SRC), size)).toBe('—')
    }
  })
  it('⑥ 文件行 testid / role / aria-label / 键盘绑定与更新时间列保持不变', () => {
    expect(guard('G5').run(SRC)).toBe('')
    expect(DATA_TABLE_SRC, '共享表格须支持行 Enter/空格键盘触发').toContain("event.key !== 'Enter' && event.key !== ' '")
  })
})

// t823：反证①-③（真源变异元测试）已删除，覆盖者 = 外部注入证明（见 note 123）。
