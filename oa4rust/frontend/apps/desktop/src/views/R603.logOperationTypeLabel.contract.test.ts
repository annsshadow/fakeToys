// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R603：日志查看器「操作」列中文化契约（x_cms_log.operation_type 机器值）。
 * 正向：六个真实取值映射成中文 / 模板「操作」列改走映射函数 / 该列不再直出原始值 /
 *       未登记取值原样返回 / CSV 仍导出原始值 / 「详情」列口径零改动；
 * 边界：空值与纯空白给「—」、大小写不敏感、前后空格、未登记不得被吞成「—」或「其他」；
 * 反证：① 未登记取值被吞成「—」或「其他」 ② 映射变成大小写敏感 ③ 模板仍直出原始值
 *       —— 三条变异体交同一组守卫判定，必须真被判红。
 */
import { readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { LOG_OPERATION_TYPE_LABELS, logOperationTypeText } from '../utils/logOperation'

const here = dirname(fileURLToPath(import.meta.url))
const viewSrc = (): string => readFileSync(resolve(here, 'LogViewerApp.vue'), 'utf8')
const utilSrc = (): string => readFileSync(resolve(here, '../utils/logOperation.ts'), 'utf8')

/** 「操作」列应有的调用形态（未收录原文由函数自身原样返回，模板不再兜底）。 */
const OP_CELL = '<td>{{ logOperationTypeText(item.operation_type) }}</td>'

/** 截模板段，避免样式/脚本区的同名串误伤。 */
function tpl(s: string): string {
  const start = s.indexOf('<template>')
  if (start < 0) throw new Error('LogViewerApp.vue 缺 <template>')
  let depth = 0
  for (let i = start; i < s.length; i += 1) {
    if (s.startsWith('<template', i)) depth += 1
    else if (s.startsWith('</template>', i)) {
      depth -= 1
      if (depth === 0) return s.slice(start + '<template>'.length, i)
    }
  }
  throw new Error('LogViewerApp.vue 的 <template> 未闭合')
}

/** 「操作」列必须走映射函数，且不得再直出原始值；返回违规清单（空 = 通过）。 */
function opColumnViolations(view: string): string[] {
  const body = tpl(view)
  const violations: string[] = []
  if (!body.includes(OP_CELL)) violations.push('「操作」列须调用 logOperationTypeText(item.operation_type)：' + OP_CELL)
  if (/<td>\{\{\s*item\.operation_type(\s*\|\|\s*'—')?\s*\}\}<\/td>/.test(body)) {
    violations.push('「操作」列仍在直出原始 operation_type')
  }
  return violations
}

/** 未登记取值必须原样返回（不得吞成「—」「其他」或空串）；返回违规清单。 */
function unknownKeptViolations(mapper: (value?: string | null) => string): string[] {
  const violations: string[] = []
  for (const raw of ['archive', 'login', 'EXPORT_PENDING']) {
    const got = mapper(raw)
    if (got !== raw) violations.push('未登记取值 ' + raw + ' 被改写成 ' + got)
  }
  return violations
}

/** 大小写不敏感：已登记取值的任意大小写都必须映射成中文；返回违规清单。 */
function caseInsensitiveViolations(mapper: (value?: string | null) => string): string[] {
  const cases: Array<[string, string]> = [
    ['CREATE', '创建'],
    ['Update', '更新'],
    ['DELETE', '删除'],
    ['Publish', '发布'],
    ['PUBLISH_CANCEL', '撤回'],
    ['Review', '审核'],
  ]
  const violations: string[] = []
  for (const [raw, want] of cases) {
    const got = mapper(raw)
    if (got !== want) violations.push(raw + ' 应映射为 ' + want + '，实际 ' + got)
  }
  return violations
}

/** 只取操作类型映射段（本文件的契约范围）。 */
function typeSection(source: string): string {
  const from = source.indexOf('export const LOG_OPERATION_TYPE_LABELS')
  if (from < 0) throw new Error('utils/logOperation.ts 缺 LOG_OPERATION_TYPE_LABELS')
  return source.slice(from)
}

/**
 * 把操作类型映射段装成可执行函数，供变异体真跑：
 * 局部去掉 export / TS 类型标注，源码形状若变会直接抛错（说明契约需同步）。
 */
function loadTypeMapper(section: string): (value?: string | null) => string {
  const body = section
    .replace(/export /g, '')
    .replace(/: Readonly<Record<string, string>>/g, '')
    .replace(/\(operationType\?: string \| null\): string/g, '(operationType)')
  const factory = new Function(body + '\nreturn logOperationTypeText')
  return factory() as (value?: string | null) => string
}

/** 变异体：在真实源码上做定点改写后重新求值，用于反证守卫真的会红。 */
function mutant(rewrite: (section: string) => string): (value?: string | null) => string {
  return loadTypeMapper(rewrite(typeSection(utilSrc())))
}

describe('R603 日志「操作」列中文化', () => {
  it('正向：六个真实机器值都映射成中文，映射表恰好六个取值', () => {
    const expected: Array<[string, string]> = [
      ['create', '创建'],
      ['update', '更新'],
      ['delete', '删除'],
      ['publish', '发布'],
      ['publish_cancel', '撤回'],
      ['review', '审核'],
    ]
    for (const [raw, want] of expected) {
      expect(logOperationTypeText(raw), '操作类型 ' + raw + ' 必须中文化').toBe(want)
      expect(LOG_OPERATION_TYPE_LABELS[raw], '映射表缺 ' + raw).toBe(want)
    }
    expect(Object.keys(LOG_OPERATION_TYPE_LABELS).sort(), '映射表只登记这六个真实取值').toEqual([
      'create',
      'delete',
      'publish',
      'publish_cancel',
      'review',
      'update',
    ])
  })

  it('正向：模板「操作」列走映射函数，且不再直出原始值', () => {
    const body = tpl(viewSrc())
    expect(opColumnViolations(viewSrc()), '「操作」列守卫不得有违规').toEqual([])
    expect(body, '「操作」列须调用映射函数').toContain(OP_CELL)
    expect(body, '「操作」列不得再直出原始值').not.toContain("{{ item.operation_type||'—' }}")
    // 列清单仍可按名取到 operation_type（R23 依赖的同名取值表达式保留）
    expect(body, '模板仍须能按名取到 item.operation_type').toContain('item.operation_type')
    expect(viewSrc(), '脚本须引入映射函数').toContain(
      "import { isLogOperationMapped, logOperationText, logOperationTypeText } from '../utils/logOperation'",
    )
  })

  it('正向：未登记取值原样返回，不吞成「其他」或空串', () => {
    expect(unknownKeptViolations(logOperationTypeText), '未登记取值守卫不得有违规').toEqual([])
    expect(logOperationTypeText('archive')).toBe('archive')
    expect(logOperationTypeText('LOGIN')).toBe('LOGIN')
    expect(logOperationTypeText('archive')).not.toBe('其他')
    expect(logOperationTypeText('archive').length).toBeGreaterThan(0)
  })

  it('正向：CSV 仍导出原始 operation_type，「详情」列口径零改动', () => {
    const source = viewSrc()
    const csv = source.slice(source.indexOf('const CSV_COLUMNS'), source.indexOf('function csvCell'))
    expect(csv, 'CSV 仍须导出原始字段名').toContain("['operation_type', 'operation_type']")
    expect(source, '导出仍是当前筛选结果跨页全部').toContain('filtered.value.map')
    expect(csv, 'CSV 列定义不得改用中文映射值').not.toContain('logOperationTypeText')
    expect(source, 'CSV 表头仍按原始字段名拼接').toContain("CSV_COLUMNS.map(([name]) => name).join(',')")
    expect(source, '「详情」列仍走 logOperationText').toContain('{{ logOperationText(item.operation_detail) }}')
    expect(source, '「详情」列未收录样式判定仍在').toContain('isLogOperationMapped(item.operation_detail)')
    expect(source, '筛选仍按原始 operation_type 匹配').toContain('i.operation_type')
  })

  it('边界：空值与纯空白给「—」，不吞成「其他」也不是空串', () => {
    for (const blank of [undefined, null, '', '   ', '\t\n']) {
      const text = logOperationTypeText(blank)
      expect(text, '空值须展示占位符').toBe('—')
      expect(text, '空值不得吞成「其他」').not.toBe('其他')
      expect(text.length, '空值不得返回空串').toBeGreaterThan(0)
    }
  })

  it('边界：大小写不敏感，已登记取值的任意大小写都映射成中文', () => {
    expect(caseInsensitiveViolations(logOperationTypeText), '大小写守卫不得有违规').toEqual([])
    expect(logOperationTypeText('CREATE')).toBe('创建')
    expect(logOperationTypeText('Publish_Cancel')).toBe('撤回')
    expect(logOperationTypeText('ReViEw')).toBe('审核')
  })

  it('边界：前后空格被裁掉后仍按登记值映射', () => {
    expect(logOperationTypeText('  create  ')).toBe('创建')
    expect(logOperationTypeText('\tdelete\n')).toBe('删除')
  })

  it('边界：映射表与实现都不改写未登记取值的首尾空格以外内容（不误伤）', () => {
    expect(logOperationTypeText('publish-cancel')).toBe('publish-cancel')
    expect(logOperationTypeText('publish_cancel_extra')).toBe('publish_cancel_extra')
    expect(logOperationTypeText('Create')).toBe('创建')
  })

  it('反证①：未登记取值被吞成「—」或「其他」时守卫必红', () => {
    const swallowed = mutant((section) => section.replace('?? raw', "?? '—'"))
    expect(swallowed('archive'), '变异体应把未登记取值吞成占位符').toBe('—')
    expect(unknownKeptViolations(swallowed).length, '吞成「—」必须被判红').toBeGreaterThan(0)

    const toOther = mutant((section) => section.replace('?? raw', "?? '其他'"))
    expect(toOther('archive'), '变异体应把未登记取值吞成「其他」').toBe('其他')
    expect(unknownKeptViolations(toOther).length, '吞成「其他」必须被判红').toBeGreaterThan(0)
  })

  it('反证②：映射改成大小写敏感时守卫必红', () => {
    const sensitive = mutant((section) => section.replace('raw.toLowerCase()', 'raw'))
    expect(sensitive('create'), '小写仍可映射（变异体只丢大小写折叠）').toBe('创建')
    expect(sensitive('CREATE'), '变异体应不再识别大写').toBe('CREATE')
    expect(caseInsensitiveViolations(sensitive).length, '大小写敏感必须被判红').toBeGreaterThan(0)
  })

  it('反证③：模板仍直出原始 operation_type 时守卫必红', () => {
    const rawView = viewSrc().replace(OP_CELL, "<td>{{ item.operation_type||'—' }}</td>")
    expect(rawView, '变异体须真的换掉映射调用').not.toBe(viewSrc())
    const violations = opColumnViolations(rawView)
    expect(violations.length, '直出原始值必须被判红').toBeGreaterThan(0)
    expect(violations.join(' / ')).toContain('直出原始 operation_type')
  })
})
