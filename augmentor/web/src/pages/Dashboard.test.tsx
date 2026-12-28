// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Dashboard 页的渲染面（L104，A206）
 *
 * 11 个页面里 Dashboard 是入口页，此前零组件测试。本用例把四张统计卡、
 * 阈值行、模型标签、以及「把什么 props 递给了时间线子组件」从「源码里写了」
 * 升级成「真的渲染出来了」。
 *
 * 服务层用 `importOriginal` 做**部分替身**（`apiErrorDetail` 留真身，
 * 否则错误路径断言的是替身的行为而不是页面的行为）；四个读取函数在
 * 每条用例里分别 resolve / reject。子组件（AugmentForm / VersionTimeline）
 * 用替身组件代替——它们自己的行为由各自用例管，这里只关心接线。
 *
 * 清场口径承 DataManagement.upload.test.tsx：vitest 没开 globals，RTL 的
 * 自动 cleanup 不生效，必须显式 `cleanup()`；antd 的 message 容器挂在
 * RTL 容器之外，必须显式 `destroy()`。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { message } from 'antd'
import type { AppConfig } from '../types/api'

// antd v5 的主题与响应式 hook 依赖这两个浏览器 API，jsdom 不提供。
window.matchMedia =
  window.matchMedia ||
  ((query: string) =>
    ({
      matches: false,
      media: query,
      onchange: null,
      addListener: () => {},
      removeListener: () => {},
      addEventListener: () => {},
      removeEventListener: () => {},
      dispatchEvent: () => false,
    }) as unknown as MediaQueryList)
class RO {
  observe() {}
  unobserve() {}
  disconnect() {}
}
window.ResizeObserver = window.ResizeObserver || (RO as unknown as typeof ResizeObserver)

