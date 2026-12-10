// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// t156 / R555：审核页默认只列待审（draft/空），提供状态筛选，状态标签走 statusLabel，空态随筛选变化。
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { statusLabel } from '../../services/statusLabels'

const review = readFileSync(resolve(import.meta.dirname, 'review.vue'), 'utf8')

/** 从 review.vue 取出真实函数体（契约锁的是页面代码本身，不是复制品）。 */
function bodyOf(src: string, signature: string): string {
  const start = src.indexOf(signature)
  if (start < 0) throw new Error('missing function: ' + signature)
  const open = src.indexOf('{', start + signature.length)
  let depth = 0
  for (let i = open; i < src.length; i++) {
    if (src[i] === '{') depth++
    else if (src[i] === '}' && --depth === 0) return src.slice(open + 1, i)
  }
  throw new Error('unterminated function: ' + signature)
}

function reviewMatchesOf(source: string): (status: string, filter: string) => boolean {
  const body = bodyOf(source, 'function reviewMatches(')
  return new Function('status', 'filter', body) as (status: string, filter: string) => boolean
}

function emptyTextOf(source: string): (keywordText: string, label: string) => string {
  const body = bodyOf(source, 'function emptyTextFor(')
  return new Function('keywordText', 'label', body) as (keywordText: string, label: string) => string
}

function titleOf(source: string): (row: Record<string, unknown>) => string {
  const body = bodyOf(source, 'function titleOf(')
  return new Function('row', body) as (row: Record<string, unknown>) => string
}

function defaultFilter(source: string): string {
  const match = /const statusFilter = ref<ReviewFilter>\('([a-z]+)'\)/.exec(source)
  if (!match) throw new Error('review.vue 缺少 statusFilter 默认值声明')
  return match[1]
}

function statusRowsExpression(source: string): string {
  const match = /const statusRows = computed\(\(\) => (.*)\)$/m.exec(source)
  if (!match) throw new Error('review.vue 缺少 statusRows')
  return match[1]
}

const EMPTY_RETURN = "return keywordText.trim() ? '没有匹配的文档' : \`「${label}」筛选下暂无文档\`"

describe('H5 内容审核页状态筛选（R555）', () => {
  it('① 默认筛选是「待审」，五个筛选项齐全且顺序与桌面一致', () => {
    expect(defaultFilter(review)).toBe('draft')
    const order = ["{ key: 'draft', label: '待审' }", "{ key: 'pending', label: '审核中' }", "{ key: 'published', label: '已发布' }", "{ key: 'canceled', label: '已退回' }", "{ key: 'all', label: '全部' }"]
    let last = -1
    for (const entry of order) {
      const at = review.indexOf(entry)
      expect(at, entry).toBeGreaterThan(last)
      last = at
    }
  })

  it('② 待审 = draft 或空串；published/pending/canceled 只在对应筛选下出现', () => {
    const matches = reviewMatchesOf(review)
    expect(matches('draft', 'draft')).toBe(true)
    expect(matches('', 'draft')).toBe(true)
    for (const other of ['published', 'pending', 'canceled']) expect(matches(other, 'draft')).toBe(false)
    expect(matches('published', 'published')).toBe(true)
    expect(matches('pending', 'pending')).toBe(true)
    expect(matches('canceled', 'canceled')).toBe(true)
    expect(matches('published', 'pending')).toBe(false)
    for (const any of ['draft', '', 'published', 'pending', 'canceled', 'weird']) expect(matches(any, 'all')).toBe(true)
  })

  it('③ 列表与计数用同一个谓词，切换筛选后两者同步', () => {
    expect(statusRowsExpression(review)).toContain('matchesFilter(row)')
    expect(review).toContain('rows.value.filter((row) => reviewMatches(statusOf(row), key))')
    expect(review).toContain('countOf(f.key)')
    expect(review).toContain('@tap="switchFilter(f.key)"')
    expect(review).toContain('@keydown.space.prevent="switchFilter(f.key)"')
    expect(review).toContain(':aria-selected="statusFilter === f.key"')
  })

  it('④ 每行状态标签走 statusLabel 显示真实状态，不再恒定「待审」', () => {
    expect(review).toContain('statusLabel(status)')
    expect(review).toContain('{{ statusTextOf(r) }}')
    expect(review).not.toContain('>待审</text>')
    expect(statusLabel('published')).toBe('已发布')
    expect(statusLabel('draft')).toBe('草稿')
    expect(statusLabel('canceled')).toBe('已取消')
  })

  it('⑤ 空态文案随筛选变化，标题为空的行有明确占位', () => {
    const emptyText = emptyTextOf(review)
    expect(emptyText('', '已发布')).toBe('「已发布」筛选下暂无文档')
    expect(emptyText('  ', '全部')).toBe('「全部」筛选下暂无文档')
    expect(emptyText('abc', '已发布')).toBe('没有匹配的文档')
    expect(review).toContain('{{ emptyFilterText }}')
    const title = titleOf(review)
    expect(title({ title: '' })).toBe('未命名文档')
    expect(title({ title: '   ' })).toBe('未命名文档')
    expect(title({})).toBe('未命名文档')
    expect(title({ title: '真实标题' })).toBe('真实标题')
  })

  it('⑥ 既有无障碍结构与 R552 依赖的锚点保持原样', () => {
    expect(review).toContain('aria-label="搜索待审文档"')
    expect(review).toContain('<view v-else class="o2-list" role="region" aria-label="待审文档列表">')
    expect(review).toContain('class="o2-detail-sheet" role="region" aria-label="审核详情"')
    expect(review).toContain(
      'role="button" tabindex="0" :aria-label="\'查看\' + titleOf(r) + \'详情\'" @tap="openDetail(r)" @keydown.enter="openDetail(r)" @keydown.space.prevent="openDetail(r)"',
    )
    expect(review).toContain('v-else-if="error"')
    expect(review).toContain('v-else-if="!rows.length"')
  })

  it('反证① 默认筛选改成「全部」：默认待审断言必须失守', () => {
    const mutated = review.replace("ref<ReviewFilter>('draft')", "ref<ReviewFilter>('all')")
    expect(mutated).not.toBe(review)
    expect(defaultFilter(mutated)).toBe('all')
    expect(defaultFilter(mutated)).not.toBe('draft')
  })

  it('反证② 列表不再过滤：statusRows 直接返回 rows', () => {
    const mutated = review.replace('rows.value.filter((row) => matchesFilter(row))', 'rows.value')
    expect(mutated).not.toBe(review)
    expect(statusRowsExpression(mutated)).toBe('rows.value')
    expect(statusRowsExpression(mutated)).not.toContain('matchesFilter')
  })

  it('反证③ 空态文案写死：按筛选变化的运行时结果必须失守', () => {
    const mutated = review.replace(EMPTY_RETURN, "return '暂无待审文档'")
    expect(mutated).not.toBe(review)
    expect(emptyTextOf(mutated)('', '已发布')).toBe('暂无待审文档')
    expect(emptyTextOf(mutated)('', '已发布')).not.toBe('「已发布」筛选下暂无文档')
  })
})
