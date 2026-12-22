// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// @vitest-environment jsdom
/**
 * OrganizationSelector 组件契约。
 *
 * 收口：原 6 条源码文本断言（readFileSync + toContain）改为真挂载行为断言。
 *  - 可访问的名称/角色/状态、搜索调用、选择事件、item key 去重、single/max 守卫
 *    全部经 DOM 交互（输入/提交/点击）与 emit 监听直接验证，比源码正则更贴近用户操作，
 *    且能验证"同 type+id 才视为同一项"这类源码断言无法覆盖的行为。
 *  - it1（编译后组件契约 props/emits）保留：这是运行时可读的真实结构，非源码文本。
 *  - 注入自定义 searcher 绕开默认 searchOrganizationSelector 的 SDK 依赖。
 */
import vue from '@vitejs/plugin-vue'
import { createServer } from 'vite'
import { resolve } from 'node:path'
import { describe, expect, it, vi, beforeEach, afterEach } from 'vitest'
import { createApp, h, nextTick } from 'vue'
import OrganizationSelector from './OrganizationSelector.vue'

interface CompiledComponent {
  props?: Record<string, unknown>
  emits?: string[]
}

const componentPath = resolve(import.meta.dirname, 'OrganizationSelector.vue')
const sdkPath = resolve(import.meta.dirname, '../../../sdk/src')

async function loadComponent(): Promise<CompiledComponent> {
  const server = await createServer({
    configFile: false,
    logLevel: 'silent',
    plugins: [vue()],
    resolve: { alias: { '@oa4rust/sdk': sdkPath } },
    server: { middlewareMode: true, watch: { ignored: ['**'] } },
  })
  try {
    const loaded = await server.ssrLoadModule(componentPath)
    return loaded.default as CompiledComponent
  } finally {
    await server.close()
  }
}

// —— 真挂载行为测试基础设施 ——
vi.mock('@oa4rust/sdk', () => ({
  api: { get: () => Promise.resolve({ data: [] }), post: () => Promise.resolve({ data: {} }) },
  ORGANIZATION_SELECTOR_TYPES: ['unit', 'person', 'identity'],
}))

type Item = { type: string; id: string; name: string; unitId?: string }
const SEARCH_RESULTS: Item[] = [
  { type: 'person', id: 'p1', name: '张三', unitId: 'u1' },
  { type: 'unit', id: 'u1', name: '研发部' },
]

let host: HTMLDivElement
let app: ReturnType<typeof createApp>
const searcher = vi.fn(async (_type: string, _kw: string) => SEARCH_RESULTS)
const emitted: Record<string, unknown[][]> = {}

async function flush() {
  for (let i = 0; i < 30; i++) { await Promise.resolve(); await nextTick() }
}

async function mountSelector(props: Record<string, unknown> = {}) {
  // 真组件经 vitest 的 vite 配置解析（alias 由 vitest 处理），注入 searcher 绕开 SDK 默认实现。
  // 注意：不能用 ssrLoadModule 的产物挂载——SSR 编译块不含 CSS modules 运行时，jsdom 下 setup 会崩。
  host = document.createElement('div')
  document.body.appendChild(host)
  app = createApp({
    render: () => h(OrganizationSelector, {
      modelValue: [],
      mode: 'multiple',
      searcher,
      ...props,
      'onUpdate:modelValue': (v: unknown[]) => { (emitted['update:modelValue'] ||= []).push(v) },
      onChange: (v: unknown[]) => { (emitted.change ||= []).push(v) },
      onError: (e: unknown) => { (emitted.error ||= []).push([e]) },
    }),
  })
  app.config.warnHandler = () => {}
  app.mount(host)
  await flush()
  return host
}

async function doSearch(keyword = '张') {
  const input = host.querySelector('input.search-input') as HTMLInputElement
  input.value = keyword
  input.dispatchEvent(new Event('input'))
  await nextTick()
  host.querySelector('form.search-row')?.dispatchEvent(new Event('submit', { cancelable: true, bubbles: true }))
  await flush()
}

function resultButtons() {
  return [...host.querySelectorAll('button.result-item')] as HTMLButtonElement[]
}

beforeEach(() => {
  searcher.mockClear()
  for (const k of Object.keys(emitted)) delete emitted[k]
})
afterEach(() => {
  app?.unmount()
  host?.remove()
  vi.restoreAllMocks()
})

describe('OrganizationSelector component contract', () => {
  it('① 编译为 Vue 组件并暴露稳定的 props/emits 契约', async () => {
    const component = await loadComponent()
    const props = component.props ?? {}
    const emits = component.emits ?? []
    expect(component).toBeTruthy()
    expect(Object.keys(props)).toEqual(
      expect.arrayContaining(['modelValue', 'types', 'mode', 'disabled', 'max', 'searcher']),
    )
    expect(emits).toEqual(expect.arrayContaining(['update:modelValue', 'change', 'error']))
  })

  it('② 搜索调用注入的 searcher（当前类型 + trim 后关键词），结果进入 DOM', async () => {
    await mountSelector()
    await doSearch('  张  ')
    expect(searcher).toHaveBeenCalledTimes(1)
    expect(searcher.mock.calls[0][0]).toBe('unit') // 默认首个类型
    expect(searcher.mock.calls[0][1]).toBe('张') // trim 生效
    expect(resultButtons().length).toBe(SEARCH_RESULTS.length)
  })

  it('③ 选择结果同时触发 update:modelValue 与 change，且携带选中项', async () => {
    await mountSelector()
    await doSearch()
    resultButtons()[0].dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await flush()
    expect(emitted['update:modelValue']?.[0]).toEqual([SEARCH_RESULTS[0]])
    expect(emitted.change?.[0]).toEqual([SEARCH_RESULTS[0]])
  })

  it('④ item key 按 type+id 区分：选中态只匹配同 type 且同 id 的项', async () => {
    // 同 id 不同 type 的两项同时呈现时，选中其中一项不应把另一项标为已选。
    const mixed: Item[] = [
      { type: 'person', id: 'x1', name: '人员X' },
      { type: 'unit', id: 'x1', name: '组织X' },
    ]
    searcher.mockResolvedValueOnce(mixed)
    await mountSelector({ modelValue: [mixed[0]] } as Record<string, unknown>)
    await doSearch()
    const btns = resultButtons()
    expect(btns[0].getAttribute('aria-pressed')).toBe('true') // person:x1 已选
    expect(btns[1].getAttribute('aria-pressed')).toBe('false') // unit:x1 未选（key 含 type）
  })

  it('⑤ single 模式：再选一项只保留最新一项', async () => {
    await mountSelector({ mode: 'single', modelValue: [SEARCH_RESULTS[0]] } as Record<string, unknown>)
    await doSearch()
    resultButtons()[1].dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await flush()
    expect(emitted['update:modelValue']?.[0]).toEqual([SEARCH_RESULTS[1]])
  })

  it('⑥ max 已达上限时不再追加选择', async () => {
    await mountSelector({ mode: 'multiple', max: 1, modelValue: [SEARCH_RESULTS[0]] } as Record<string, unknown>)
    await doSearch()
    resultButtons()[1].dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await flush()
    expect(emitted['update:modelValue']).toBeUndefined()
    expect(emitted.change).toBeUndefined()
  })
})
