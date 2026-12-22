// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R232 图表文字替代契约（WCAG 1.1.1 Non-text Content）。
 *
 * EChartsView 用 CanvasRenderer 把统计图绘制到 <canvas>，生成的像素对读屏器
 * 完全不可见，且容器没有任何 role / 可访问名称 / 等价文本。查询分析页
 * QueryManagerDeep 的「执行分析」非表格结果只有这一条渲染路径，视障用户
 * 无法得到任何图表信息。本契约要求：图表容器暴露 role=img + 可访问名称，
 * 并附带一张视觉隐藏但语义完整的等价数据表；描述由纯函数生成，可单测验证。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'
import { describeChart } from './chartA11y'

const source = readFileSync(resolve(import.meta.dirname, '../components/EChartsView.vue'), 'utf8')

const DATA = [{ 月份: '1月', 销售额: 120 }]
const COLUMNS = ['月份', '销售额']

vi.mock('echarts/core', () => ({
  use: () => {},
  init: () => ({ setOption: () => {}, resize: () => {}, dispose: () => {} }),
}))
vi.mock('echarts/charts', () => ({ BarChart: {}, LineChart: {}, PieChart: {} }))
vi.mock('echarts/components', () => ({ GridComponent: {}, TooltipComponent: {} }))
vi.mock('echarts/renderers', () => ({ CanvasRenderer: {} }))

async function mountChart() {
  const { default: EChartsView } = await import('../components/EChartsView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(EChartsView, {
    data: DATA,
    columns: COLUMNS,
    chartType: 'bar',
    dimension: '月份',
    metric: '销售额',
  })
  app.mount(host)
  await nextTick()
  return {
    host,
    unmount: () => {
      app.unmount()
      host.remove()
    },
  }
}

describe('describeChart 纯函数（图表可访问名称）', () => {
  const rows = [
    { 月份: '1月', 销售额: 120 },
    { 月份: '2月', 销售额: 260 },
    { 月份: '3月', 销售额: 180 },
  ]

  it('声明图表类型、维度与指标', () => {
    const text = describeChart(rows, ['月份', '销售额'], 'bar', '月份', '销售额')
    expect(text).toContain('柱状图')
    expect(text).toContain('月份')
    expect(text).toContain('销售额')
  })

  it('包含实际数据点，而非仅有标题', () => {
    const text = describeChart(rows, ['月份', '销售额'], 'bar', '月份', '销售额')
    expect(text).toContain('1月')
    expect(text).toContain('120')
    expect(text).toContain('2月')
    expect(text).toContain('260')
  })

  it('数据较多时给出总数并限制样例长度（避免冗长播报）', () => {
    const many = Array.from({ length: 40 }, (_, i) => ({ 类别: `C${i}`, 数量: i }))
    const text = describeChart(many, ['类别', '数量'], 'line', '类别', '数量')
    expect(text).toContain('40 项')
    expect(text).not.toContain('C39')
  })

  it('无数据时明确说明为空', () => {
    expect(describeChart([], ['月份', '销售额'], 'pie', '月份', '销售额')).toContain('暂无数据')
  })

  it('缺省维度/指标时从 columns 推导，不抛异常', () => {
    const text = describeChart(rows, ['月份', '销售额'], 'line')
    expect(text).toContain('折线图')
    expect(text).toContain('1月')
    expect(text).toContain('120')
  })
})

describe('EChartsView 图表文字替代接线（WCAG 1.1.1）', () => {
  
  it('通过 computed 调用 describeChart 生成描述', () => {
    expect(source).toMatch(/chartDescription\s*=\s*computed\(/)
    expect(source).toContain('describeChart(')
    expect(source).toContain("from '../utils/chartA11y'")
  })

  
  
  it('sr-only 样式采用 clip 视觉隐藏而非 display:none', () => {
    const css = source.match(/\.chart-data-sr\s*\{[^}]*\}/)?.[0] ?? ''
    expect(css).toMatch(/clip:\s*rect\(0, 0, 0, 0\)/)
    expect(css).toMatch(/position:\s*absolute/)
    expect(css).not.toMatch(/display:\s*none/)
  })

  // t702：以下改为真挂载行为断言（jsdom + createApp），不再读源码字符串。
  // echarts 全部 mock（画布渲染在 jsdom 里没有意义），断言的是可访问性接线。
  it('行为：容器 role=img 且 aria-label 等于 describeChart 的输出', async () => {
    const { host, unmount } = await mountChart()
    const container = host.querySelector('.chart-container') as HTMLElement
    const expected = describeChart(DATA, COLUMNS, 'bar', '月份', '销售额')
    expect(container.getAttribute('role')).toBe('img')
    expect(container.getAttribute('aria-label')).toBe(expected)
    unmount()
  })

  it('行为：等价数据表 caption=同一描述、列/行表头 scope 正确、逐行逐列渲染', async () => {
    const { host, unmount } = await mountChart()
    const table = host.querySelector('table[data-oa-chart-data]') as HTMLTableElement
    expect(table.querySelector('caption')?.textContent).toBe(
      describeChart(DATA, COLUMNS, 'bar', '月份', '销售额'),
    )
    const headers = [...table.querySelectorAll('thead th')]
    expect(headers.map((th) => th.getAttribute('scope'))).toEqual(['col', 'col'])
    expect(headers.map((th) => th.textContent)).toEqual(['月份', '销售额'])
    const bodyRows = [...table.querySelectorAll('tbody tr')]
    expect(bodyRows).toHaveLength(DATA.length)
    // 每行第一格是行表头，且逐列都有值（不丢数据点）
    expect(bodyRows[0].querySelector('th')?.getAttribute('scope')).toBe('row')
    expect([...bodyRows[0].children].map((c) => c.textContent)).toEqual(['1月', '120'])
    unmount()
  })
})
