// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R603：日志查看器「操作」列中文化契约（x_cms_log.operation_type 机器值）。
 * 正向：六个真实取值映射成中文 / 模板「操作」列改走映射函数 / 该列不再直出原始值 /
 *       未登记取值原样返回 / CSV 仍导出原始值 / 「详情」列口径零改动；
 * 边界：空值与纯空白给「—」、大小写不敏感、前后空格、未登记不得被吞成「—」或「其他」。
 * t749：三条内存变异元测试已删除，覆盖者 = 外部注入证明（note §3）；
 *       模板/脚本接线断言改为空白与引号容忍的正则（不可行为化的部分在 note §2 写明理由）。
 */
import { readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { LOG_OPERATION_TYPE_LABELS, logOperationTypeText } from '../utils/logOperation'

const here = dirname(fileURLToPath(import.meta.url))
const viewSrc = (): string => readFileSync(resolve(here, 'LogViewerApp.vue'), 'utf8')

/** 「操作」列应有的调用形态（未收录原文由函数自身原样返回，模板不再兜底）。 */
const OP_CELL_RE = /<td>\s*\{\{\s*logOperationTypeText\(\s*item\.operation_type\s*\)\s*\}\}\s*<\/td>/
/** 「操作」列直出原始值的违规形态（含可选 fallback）。 */
const RAW_CELL_RE = /<td>\s*\{\{\s*item\.operation_type(\s*\|\|\s*'[^']*')?\s*\}\}\s*<\/td>/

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
  if (!OP_CELL_RE.test(body)) violations.push('「操作」列须调用 logOperationTypeText(item.operation_type)：' + OP_CELL_RE)
  if (RAW_CELL_RE.test(body)) violations.push('「操作」列仍在直出原始 operation_type')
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
    expect(body, '「操作」列须调用映射函数').toMatch(OP_CELL_RE)
    expect(body, '「操作」列不得再直出原始值').not.toMatch(RAW_CELL_RE)
    // 列清单仍可按名取到 operation_type（R23 依赖的同名取值表达式保留）
    expect(body, '模板仍须能按名取到 item.operation_type').toContain('item.operation_type')
    expect(
      viewSrc(),
      '脚本须引入映射函数',
    ).toMatch(/import\s*\{[^}]*\blogOperationTypeText\b[^}]*\}\s*from\s*'\.\.\/utils\/logOperation'/)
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
    expect(source, 'CSV 仍须导出原始字段名').toMatch(/\[\s*'operation_type'\s*,\s*'operation_type'\s*\]/)
    expect(source, '导出仍是当前筛选结果跨页全部').toMatch(/filtered\.value\.map/)
    expect(source, 'CSV 列定义不得改用中文映射值').not.toMatch(/CSV_COLUMNS[\s\S]*?logOperationTypeText/)
    expect(source, 'CSV 表头仍按原始字段名拼接').toMatch(
      /CSV_COLUMNS\s*\.map\(\s*\(\s*\[name\]\s*\)\s*=>\s*name\s*\)\s*\.join\(\s*','\s*\)/,
    )
    expect(source, '「详情」列仍走 logOperationText').toMatch(
      /\{\{\s*logOperationText\(\s*item\.operation_detail\s*\)\s*\}\}/,
    )
    expect(source, '「详情」列未收录样式判定仍在').toMatch(/isLogOperationMapped\(\s*item\.operation_detail\s*\)/)
    expect(source, '筛选仍按原始 operation_type 匹配').toMatch(/i\.operation_type/)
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
})
