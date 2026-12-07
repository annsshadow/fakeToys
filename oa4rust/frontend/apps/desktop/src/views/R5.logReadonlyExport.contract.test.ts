// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R5（t21）日志只读导出契约：筛选/分页/CSV 在 R23 三段结构内新增，零写端点，CSV 真字段真名。
 */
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

describe('R5 日志只读导出：筛选/分页/CSV 三段内增强 + 零写端点', () => {
  it('时间范围与级别筛选控件都在「日志筛选」分区内', () => {
    const html = tpl(src())
    const block = between(html, 'aria-label="日志筛选"', 'aria-label="日志结果"')
    for (const anchor of ['v-model="dateFrom"', 'v-model="dateTo"', 'v-model="levelFilter"']) {
      expect(block, '筛选控件须在日志筛选分区内: ' + anchor).toContain(anchor)
    }
  })

  it('导出 CSV 按钮在日志筛选分区内，且为纯前端只读导出', () => {
    const html = tpl(src())
    const block = between(html, 'aria-label="日志筛选"', 'aria-label="日志结果"')
    expect(block, '导出按钮须在日志筛选分区内').toContain('@click="exportCsv"')
    const s = src()
    expect(s, 'CSV 用 Blob 纯前端生成').toContain('new Blob(')
    expect(s, 'CSV 用 URL.createObjectURL 下载').toContain('URL.createObjectURL(')
    expect(s, '导出为只读：数据来自 filtered').toContain('filtered.value.map')
  })

  it('零写端点：日志页只用 api.get，禁止 post/put/delete', () => {
    const s = src()
    expect(s, '禁止 api.post').not.toMatch(/api\.post\s*\(/)
    expect(s, '禁止 api.put').not.toMatch(/api\.put\s*\(/)
    expect(s, '禁止 api.delete').not.toMatch(/api\.delete\s*\(/)
    expect(s, '保留唯一读端点').toContain('api.get(listEp)')
  })

  it('CSV 表头用 x_cms_log 真字段真名', () => {
    const s = src()
    for (const col of ['id', 'app_id', 'operation_type', 'operation_level', 'operation_detail', 'person_id', 'ip_address', 'create_time']) {
      expect(s, 'CSV 须含真字段: ' + col).toContain("['" + col + "', '" + col + "']")
    }
    for (const fake of ['title', 'processName', 'applicationName', 'createTime']) {
      expect(s, 'CSV 禁塞端点外字段: ' + fake).not.toContain("['" + fake + "', '" + fake + "']")
    }
  })

  it('前端分页控件在日志结果分区内', () => {
    const html = tpl(src())
    const result = html.slice(html.indexOf('aria-label="日志结果"'))
    expect(result, '分页控件须在日志结果分区内').toContain('aria-label="日志分页"')
    expect(result, '列表改分页渲染').toContain('v-for="item in paged"')
  })
})
