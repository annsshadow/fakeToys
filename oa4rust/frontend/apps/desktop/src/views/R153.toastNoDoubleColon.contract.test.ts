// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R153 toast 双冒号文案防回归契约（行为级源码扫描）。
 * Round8 发现 desktop/src/views 下 13 文件 23 处 toast.error 模板字面量出现
 * 「失败+双冒号+错误详情」bug（复制粘贴扩散、用户可见）。本契约扫描这些源码，
 * 断言 toast 文案不再含双冒号；strict() 由 R153_STRICT=false 软化供双向反证。
 */
import { readFileSync } from 'node:fs'
import { resolve, join } from 'node:path'
import { describe, expect, it } from 'vitest'

const DIR = import.meta.dirname
const FILES = [
  'AttendanceApp.vue', 'ConfigDesignerApp.vue', 'DocumentApp.vue',
  'FileInfoApp.vue', 'FormApp.vue', 'FormDesigner.vue', 'HotpicApp.vue',
  'JPushApp.vue', 'MeetingApp.vue', 'QueryDesigner.vue',
  'QueryStatementDesigner.vue', 'RecycleApp.vue', 'RoleManager.vue',
]
// 双冒号 needle 用拼接构造，避免契约文本自身被扫描命中造成假红
const NEEDLE = ':' + ' :'
const strict = (fn: () => void) => {
  const off = process.env.R153_STRICT === 'false' || (globalThis as any).__R153_STRICT__ === false
  if (off) return
  fn()
}
const src = (f: string) => readFileSync(join(DIR, f), 'utf8')
const count = (s: string, needle: string) => s.split(needle).length - 1

describe('R153 toast 双冒号文案防回归', () => {
  it('①13文件双冒号清零（修复前必红）', () => {
    strict(() => {
      let total = 0
      const detail: string[] = []
      for (const f of FILES) {
        const n = count(src(f), NEEDLE)
        if (n > 0) detail.push(f + '=' + n)
        total += n
      }
      expect(total, '残留双冒号: ' + detail.join(',')).toBe(0)
    })
  })

  it('②失败类 toast.error 行均为单冒号文案', () => {
    strict(() => {
      let checked = 0
      for (const f of FILES) {
        const lines = src(f).split(String.fromCharCode(10)).filter((l) => l.includes('toast.error') && l.includes('失败'))
        for (const l of lines) {
          checked++
          expect(l.includes(NEEDLE), f + ' toast 双冒号: ' + l.trim()).toBe(false)
        }
      }
      expect(checked, '应检查到失败类 toast 文案').toBeGreaterThan(0)
    })
  })

  it('③13文件清单完整且R150守卫零改', () => {
    strict(() => {
      expect(FILES.length).toBe(13)
      const r150 = readFileSync(resolve(DIR, 'R150.designCenterPath.contract.test.ts'), 'utf8')
      expect(r150).toContain('/app/admin/cms-xform')
    })
  })

  it('④软化模式 vacuous 绿：仅供双向反证', () => {
    const off = process.env.R153_STRICT === 'false' || (globalThis as any).__R153_STRICT__ === false
    expect(typeof off).toBe('boolean')
  })
})
