// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const here = dirname(fileURLToPath(import.meta.url))
const src = (): string => readFileSync(resolve(here, 'LogViewerApp.vue'), 'utf8')

function tpl(s: string): string {
  const start = s.indexOf('<template>')
  let depth = 0
  for (let i = start; i < s.length; i++) {
    if (s.startsWith('<template', i) && !s.startsWith('</template', i)) depth++
    if (s.startsWith('</template>', i)) {
      depth--
      if (depth === 0) return s.slice(start, i + '</template>'.length)
    }
  }
  return s.slice(start)
}

function between(text: string, from: string, to: string): string {
  const a = text.indexOf(from)
  const b = text.indexOf(to, a + from.length)
  if (a < 0 || b < 0) return ''
  return text.slice(a, b)
}

function openTagNear(html: string, labelIndex: number): string {
  const open = html.lastIndexOf('<section', labelIndex)
  const end = html.indexOf('>', labelIndex)
  return open < 0 || end < 0 ? '' : html.slice(open, end + 1)
}

describe('R23 日志查看器语义分区 IA（页面标题与刷新 → 日志筛选 → 日志结果）', () => {
  it('三个 role=region + aria-label 分区按任务顺序出现且开标签完整', () => {
    const html = tpl(src())
    const a = html.indexOf('aria-label="页面标题与刷新"')
    const b = html.indexOf('aria-label="日志筛选"')
    const c = html.indexOf('aria-label="日志结果"')
    expect(a, '标题刷新分区缺失').toBeGreaterThan(-1)
    expect(b, '日志筛选分区缺失').toBeGreaterThan(a)
    expect(c, '日志结果分区缺失').toBeGreaterThan(b)
    for (const [name, at] of [['页面标题与刷新', a], ['日志筛选', b], ['日志结果', c]] as const) {
      const tag = openTagNear(html, at)
      expect(tag, name + ' section 开标签缺失').not.toBe('')
      expect(tag, name + ' 缺 role=region').toContain('role="region"')
      expect(tag, name + ' 缺 aria-label').toContain('aria-label="' + name + '"')
    }
  })

  it('标题刷新分区真消费：刷新 @click=loadData + 渐变标题锚点 + 根容器守卫锚点', () => {
    const html = tpl(src())
    const block = between(html, 'aria-label="页面标题与刷新"', 'aria-label="日志筛选"')
    expect(block).toContain('@click="loadData"')
    expect(block).toContain('o2-brand')
    expect(block).toContain('b5-title')
    expect(html).toContain('class="crud-view page-shell" data-testid="log-viewer-page"')
  })

  it('日志筛选分区真消费：搜索框 v-model=search 在分区内（非死控件）', () => {
    const html = tpl(src())
    const block = between(html, 'aria-label="日志筛选"', 'aria-label="日志结果"')
    expect(block).toContain('v-model="search"')
    expect(block).toContain('search-input')
  })

  it('日志结果分区四态互斥链同分区且相邻，六列按名取值禁位置拆分', () => {
    const html = tpl(src())
    const result = html.slice(html.indexOf('aria-label="日志结果"'))
    const lines = result.split('\n')
    const idxLoading = lines.findIndex((l) => l.includes('v-if="loading"'))
    expect(idxLoading, '缺 loading 态').toBeGreaterThan(-1)
    expect(lines[idxLoading + 1], 'error 态未紧随 loading').toContain('v-else-if="items.length === 0 && loadError"')
    expect(lines[idxLoading + 2], 'empty 态未紧随 error').toContain('v-else-if="items.length === 0"')
    expect(lines[idxLoading + 3], '筛选后空态未紧随 empty').toContain('v-else-if="filtered.length === 0"')
    expect(lines[idxLoading + 4], 'table 态未紧随筛选后空态').toContain('v-else class="data-table"')
    expect(result).toContain('@retry="reload"')
    for (const col of ['item.create_time', 'item.app_id', 'item.operation_type', 'item.operation_level', 'item.person_id', 'item.ip_address', 'item.operation_detail']) {
      expect(result, '列缺失 ' + col).toContain(col)
    }
    expect(result).not.toContain('item[0]')
    expect(result).not.toContain('item[1]')
    expect(result).not.toContain('parts[0]')
    expect(result).not.toContain('parts[1]')
  })

  it('script 关键逻辑与 style B5 令牌段逐字保留', () => {
    const s = src()
    for (const anchor of [
      "import { api } from '@oa4rust/sdk'",
      "const listEp = '/log/list'",
      "const search = ref('')",
      'const { loadError, reload } = useListError({',
      'const filtered = computed(() =>',
      'function loadData() {',
      '  reload()',
      'var(--surface)',
      'var(--brand)',
      '.crud-view{display:flex;flex-direction:column;gap:16px;height:100%}',
      '.mono{font-family:',
    ]) {
      expect(s, '锚点丢失: ' + anchor).toContain(anchor)
    }
  })

  it('守卫锚点保留：page-shell/crud-view/o2-brand/data-testid 齐全（B5 与 R447 语义零回归）', () => {
    const html = tpl(src())
    expect(html).toContain('page-shell')
    expect(html).toContain('crud-view')
    expect(html).toContain('o2-brand')
    expect(html).toContain('data-testid="log-viewer-page"')
    expect(html).not.toContain('/api/')
  })
})
