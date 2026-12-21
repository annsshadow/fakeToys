// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * toCsv：桌面端 CSV 导出点的共享序列化 —— RFC 4180 转义、可选 BOM、公式注入防护。
 * 覆盖导出实参里真实出现过的字符：逗号、引号、换行、中文、空值、公式前缀、前导零。
 */
import { describe, expect, it } from 'vitest'
import { parseCsv, toCsv } from './csv'

describe('toCsv 共享导出序列化', () => {
  it('逗号/双引号/换行字段按 RFC 4180 转义', () => {
    expect(toCsv([['a,b', 'c"d', 'e\nf', 'g\r\nh']])).toBe('"a,b","c""d","e\nf","g\r\nh"')
  })

  it('中文与空值：undefined/null 变空串，0/false 保留', () => {
    expect(toCsv([['中文', null, undefined, 0, false]])).toBe('中文,,,0,false')
  })

  it('公式注入：= + - @（含前导空白/制表符/回车）前置单引号', () => {
    expect(toCsv([['=1+1']])).toBe("'=1+1")
    expect(toCsv([['+SUM(A1)']])).toBe("'+SUM(A1)")
    expect(toCsv([['-2+3']])).toBe("'-2+3")
    expect(toCsv([['@cmd']])).toBe("'@cmd")
    expect(toCsv([['\t=cmd']])).toBe("'\t=cmd")
    expect(toCsv([['\r=cmd']])).toBe('"\'\r=cmd"')
  })

  it('前导零与长数字原样输出（Excel 误解析是残余风险，不擅改单元格内容）', () => {
    expect(toCsv([['00123', '12345678901234567890']])).toBe('00123,12345678901234567890')
  })

  it('BOM 可选：默认无，bom:true 时前缀 \\uFEFF', () => {
    expect(toCsv([['中文']])).toBe('中文')
    expect(toCsv([['中文']], { bom: true })).toBe('\uFEFF中文')
  })

  it('行尾统一 LF 且可被 parseCsv 无损往返', () => {
    const rows = [
      ['姓名', '备注'],
      ['张三', '含,逗号'],
      ['李四', '含"引号"\n换行'],
      ['', ' '],
    ]
    const parsed = parseCsv(toCsv(rows))
    expect(parsed.headers).toEqual(rows[0])
    expect(parsed.rows).toEqual(rows.slice(1))
    expect(toCsv(rows)).not.toContain('\r\n')
  })

  it('quoteAll 选项保留 buildCsv 的全引号方言', () => {
    expect(toCsv([['h1', 'h2'], ['a"b', 'c,d']], { quoteAll: true })).toBe('"h1","h2"\n"a""b","c,d"')
  })
})
