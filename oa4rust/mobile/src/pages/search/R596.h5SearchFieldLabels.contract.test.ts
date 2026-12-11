// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * R596：H5 搜索详情区字段键名中文化契约。
 * FIELD_LABELS 是唯一映射源；未登记键必须原样返回，值不改写，mobile/email 仍被过滤。
 * 三条反证对真实源文件变异后断言判红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const src = readFileSync(resolve(import.meta.dirname, 'search.vue'), 'utf8')
const lines = src.split('\n')
const tpl = src.slice(src.indexOf('<template>'), src.indexOf('</template>'))
const Fn = Object.getPrototypeOf(function () {}).constructor

const REQUIRED_LABELS = ['id', 'name', 'title', 'category', 'categoryName', 'status', '_from', 'unitName']

function bodyOf(source: string, signature: string): string {
  const start = source.indexOf(signature)
  if (start < 0) throw new Error('未找到函数: ' + signature)
  const open = source.indexOf('{', start)
  let depth = 0
  for (let i = open; i < source.length; i++) {
    if (source[i] === '{') depth++
    else if (source[i] === '}') {
      depth--
      if (depth === 0) return source.slice(open + 1, i)
    }
  }
  throw new Error('花括号未配对: ' + signature)
}

function objectLiteralAfter(source: string, anchor: string): string {
  const at = source.indexOf(anchor)
  if (at < 0) throw new Error('未找到锚点: ' + anchor)
  const open = source.indexOf('{', at)
  let depth = 0
  for (let i = open; i < source.length; i++) {
    if (source[i] === '{') depth++
    else if (source[i] === '}') {
      depth--
      if (depth === 0) return source.slice(open, i + 1)
    }
  }
  throw new Error('对象字面量未闭合: ' + anchor)
}

function labelsOf(source: string): Record<string, string> {
  return new Fn('return (' + objectLiteralAfter(source, 'const FIELD_LABELS') + ')')() as Record<string, string>
}

function fieldLabelOf(source: string): (key: string) => string {
  const labels = labelsOf(source)
  const body = bodyOf(source, 'function fieldLabel(key: string)')
  const raw = new Fn('FIELD_LABELS', 'key', body) as (l: Record<string, string>, k: string) => string
  return (key: string) => raw(labels, key)
}

function detailEntriesOf(source: string): (r: Record<string, unknown>) => Array<[string, unknown]> {
  const body = bodyOf(source, 'function detailEntries(r: Row)')
  return new Fn('r', body) as (r: Record<string, unknown>) => Array<[string, unknown]>
}

const globalDetailLine = lines.find((line) => line.includes('v-for="(val, key) in r"')) ?? ''
const domainDetailLine = lines.find((line) => line.includes('v-for="entry in detailEntries(r)"')) ?? ''

function templateUsesFieldLabel(template: string): boolean {
  return (
    template.includes('{{ fieldLabel(key) }}') &&
    template.includes('{{ fieldLabel(entry[0]) }}') &&
    !template.includes('{{ key }}') &&
    !template.includes('{{ entry[0] }}')
  )
}

describe('R596 H5 搜索详情区字段键名中文化', () => {
  it('正向一：FIELD_LABELS 覆盖 8 个必需键且都是非空中文标签', () => {
    const labels = labelsOf(src)
    for (const key of REQUIRED_LABELS) {
      expect(labels[key], key).toBeTruthy()
      expect(labels[key], key).not.toBe(key)
    }
  })

  it('正向二：fieldLabel 真执行，已登记键返回中文标签', () => {
    const label = fieldLabelOf(src)
    expect(label('id')).toBe('标识')
    expect(label('categoryName')).toBe('栏目')
    expect(label('status')).toBe('状态')
    expect(label('_from')).toBe('来源')
  })

  it('正向三：两处详情区键名都走 fieldLabel，值仍原样展示', () => {
    expect(globalDetailLine).toContain('v-for="(val, key) in r"')
    expect(globalDetailLine).toContain('{{ fieldLabel(key) }}')
    expect(globalDetailLine).toContain('{{ val }}')
    expect(domainDetailLine).toContain('v-for="entry in detailEntries(r)"')
    expect(domainDetailLine).toContain('{{ fieldLabel(entry[0]) }}')
    expect(domainDetailLine).toContain('{{ entry[1] }}')
  })

  it('正向四：detailEntries 仍过滤 mobile/email，其余字段保留', () => {
    const entries = detailEntriesOf(src)
    const keys = entries({ id: 'p1', name: '张三', mobile: '13800000000', email: 'a@b.com', category: '人员' }).map(
      (entry) => entry[0],
    )
    expect(keys).toEqual(['id', 'name', 'category'])
  })

  it('正向五：三行 keydown、role/tabindex/aria-label 与展开条件零改动', () => {
    expect(lines.filter((line) => line.includes('@keydown')).length).toBe(3)
    const card = lines.find((line) => line.includes('class="card"')) ?? ''
    expect(card).toContain('role="button"')
    expect(card).toContain('tabindex="0"')
    expect(card).toContain(':aria-label=')
    expect(tpl).toContain("r._from === '全局' && expandedRow === r")
    expect(tpl).toContain("r._from !== '全局' && expandedRow === r")
  })

  it('边界一：未登记键原样返回', () => {
    expect(fieldLabelOf(src)('idCardNo')).toBe('idCardNo')
  })

  it('边界二：空字符串键原样返回空串', () => {
    expect(fieldLabelOf(src)('')).toBe('')
  })

  it('边界三：大小写不同不误配', () => {
    const label = fieldLabelOf(src)
    expect(label('ID')).toBe('ID')
    expect(label('Status')).toBe('Status')
    expect(label('_FROM')).toBe('_FROM')
  })

  it('反证一：模板改回裸 {{ key }} 后判据失守', () => {
    const mutated = tpl.replace('{{ fieldLabel(key) }}', '{{ key }}')
    expect(mutated).not.toBe(tpl)
    expect(templateUsesFieldLabel(tpl)).toBe(true)
    expect(templateUsesFieldLabel(mutated)).toBe(false)
  })

  it('反证二：fieldLabel 回落空串后未登记键被吞掉', () => {
    const body = bodyOf(src, 'function fieldLabel(key: string)')
    const mutated = body.replace('?? key', "?? ''")
    expect(mutated).not.toBe(body)
    const raw = new Fn('FIELD_LABELS', 'key', mutated) as (l: Record<string, string>, k: string) => string
    expect(raw(labelsOf(src), 'unknownField')).toBe('')
  })

  it('反证三：detailEntries 去掉 PII 过滤后 mobile/email 泄漏', () => {
    const body = bodyOf(src, 'function detailEntries(r: Row)')
    const mutated = body.replace('.filter(([key]) => !/^(?:mobile|email)$/i.test(key))', '')
    expect(mutated).not.toBe(body)
    const fn = new Fn('r', mutated) as (r: Record<string, unknown>) => Array<[string, unknown]>
    const keys = fn({ mobile: '13800000000', email: 'a@b.com' }).map((entry) => entry[0])
    expect(keys).toEqual(['mobile', 'email'])
  })
})
