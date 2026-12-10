// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { formatDateTime } from '@/utils/datetime'

/**
 * R605：H5 通讯录「单位」「群组」页签的行副标题。
 * 单位行必须用后端真实 level 拼中文层级，群组行必须用真实 createTime 经统一时间格式化；
 * 字段缺失回落「—」，绝不把裸 UUID 当副标题（人员页签的 subOf 口径不受影响）。
 */
describe('R605 H5 通讯录单位/群组行副标题', () => {
  const source = readFileSync(resolve(import.meta.dirname, 'contacts.vue'), 'utf8')

  const rowBlockOf = (src: string): string => {
    const start = src.indexOf("v-for=\"(o, i) in mode === 'unit' ? units : groups\"")
    const end = start < 0 ? -1 : src.indexOf('\n          </view>', start)
    return start < 0 || end < 0 ? '' : src.slice(start, end)
  }
  const fnOf = (src: string, name: string): string => {
    const start = src.indexOf(`function ${name}(`)
    const end = start < 0 ? -1 : src.indexOf('\n}', start)
    return start < 0 || end < 0 ? '' : src.slice(start, end + 2)
  }
  const stripTs = (code: string): string =>
    code.replace(/: Record<string, unknown>/g, '').replace(/\): string \{/g, ') {')
  const runnerOf = (src: string, name: string): ((row: Record<string, unknown>) => string) => {
    const code = stripTs(fnOf(src, name))
    const factory = new Function('formatDateTime', `${code}\nreturn ${name}`) as (
      fmt: (value?: string) => string,
    ) => (row: Record<string, unknown>) => string
    return factory(formatDateTime)
  }

  const rowBlock = rowBlockOf(source)
  const unitSrc = fnOf(source, 'unitLevelText')
  const groupSrc = fnOf(source, 'groupCreatedText')
  const unitText = runnerOf(source, 'unitLevelText')
  const groupText = runnerOf(source, 'groupCreatedText')

  const subtitleOk = (block: string): boolean =>
    block.includes("mode === 'unit' ? unitLevelText(o) : groupCreatedText(o)") &&
    !block.includes('String(o.id)')
  const unitOk = (code: string): boolean =>
    code.includes('row.level') && code.includes("'顶级单位'") && code.includes('第 ${level} 级单位')
  const groupOk = (code: string): boolean =>
    code.includes('row.createTime') && code.includes('formatDateTime(text)')

  it('① 单位/群组行副标题不再直出裸 id，改走 level / createTime 两个助手', () => {
    expect(rowBlock).not.toBe('')
    expect(rowBlock).not.toMatch(/String\(o\.id\)/)
    expect(subtitleOk(rowBlock)).toBe(true)
  })

  it('② 单位行按后端真实 level 拼中文层级（0 为顶级）', () => {
    expect(unitOk(unitSrc)).toBe(true)
    expect(unitText({ level: 0 })).toBe('顶级单位')
    expect(unitText({ level: 2 })).toBe('第 2 级单位')
    expect(unitText({ level: '3' })).toBe('第 3 级单位')
  })

  it('③ 群组行用真实 createTime 经统一时间格式化到分钟', () => {
    expect(source).toContain("import { formatDateTime } from '@/utils/datetime'")
    expect(groupOk(groupSrc)).toBe(true)
    expect(groupText({ createTime: '2026-12-10 17:03:14.702288' })).toBe('2026-12-10 17:03')
  })

  it('④ 字段缺失回落「—」，绝不回落到 id', () => {
    const uuid = '292b4323-66ff-47df-8605-649a000fc4ce'
    expect(unitText({ id: uuid })).toBe('—')
    expect(unitText({})).toBe('—')
    expect(groupText({ id: uuid })).toBe('—')
    expect(groupText({})).toBe('—')
  })

  it('⑤ 人员页签副标题、单位「查看人员」入口与群组不可点保持原样', () => {
    expect(source).toContain("{{ subOf(row) || '—' }}")
    expect(rowBlock).toContain("'查看 ' + orgNameOf(o) + ' 人员'")
    expect(rowBlock).toContain('@tap="mode === \'unit\' ? openUnit(o) : undefined"')
    expect(rowBlock).toContain('<text v-if="mode === \'unit\'" class="o2-cta-link">查看人员</text>')
  })

  it('反证①：副标题改回 String(o.id) 时 subtitleOk 判否', () => {
    const mutated = rowBlock.replace(
      "mode === 'unit' ? unitLevelText(o) : groupCreatedText(o)",
      "o.id ? String(o.id) : '—'",
    )
    expect(mutated).not.toBe(rowBlock)
    expect(subtitleOk(mutated)).toBe(false)
  })

  it('反证②：单位行恒「—」时层级断言判否', () => {
    const mutated = unitSrc.replace("if (level === 0) return '顶级单位'", "if (level === 0) return '—'")
    expect(mutated).not.toBe(unitSrc)
    expect(runnerOf(source.replace(unitSrc, mutated), 'unitLevelText')({ level: 0 })).not.toBe('顶级单位')
  })

  it('反证③：群组行改回 id 时 groupOk 判否且运行结果不再是时间', () => {
    const mutated = groupSrc.replace(/return formatDateTime\(text\) \|\| '—'/, 'return String(row.id)')
    expect(mutated).not.toBe(groupSrc)
    expect(groupOk(mutated)).toBe(false)
    expect(
      runnerOf(source.replace(groupSrc, mutated), 'groupCreatedText')({
        id: 'efcf7c58',
        createTime: '2026-12-10 17:03:14',
      }),
    ).toBe('efcf7c58')
  })
})
