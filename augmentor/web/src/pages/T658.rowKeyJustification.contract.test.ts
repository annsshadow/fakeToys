// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t658：Table rowKey 下标键「留必有据」契约（源码字符串断言，R503/R578 惯例）。
 *
 * 存在理由：t60 整改后仍有若干 Table 用数组下标作 rowKey。判据不是「下标一律要换」——
 * 数据条目无 id、内容可重复时，编一个会撞的复合键比下标更糟。真正要保证的是：
 * 每一处保留的下标键旁边都写明了为何没有稳定业务键（否则下一个人不知道它是
 * 「权衡后的保留」还是「漏改」）。本守卫把这份逐处审计结论钉成可证伪断言。
 *
 * 证伪方式：删掉任一处下标键上方的保留理由注释 → 该处断言红；把某个本有稳定键的
 * 表（高频词）改回下标键 → 既有 Analysis.test.tsx:975 行为测试精确红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const read = (name: string) => readFileSync(resolve(import.meta.dirname, name), 'utf8')

/**
 * 锚定每处函数式下标键 `rowKey={(_, ...) => String(...)}`，断言其上方紧邻的
 * 注释块里出现「保留」或「没有 id / 无 id / 无 id / 没有可证明唯一」这类判据词。
 * 用行回扫，只认紧邻的注释行（不跨空行、不跨 JSX 标签），避免误命中别处注释。
 */
function justifiedIndexKey(src: string, kind: string): boolean {
  const lines = src.split('\n')
  const idx = lines.findIndex(
    (l) => l.includes('rowKey={(_') && l.includes('String(') && l.includes(kind),
  )
  if (idx < 0) return false
  let reason = ''
  for (let i = idx - 1; i >= 0 && lines[i].trim().startsWith('//'); i--) {
    reason = lines[i] + '\n' + reason
  }
  return /保留|没有 id|无 id|无可证明唯一|没有可证明唯一|会撞|开放对象|任意形状/.test(reason)
}

describe('t658 Table 下标 rowKey 留必有据', () => {
  it('7 处保留的函数式下标键都带「为何无稳定键」的理由注释', () => {
    // 本文件位于 src/pages/，下列路径相对 import.meta.dirname 解析
    const cases: Array<[string, string]> = [
      ['../components/DataList.tsx', 'index'],
      ['Analysis.tsx', 'i'],
      ['../components/ExportDialog.tsx', 'index'],
      ['Export.tsx', 'index'],
      ['Multimodal.tsx', 'index'],
      ['Security.tsx', 'index'],
      ['Versions.tsx', 'index'],
    ]
    for (const [file, kind] of cases) {
      expect(justifiedIndexKey(read(file), kind), `${file} 的下标键缺少保留理由注释`).toBe(true)
    }
  })

  it('有稳定业务键的高频词表仍用业务键（下标守卫不得反向蔓延）', () => {
    const src = read('Analysis.tsx')
    expect(src).toContain('rowKey={(row) => row.word}')
    expect(src).toContain("title={() => '高频词")
  })
})
