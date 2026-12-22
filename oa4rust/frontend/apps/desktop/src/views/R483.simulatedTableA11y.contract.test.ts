// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R483 考勤模拟表格 ARIA 语义补齐契约：
 * div.pt/span.th + div.tr + span.td 模拟表格必须补齐 table/row/columnheader/cell
 * 语义角色，且业务模板/样式/data-testid 零改。真父版必 RED、修复版必 GREEN。
 *
 * t722：保留源码断言（真挂载 AttendanceApp 是 9000+ 行、数十条查询的页面，
 * 需要整套 sdk/vue-query/router/session harness），但把精确字符串改成
 * **格式无关**判据：属性顺序无关、空白/引号容忍。内置 mutate 反证由外部注入证明取代。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const source = readFileSync(resolve(import.meta.dirname, 'AttendanceApp.vue'), 'utf8')

/** 取表头行片段（首个 class="pt" 的 div 到其 </div>） */
function headerLine(src: string): string {
  const at = src.indexOf('class="pt"')
  if (at < 0) return ''
  const start = src.lastIndexOf('<div', at)
  const end = src.indexOf('</div>', at)
  return src.slice(start, end + 6)
}

/** 取数据行模板片段（v-for records 的 div.tr 到其 </div>） */
function dataRow(src: string): string {
  const at = src.indexOf('v-for="r in records"')
  if (at < 0) return ''
  const start = src.lastIndexOf('<div', at)
  const cellAt = src.indexOf('class="td rec-act"', at)
  const end = src.indexOf('</div>', cellAt)
  return src.slice(start, end + 6)
}

/** 从一段 HTML 里取第一个指定标签（属性顺序无关）。 */
function firstTag(fragment: string, tag: string): string {
  return fragment.match(new RegExp(`<${tag}\\b[^>]*>`))?.[0] ?? ''
}

describe('R483 考勤模拟表格 ARIA 语义补齐契约', () => {
  const header = headerLine(source)
  const row = dataRow(source)

  it('表头 div.pt 行容器带 role=row 且 6 个 span.th 带 role=columnheader', () => {
    expect(header, '必须找到表头行').not.toBe('')
    const headTag = firstTag(header, 'div')
    expect(headTag, '行容器必须 role=row').toContain('role="row"')
    const ths = header.match(/<span[^>]*class="th"[^>]*>/g) || []
    expect(ths.length, '表头列数必须为 6').toBe(6)
    for (const th of ths) expect(th).toContain('role="columnheader"')
  })

  it('表格 wrapper（考勤记录 section）带 role=table', () => {
    const section = source.match(/<section[^>]*class="modern-section o2-card content-panel"[^>]*>/)?.[0] ?? ''
    expect(section, '必须找到考勤记录 section').not.toBe('')
    expect(section, 'section 必须 role=table').toContain('role="table"')
  })

  it('数据行 div.tr（v-for records）带 role=row', () => {
    expect(row, '必须找到数据行').not.toBe('')
    expect(firstTag(row, 'div'), '数据行必须 role=row').toContain('role="row"')
  })

  it('7 个 span.td 单元格均带 role=cell', () => {
    const tds = row.match(/<span[^>]*class="td[^"]*"[^>]*>/g) || []
    expect(tds.length, '单元格数必须为 7').toBe(7)
    for (const td of tds) expect(td).toContain('role="cell"')
  })

  it('业务零改守卫：class/data-testid/v-for/@click/动态 class/display:grid 保留', () => {
    // 格式无关：引号、空白可变；CSS 规则按令牌序列匹配。
    for (const needle of [
      /data-testid=["']attendance-stats["']/,
      /data-testid=["']attendance-empty-cta["']/,
      /v-for=["']r in records["']/,
      /:class=["']\{\s*late:\s*r\.isLate\s*\}["']/,
      /@click=["']detailInfo\(r\)["']/,
      /@click=["']analyseOne\(r\)["']/,
      /@click=["']archiveOne\(r\)["']/,
      /@click=["']deleteDetail\(r\)["']/,
      /\.tr\s*\{\s*display:\s*grid;\s*grid-template-columns:\s*80px\s+80px\s+90px\s+90px\s+60px\s+70px\s+1fr/,
    ]) {
      expect(source, '缺少 ' + needle).toMatch(needle)
    }
  })
})
