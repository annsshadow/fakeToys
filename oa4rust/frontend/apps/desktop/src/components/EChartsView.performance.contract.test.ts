// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * EChartsView 图表性能与主题适配契约（行为断言）。
 *
 * t703：由源码字符串断言改为 jsdom 真挂载（createApp + vi.mock，harness 先例
 * R613/R91、t702 chartA11y）。echarts 全部 mock（画布渲染在 jsdom 里无意义），
 * 断言的是可观察行为：尺寸变化触发 resize、实例复用、深层数据变化触发重绘、
 * 卸载 dispose、调色板从主题令牌读取而非硬编码色值。
 *
 * 两条无法行为化的源码判据保留并写明理由：
 *  - `import '/echarts/core'` + `echarts.use([...]` 是模块级装配副作用，
 *    运行时不从 DOM/请求可观测，只能读源码；
 *  - watch 的 `immediate: true` 在 setup 阶段执行、此时模板 ref 尚未就绪而提前
 *    return，外部无可观测差异，deep 部分已由行为断言覆盖。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, defineComponent, h, nextTick, reactive } from 'vue'

const source = readFileSync(resolve(import.meta.dirname, 'EChartsView.vue'), 'utf8')

// vi.hoisted 让 vi.mock 工厂与测试共用同一份调用记录。
const H = vi.hoisted(() => ({
  initCalls: 0,
  setOptionCalls: [] as Array<[unknown, boolean | undefined]>,
  resizeCalls: 0,
  disposeCalls: 0,
}))

vi.mock('echarts/core', () => ({
  use: () => {},
  init: () => {
    H.initCalls++
    return {
      setOption: (opt: unknown, notMerge?: boolean) => {
        H.setOptionCalls.push([opt, notMerge])
      },
      resize: () => {
        H.resizeCalls++
      },
      dispose: () => {
        H.disposeCalls++
      },
    }
  },
}))
vi.mock('echarts/charts', () => ({ BarChart: {}, LineChart: {}, PieChart: {} }))
vi.mock('echarts/components', () => ({ GridComponent: {}, TooltipComponent: {} }))
vi.mock('echarts/renderers', () => ({ CanvasRenderer: {} }))

class ResizeObserverStub {
  static instances: ResizeObserverStub[] = []
  cb: () => void
  observed: Element[] = []
  disconnected = false
  constructor(cb: () => void) {
    this.cb = cb
    ResizeObserverStub.instances.push(this)
  }
  observe(el: Element) {
    this.observed.push(el)
  }
  disconnect() {
    this.disconnected = true
  }
}

const DATA = [{ 月份: '1月', 销售额: 120 }]
const COLUMNS = ['月份', '销售额']

function reset() {
  H.initCalls = 0
  H.setOptionCalls.length = 0
  H.resizeCalls = 0
  H.disposeCalls = 0
  ResizeObserverStub.instances.length = 0
}

async function mountChart() {
  const { default: EChartsView } = await import('./EChartsView.vue')
  const state = reactive({
    data: DATA.map((r) => ({ ...r })),
    columns: COLUMNS,
    chartType: 'bar' as const,
    dimension: '月份',
    metric: '销售额',
  })
  const wrapper = defineComponent({
    setup() {
      return () => h(EChartsView, { ...state })
    },
  })
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(wrapper)
  app.mount(host)
  await nextTick()
  return {
    state,
    host,
    unmount: () => {
      app.unmount()
      host.remove()
    },
  }
}

beforeEach(() => {
  reset()
  vi.stubGlobal('ResizeObserver', ResizeObserverStub)
})
afterEach(() => {
  vi.unstubAllGlobals()
  reset()
})

describe('EChartsView 图表性能与主题适配契约（行为断言）', () => {
  it('行为：挂载观察容器，尺寸变化触发 chart.resize，卸载 disconnect', async () => {
    const { state, unmount } = await mountChart()
    const ro = ResizeObserverStub.instances.at(-1)!
    // observe 的目标是图表容器（不是外层 wrap）
    expect(ro.observed).toHaveLength(1)
    expect(ro.observed[0].classList.contains('chart-container')).toBe(true)
    // immediate watch 在挂载时因 ref 未就绪而提前 return，需改 props 让实例建立
    state.data = [...state.data]
    await nextTick()
    expect(H.initCalls).toBe(1)
    const before = H.resizeCalls
    ro.cb()
    expect(H.resizeCalls).toBe(before + 1)
    unmount()
    expect(ro.disconnected).toBe(true)
  })

  it('行为：实例复用、setOption 以 notMerge=true 覆写、深层数据变化触发重绘', async () => {
    const { state, unmount } = await mountChart()
    state.data = [...state.data]
    await nextTick()
    expect(H.initCalls).toBe(1)
    expect(H.setOptionCalls.length).toBeGreaterThanOrEqual(1)
    // setOption(option, true)：notMerge 必须为 true（否则旧 series 残留）
    expect(H.setOptionCalls[0][1]).toBe(true)
    const setCount = H.setOptionCalls.length
    const initCount = H.initCalls
    // 深层改字段、不改数组引用 → deep watch 必须触发重绘
    state.data[0].销售额 = 999
    await nextTick()
    expect(H.setOptionCalls.length).toBeGreaterThan(setCount)
    // 实例复用：不因数据变化重新 init
    expect(H.initCalls).toBe(initCount)
    unmount()
  })

  it('行为：卸载时 dispose 图表实例', async () => {
    const { state, unmount } = await mountChart()
    state.data = [...state.data]
    await nextTick()
    expect(H.initCalls).toBe(1)
    unmount()
    expect(H.disposeCalls).toBe(1)
  })

  it('行为：调色板从主题令牌读取，非散落硬编码色值', async () => {
    const SENTINEL = '#123456'
    vi.stubGlobal('getComputedStyle', () => ({
      getPropertyValue: (token: string) => (token === '--brand' ? SENTINEL : ''),
    }))
    const { state, unmount } = await mountChart()
    state.data = [...state.data]
    await nextTick()
    const opt = H.setOptionCalls.at(-1)![0] as {
      series: Array<{ data: unknown[]; itemStyle: { color: unknown } }>
    }
    // bar 图第一个 series 的 itemStyle.color 取自 --brand 令牌（哨兵值）
    expect(opt.series[0].itemStyle.color).toBe(SENTINEL)
    // 旧硬编码色值不应出现在下发给 echarts 的 option 中
    const dumped = JSON.stringify(opt)
    expect(dumped).not.toContain('#00d4ff')
    expect(dumped).not.toContain('#f59e0b')
    expect(dumped).not.toContain('#ef4444')
    unmount()
  })

  // 不可行为化：模块级装配副作用，运行时不从 DOM/请求可观测，只能读源码。
  it('保留（模块装配）：按需 echarts 模块注册', () => {
    expect(source).toContain("import * as echarts from 'echarts/core'")
    expect(source).toContain('echarts.use([')
  })

  // 不可行为化：immediate 在 setup 阶段执行、ref 未就绪而提前 return，无外部差异；
  // deep 部分已由「深层数据变化触发重绘」行为断言覆盖。
  it('保留（watch 装配）：immediate + deep 配置', () => {
    expect(source).toContain('{ immediate: true, deep: true }')
  })
})