const spies = vi.hoisted(() => ({
  getConfig: null as unknown as ReturnType<typeof vi.fn>,
  getModels: null as unknown as ReturnType<typeof vi.fn>,
  getVersions: null as unknown as ReturnType<typeof vi.fn>,
  healthCheck: null as unknown as ReturnType<typeof vi.fn>,
  getServiceStatus: null as unknown as ReturnType<typeof vi.fn>,
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  spies.getConfig = vi.fn()
  spies.getModels = vi.fn()
  spies.getVersions = vi.fn()
  spies.healthCheck = vi.fn()
  spies.getServiceStatus = vi.fn()
  return {
    ...actual,
    getConfig: spies.getConfig,
    getModels: spies.getModels,
    getVersions: spies.getVersions,
    healthCheck: spies.healthCheck,
    getServiceStatus: spies.getServiceStatus,
  }
})

vi.mock('../components/AugmentForm', () => ({
  default: (props: { modelAvailable?: boolean }) => (
    <div data-testid="augment-form-stub" data-model-available={String(props.modelAvailable)} />
  ),
}))

vi.mock('../components/VersionTimeline', () => ({
  default: (props: {
    versions: unknown[]
    currentVersion: string | null
    onRollback?: () => void
  }) => (
    <div
      data-testid="timeline-stub"
      data-current={props.currentVersion ?? ''}
      data-count={String(props.versions.length)}
    >
      <button type="button" onClick={() => props.onRollback?.()}>
        stub-rollback-done
      </button>
    </div>
  ),
}))

import Dashboard from './Dashboard'

/** AppConfig 的合法实例：页面只读 default_model / quality / dedup / augmentation，但类型面十节都要在 */
const CONFIG: AppConfig = {
  default_model: 'ernie',
  augmentation: { variants_per_seed: 3, num_threads: 4 },
  quality: { enabled: true, threshold: 0.7 },
  dedup: { enabled: true, threshold: 0.85 },
  export: { default_format: 'jsonl', formats: ['jsonl'] },
  vector: {
    enabled: false,
    backend: 'chromadb',
    dimension: 384,
    storage_dir: 'data/vectors',
    collection: 'default',
  },
  rag: { enabled: false, default_format: 'jsonl', chunk_size: 512, chunk_overlap: 64 },
  multimodal: {
    enabled: false,
    image_extensions: ['.jpg', '.png'],
    audio_extensions: ['.wav', '.mp3'],
  },
  versioning: { enabled: true },
  visualization: { enabled: true },
  multilingual: {
    enabled: false,
    default_target_lang: 'en',
    supported_langs: ['zh', 'en'],
    translate_batch_size: 10,
  },
  web: { max_upload_bytes: 268435456 },
}

const HEALTHY_STATUS = {
  status: 'ok',
  version: '3.0.0',
  model_default: 'ernie',
  model_available: true,
  model_retry_count: 0,
  model_retry_wait_seconds: null,
  model_generate_seconds: 0,
  response_cache: null,
  dependencies: {},
  model_state: null,
}

beforeEach(() => {
  spies.getServiceStatus.mockResolvedValue(HEALTHY_STATUS)
})

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

describe('Dashboard 统计卡的渲染面', () => {
  it('健康正常时四张卡渲染真实读数与三个阈值', async () => {
    spies.healthCheck.mockResolvedValue({ status: 'ok', version: '3.0.0' })
    spies.getConfig.mockResolvedValue(CONFIG)
    spies.getModels.mockResolvedValue({ models: ['ernie', 'openai'], default: 'ernie' })
    spies.getVersions.mockResolvedValue({
      versions: [
        { version_id: 'v-1', label: 'l', description: 'd', created_at: 't', item_count: 2 },
      ],
    })

    render(<Dashboard />)

    await waitFor(() => expect(screen.getByText('正常')).toBeInTheDocument())
    expect(screen.getByText('版本 3.0.0')).toBeInTheDocument()
    expect(screen.getByText('默认模型')).toBeInTheDocument()
    expect(screen.getByText('质量阈值 0.7')).toBeInTheDocument()
    expect(screen.getByText('去重阈值 0.85')).toBeInTheDocument()
    expect(screen.getByText('并发线程 4')).toBeInTheDocument()
    // 时间线子组件收到版本列表，且首个版本是当前版本
    const timeline = screen.getByTestId('timeline-stub')
    expect(timeline).toHaveAttribute('data-count', '1')
    expect(timeline).toHaveAttribute('data-current', 'v-1')
    expect(screen.getByTestId('augment-form-stub')).toBeInTheDocument()
  })

  it('默认模型标签是绿色，其余模型是蓝色', async () => {
    spies.healthCheck.mockResolvedValue({ status: 'ok', version: '3.0.0' })
    spies.getConfig.mockResolvedValue(CONFIG)
    spies.getModels.mockResolvedValue({ models: ['ernie', 'openai'], default: 'ernie' })
    spies.getVersions.mockResolvedValue({ versions: [] })

    const { container } = render(<Dashboard />)

    await waitFor(() => expect(container.querySelectorAll('.ant-tag')).toHaveLength(2))
    // 「默认模型」统计卡的值也是 ernie，所以按标签元素查而不是按文本查
    const tags = Array.from(container.querySelectorAll('.ant-tag'))
    expect(tags.map((t) => t.textContent)).toEqual(['ernie', 'openai'])
    expect(tags[0].className).toContain('ant-tag-green')
    expect(tags[1].className).toContain('ant-tag-blue')
  })

  // 「未知」是加载期的旧文案：健康检查已回非 ok 时再说「未知」是在掩盖服务端的状态。
  // 现在加载期显示「-」，非 ok 显示「异常」；断言的核心不变：绝不能显示「正常」。
  it('健康异常时状态卡显示「异常」而不是「正常」', async () => {
    spies.healthCheck.mockResolvedValue({ status: 'degraded', version: '3.0.0' })
    spies.getConfig.mockResolvedValue(CONFIG)
    spies.getModels.mockResolvedValue({ models: [], default: 'ernie' })
    spies.getVersions.mockResolvedValue({ versions: [] })

    render(<Dashboard />)

    await waitFor(() => expect(screen.getByText('异常')).toBeInTheDocument())
    expect(screen.queryByText('正常')).not.toBeInTheDocument()
  })
})

describe('Dashboard 当前版本标记的取值', () => {
  // 回归：list_versions 按 created_at 倒序，而 rollback 只改 current 指针、不改 created_at
  // （augmentor/versioning.py:402,495-524）。回滚到旧版本后 current 落在列表中间/末尾，
  // 首项只是「最新创建」而不是「当前」。旧实现写死 list[0]，会把非当前版本标成「当前」，
  // 并给真正的当前版本渲染「回滚到此版本」按钮——用户据此误判甚至误操作。
  it('current 字段与列表首项分叉时，标记认后端 current 而不是列表首项', async () => {
    spies.healthCheck.mockResolvedValue({ status: 'ok', version: '3.0.0' })
    spies.getConfig.mockResolvedValue(CONFIG)
    spies.getModels.mockResolvedValue({ models: ['ernie'], default: 'ernie' })
    spies.getVersions.mockResolvedValue({
      versions: [
        {
          version_id: 'v-newest',
          label: '最新快照',
          description: '',
          created_at: '2026-12-17T16:00:00',
          item_count: 3,
          current: false,
        },
        {
          version_id: 'v-current',
          label: '回滚目标',
          description: '',
          created_at: '2026-12-17T10:00:00',
          item_count: 5,
          current: true,
        },
      ],
    })

    render(<Dashboard />)

    await waitFor(() =>
      expect(screen.getByTestId('timeline-stub')).toHaveAttribute('data-current', 'v-current'),
    )
  })
})

describe('Dashboard 四条读取失败的可见性', () => {
  const CASES = [
    { fn: 'healthCheck' as const, text: '服务健康检查失败' },
    { fn: 'getConfig' as const, text: '加载配置失败' },
    { fn: 'getModels' as const, text: '加载模型列表失败' },
    { fn: 'getVersions' as const, text: '加载版本列表失败' },
  ]

  for (const { fn, text } of CASES) {
    it(`${fn} 失败时用户看得见专属文案，而不是静默空白`, async () => {
      spies.getConfig.mockResolvedValue(CONFIG)
      spies.getModels.mockResolvedValue({ models: [], default: 'ernie' })
      spies.getVersions.mockResolvedValue({ versions: [] })
      spies.healthCheck.mockResolvedValue({ status: 'ok', version: '3.0.0' })
      spies[fn].mockRejectedValue(new Error('boom'))

      render(<Dashboard />)

      // antd 的 message 渲进 body 而不是组件容器
      await waitFor(() => expect(document.body.textContent).toContain(text), { timeout: 10000 })
    })
  }
})

describe('Dashboard 三态与旧读数（t241 D1）', () => {
  const statisticValue = (container: HTMLElement, title: string) =>
    Array.from(container.querySelectorAll('.ant-statistic'))
      .find((s) => s.querySelector('.ant-statistic-title')?.textContent === title)
      ?.querySelector('.ant-statistic-content-value')?.textContent ?? null

  const mockAllOk = () => {
    spies.healthCheck.mockResolvedValue({ status: 'ok', version: '3.0.0' })
    spies.getConfig.mockResolvedValue(CONFIG)
    spies.getModels.mockResolvedValue({ models: ['ernie', 'openai'], default: 'ernie' })
    spies.getVersions.mockResolvedValue({
      versions: [
        { version_id: 'v-1', label: 'l', description: 'd', created_at: 't', item_count: 2 },
      ],
    })
  }

  it('取数中：四张卡是骨架，不显示 0、-、空态或时间线', async () => {
    const pending = () => new Promise<never>(() => {})
    spies.healthCheck.mockImplementation(pending)
    spies.getConfig.mockImplementation(pending)
    spies.getModels.mockImplementation(pending)
    spies.getVersions.mockImplementation(pending)

    const { container } = render(<Dashboard />)

    await waitFor(() =>
      expect(container.querySelectorAll('.ant-skeleton').length).toBeGreaterThan(0),
    )
    expect(container.querySelectorAll('.ant-statistic')).toHaveLength(0)
    expect(screen.queryByText('已配置模型数')).not.toBeInTheDocument()
    expect(screen.queryByText('版本快照数')).not.toBeInTheDocument()
    expect(screen.queryByText('服务状态')).not.toBeInTheDocument()
    expect(screen.queryByText('默认模型')).not.toBeInTheDocument()
    expect(screen.queryByText('暂无已配置模型')).not.toBeInTheDocument()
    expect(screen.queryByTestId('timeline-stub')).not.toBeInTheDocument()
  })

  it('模型列表失败：不显示 0，卡内错误可见且重试后显示真实读数', async () => {
    mockAllOk()
    spies.getModels.mockRejectedValue(new Error('boom'))

    const { container } = render(<Dashboard />)

    await waitFor(() =>
      expect(container.querySelectorAll('.ant-alert-error').length).toBeGreaterThanOrEqual(1),
    )
    expect(container.textContent).toContain('加载模型列表失败')
    // 失败的模型卡不渲染统计读数 ⇒ 页面上不会出现「已配置模型数 0」
    expect(screen.queryByText('已配置模型数')).not.toBeInTheDocument()
    // 其他成功的源照常渲染真实值（mockAllOk 给 1 个版本 ⇒ 快照数 1，而不是 '-'）
    await waitFor(() => expect(statisticValue(container, '版本快照数')).toBe('1'))
    expect(statisticValue(container, '服务状态')).toBe('正常')
    expect(statisticValue(container, '默认模型')).toBe('ernie')

    spies.getModels.mockResolvedValue({ models: ['ernie', 'openai'], default: 'ernie' })
    const retries = screen.getAllByRole('button', { name: /重\s*试/ })
    expect(retries.length).toBeGreaterThanOrEqual(1)
    fireEvent.click(retries[0])

    await waitFor(() => expect(statisticValue(container, '已配置模型数')).toBe('2'))
    expect(spies.getModels).toHaveBeenCalledTimes(2)
    expect(container.querySelectorAll('.ant-alert-error')).toHaveLength(0)
    expect(screen.queryByRole('button', { name: /重\s*试/ })).not.toBeInTheDocument()
  })

  const FAIL_CASES = [
    { fn: 'healthCheck' as const, stat: '服务状态', text: '服务健康检查失败' },
    { fn: 'getConfig' as const, stat: '默认模型', text: '加载配置失败' },
    { fn: 'getModels' as const, stat: '已配置模型数', text: '加载模型列表失败' },
    { fn: 'getVersions' as const, stat: '版本快照数', text: '加载版本列表失败' },
  ]
  for (const c of FAIL_CASES) {
    it(`${c.fn} 首载失败：该卡不渲染读数，给持久错误面与重试，其余三卡照常`, async () => {
      mockAllOk()
      spies[c.fn].mockRejectedValue(new Error('boom'))

      const { container } = render(<Dashboard />)

      await waitFor(() =>
        expect(container.querySelectorAll('.ant-alert-error').length).toBeGreaterThanOrEqual(1),
      )
      expect(container.querySelector('.ant-alert-error')?.textContent).toContain(c.text)
      expect(screen.queryByText(c.stat)).not.toBeInTheDocument()
      // antd 在两个汉字的按钮文字间自动插空格（「重 试」），按正则匹配
      expect(screen.getAllByRole('button', { name: /重\s*试/ }).length).toBeGreaterThanOrEqual(1)
      await waitFor(() => expect(container.querySelectorAll('.ant-statistic')).toHaveLength(3))
    })
  }

  it('取数成功且真空：模型数与版本数是真实 0，并给空态提示', async () => {
    spies.healthCheck.mockResolvedValue({ status: 'ok', version: '3.0.0' })
    spies.getConfig.mockResolvedValue(CONFIG)
    spies.getModels.mockResolvedValue({ models: [], default: '' })
    spies.getVersions.mockResolvedValue({ versions: [] })

    const { container } = render(<Dashboard />)

    await waitFor(() => expect(screen.getByText('暂无已配置模型')).toBeInTheDocument())
    expect(statisticValue(container, '已配置模型数')).toBe('0')
    expect(statisticValue(container, '版本快照数')).toBe('0')
    expect(screen.getByTestId('timeline-stub')).toHaveAttribute('data-count', '0')
  })

  it('回滚后刷新失败：保留上次版本读数并标明「显示的是上次读数」，重试恢复', async () => {
    mockAllOk()
    spies.getVersions.mockResolvedValue({
      versions: [
        {
          version_id: 'v-1',
          label: '一',
          description: '',
          created_at: 't1',
          item_count: 1,
          current: false,
        },
        {
          version_id: 'v-2',
          label: '二',
          description: '',
          created_at: 't2',
          item_count: 2,
          current: true,
        },
      ],
    })

    const { container } = render(<Dashboard />)

    await waitFor(() =>
      expect(screen.getByTestId('timeline-stub')).toHaveAttribute('data-count', '2'),
    )
    spies.getVersions.mockRejectedValue(new Error('down'))
    fireEvent.click(screen.getByRole('button', { name: 'stub-rollback-done' }))

    await waitFor(() => expect(container.textContent).toContain('显示的是上次读数'))
    // 旧读数仍在，不能变成 0 / 空 / '-'，时间线也保留旧列表
    expect(statisticValue(container, '版本快照数')).toBe('2')
    expect(screen.getByTestId('timeline-stub')).toHaveAttribute('data-count', '2')
    expect(container.textContent).toContain('加载版本列表失败')
    expect(container.querySelectorAll('.ant-alert-error').length).toBeGreaterThanOrEqual(1)

    spies.getVersions.mockResolvedValue({
      versions: [
        {
          version_id: 'v-3',
          label: '三',
          description: '',
          created_at: 't3',
          item_count: 3,
          current: true,
        },
      ],
    })
    const retry = container.querySelector('.ant-alert-error button') as HTMLButtonElement
    fireEvent.click(retry)

    await waitFor(() =>
      expect(screen.getByTestId('timeline-stub')).toHaveAttribute('data-count', '1'),
    )
    expect(statisticValue(container, '版本快照数')).toBe('1')
    expect(container.textContent).not.toContain('显示的是上次读数')
    expect(screen.queryByRole('button', { name: /重\s*试/ })).not.toBeInTheDocument()
  })

  it('已配置模型标签列表刷新失败：保留旧标签并标明「显示的是上次读数」，重试恢复', async () => {
    mockAllOk()
    const { container } = render(<Dashboard />)

    // 只认模型名标签（蓝/绿），橙色的是 ResultError 的「上次读数」标记，不算
    const modelCard = () =>
      Array.from(container.querySelectorAll('.ant-card')).find(
        (c) => c.querySelector('.ant-card-head-title')?.textContent === '已配置模型',
      ) as HTMLElement
    const tagTexts = () =>
      Array.from(modelCard().querySelectorAll('.ant-tag-blue, .ant-tag-green')).map(
        (t) => t.textContent,
      )

    await waitFor(() => expect(tagTexts()).toEqual(['ernie', 'openai']))

    spies.getModels.mockRejectedValue(new Error('down'))
    fireEvent.click(screen.getByRole('button', { name: '刷新模型列表' }))

    await waitFor(() => expect(modelCard().textContent).toContain('显示的是上次读数'))
    // 旧标签不许被一次失败扔掉
    expect(tagTexts()).toEqual(['ernie', 'openai'])
    expect(modelCard().textContent).toContain('加载模型列表失败')

    spies.getModels.mockResolvedValue({ models: ['ernie'], default: 'ernie' })
    fireEvent.click(modelCard().querySelector('.ant-alert-error button') as HTMLButtonElement)

    await waitFor(() => expect(tagTexts()).toEqual(['ernie']))
    expect(modelCard().textContent).not.toContain('显示的是上次读数')
  })
})

describe('Dashboard 模型可用性引导', () => {
  const mockReadsOk = () => {
    spies.healthCheck.mockResolvedValue({ status: 'ok', version: '3.0.0' })
    spies.getConfig.mockResolvedValue(CONFIG)
    spies.getModels.mockResolvedValue({ models: ['ernie', 'openai'], default: 'ernie' })
    spies.getVersions.mockResolvedValue({ versions: [] })
  }

  it('模型不可用时显示警告与配置指引，并把状态传给快速增强表单', async () => {
    mockReadsOk()
    spies.getServiceStatus.mockResolvedValue({
      ...HEALTHY_STATUS,
      model_available: false,
      model_state: 'unconfigured',
    })

    render(<Dashboard />)

    await waitFor(() => expect(document.body.textContent).toContain('模型后端不可用'))
    expect(document.body.textContent).toContain('config.yaml')
    expect(document.body.textContent).toContain('重启服务')
    expect(screen.getByTestId('augment-form-stub')).toHaveAttribute('data-model-available', 'false')
    expect(screen.getByRole('link', { name: /前往配置管理/ })).toHaveAttribute('href', '/settings')
  })

  it('模型可用时不显示不可用警告，并把可用状态传给快速增强表单', async () => {
    mockReadsOk()

    render(<Dashboard />)

    await waitFor(() =>
      expect(screen.getByTestId('augment-form-stub')).toHaveAttribute(
        'data-model-available',
        'true',
      ),
    )
    expect(document.body.textContent).not.toContain('模型后端不可用')
  })

  it('状态接口失败时显示错误面，重试成功后恢复', async () => {
    mockReadsOk()
    spies.getServiceStatus.mockRejectedValueOnce({
      response: { status: 500, data: { detail: '状态服务炸了' } },
    })

    render(<Dashboard />)

    await waitFor(() => expect(document.body.textContent).toContain('加载服务状态失败'))
    expect(document.body.textContent).toContain('状态服务炸了')

    fireEvent.click(screen.getByRole('button', { name: /重\s*试/ }))

    await waitFor(() => expect(document.body.textContent).not.toContain('加载服务状态失败'))
    expect(document.body.textContent).not.toContain('模型后端不可用')
    expect(spies.getServiceStatus).toHaveBeenCalledTimes(2)
  })
})
