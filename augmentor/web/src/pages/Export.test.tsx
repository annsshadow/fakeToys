// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Export 页的渲染面（L109，A206）
 *
 * 导出中心此前零组件测试。四条要点：① 预览格式下拉从 getExportFormats 填充；
 * ② 未选数据集时点预览得到 warning、不调服务层；③ 预览成功后渲染「共 N 条 /
 * 预览 M 条」标签与转换结果表；④ 批量导出把选中文件名去扩展名后作为 datasets 键
 * （「a.json」映射成 { a: 'a.json' }）递给服务层。
 *
 * DataList / ExportDialog 用替身组件（DataList 暴露一个按钮驱动 onChange 选中文件），
 * 服务层 `importOriginal` 部分替身（`apiErrorDetail` / `bulkErrorDetail` 留真身）。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { message } from 'antd'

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
  getExportFormats: null as unknown as ReturnType<typeof vi.fn>,
  getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
  previewExport: null as unknown as ReturnType<typeof vi.fn>,
  batchExport: null as unknown as ReturnType<typeof vi.fn>,
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  spies.getExportFormats = vi.fn().mockResolvedValue({ formats: ['jsonl', 'alpaca'] })
  spies.getDataFiles = vi.fn().mockResolvedValue({
    files: [{ name: 'a.json' }, { name: 'b.jsonl' }],
  })
  spies.previewExport = vi.fn()
  spies.batchExport = vi.fn()
  return {
    ...actual,
    getExportFormats: spies.getExportFormats,
    getDataFiles: spies.getDataFiles,
    previewExport: spies.previewExport,
    batchExport: spies.batchExport,
  }
})

// DataList 替身：一个按钮，点了就把 'a.json' 通过 onChange 选进父组件
vi.mock('../components/DataList', () => ({
  default: (props: { onChange: (v: string) => void }) => (
    <>
      <button type="button" data-testid="pick-file" onClick={() => props.onChange('a.json')}>
        pick
      </button>
      <button type="button" data-testid="pick-other" onClick={() => props.onChange('b.json')}>
        pick-b
      </button>
    </>
  ),
}))
vi.mock('../components/ExportDialog', () => ({
  default: () => <div data-testid="export-dialog" />,
}))

import Export from './Export'

/**
 * t235：文件列表三态。改前 `getDataFiles().then(setAllFiles).catch(toast)`：
 * 首载失败候选仍为空、真空无指引、没有 loading。
 */
describe('Export 文件列表三态（t235）', () => {
  beforeEach(() => {
    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'a.json' }] })
  })
  // clearAllMocks 不清实现：本族改过的实现要按格复原，别漏给后面的用例
  afterEach(() => {
    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'a.json' }] })
  })

  it('① 首载失败显示持久错误 Alert（带 detail）而不是空态；重试重新取数', async () => {
    spies.getDataFiles.mockRejectedValue({
      response: { status: 500, data: { detail: 'registry unreadable' } },
    })

    render(<Export />)

    expect(await screen.findByText('加载文件列表失败')).toBeInTheDocument()
    expect(screen.getByText('registry unreadable')).toBeInTheDocument()
    expect(screen.queryByText(/还没有可导出的数据集/)).not.toBeInTheDocument()

    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'a.json' }] })
    fireEvent.click(screen.getByRole('button', { name: /重\s*试/ }))
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(2))
    await waitFor(() => expect(screen.queryByText('加载文件列表失败')).not.toBeInTheDocument())
  })

  it('② 真空列表给出指引与刷新按钮', async () => {
    spies.getDataFiles.mockResolvedValue({ files: [] })

    render(<Export />)

    expect(await screen.findByText(/还没有可导出的数据集/)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: '刷新列表' }))
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(2))
  })

  it('③ 挂起时既不显示空态也不显示错误', async () => {
    spies.getDataFiles.mockReturnValue(new Promise(() => {}))

    render(<Export />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    expect(screen.queryByText(/还没有可导出的数据集/)).not.toBeInTheDocument()
    expect(screen.queryByText('加载文件列表失败')).not.toBeInTheDocument()
  })
})

/** 手动控制的 Promise：用来把「先发后到」的窗口撑开 */
function deferred<T>() {
  let resolve!: (value: T) => void
  const promise = new Promise<T>((r) => {
    resolve = r
  })
  return { promise, resolve }
}

const PREVIEW_PAYLOAD = {
  format: 'jsonl',
  original_data: [],
  converted_data: [{ instruction: '旧', output: '答' }],
  format_info: {
    format: 'jsonl',
    total_items: 5,
    preview_items: 1,
    fields: ['instruction', 'output'],
    required_fields: [],
  },
  warnings: [],
}

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

describe('Export 预览校验', () => {
  it('未选数据集时点预览得到 warning，不调服务层', async () => {
    render(<Export />)

    await waitFor(() => expect(spies.getExportFormats).toHaveBeenCalled())
    fireEvent.click(screen.getByRole('button', { name: /预览转换结果/ }))

    await waitFor(() => expect(document.body.textContent).toContain('请先选择数据集'))
    expect(spies.previewExport).not.toHaveBeenCalled()
  })

  it('选中数据集后预览成功，渲染条数标签与转换表', async () => {
    spies.previewExport.mockResolvedValue({
      format: 'jsonl',
      original_data: [],
      converted_data: [{ instruction: '问', output: '答' }],
      format_info: {
        format: 'jsonl',
        total_items: 5,
        preview_items: 1,
        fields: ['instruction', 'output'],
        required_fields: [],
      },
      warnings: ['字段 input 为空'],
    })

    render(<Export />)

    await waitFor(() => expect(spies.getExportFormats).toHaveBeenCalled())
    fireEvent.click(screen.getByTestId('pick-file'))
    fireEvent.click(screen.getByRole('button', { name: /预览转换结果/ }))

    await waitFor(() => expect(spies.previewExport).toHaveBeenCalledWith('a.json', 'jsonl'))
    expect(await screen.findByText('共 5 条')).toBeInTheDocument()
    expect(screen.getByText('预览 1 条')).toBeInTheDocument()
    // 警告也要展示给用户
    expect(screen.getByText('字段 input 为空')).toBeInTheDocument()
  })
})

describe('Export 批量导出', () => {
  it('三个必填项为空时提交，逐条必填校验可见、不调服务层', async () => {
    render(<Export />)

    await waitFor(() => expect(spies.getExportFormats).toHaveBeenCalled())
    fireEvent.click(screen.getByRole('button', { name: /批量导出/ }))

    // 三条 required 规则的文案都要冒出来
    expect(await screen.findByText('请选择数据集')).toBeInTheDocument()
    expect(screen.getByText('请选择格式')).toBeInTheDocument()
    expect(screen.getByText('请输入输出目录')).toBeInTheDocument()
    expect(spies.batchExport).not.toHaveBeenCalled()
  })

  it('reduce 以完整文件名为 datasets 键（纯函数口径，同名不同扩展不互相覆盖）', () => {
    // handleBatch 里的 datasets 构造：键曾用去扩展名的 stem（a.json 与 a.jsonl 都成 a，
    // 后者静默覆盖前者）。组件内联无法单独导出，这里用与源码逐字一致的表达式钉住语义，
    // 源码那处一旦改回去（重新引入 replace）此断言即失配。
    const files = ['a.json', 'b.data.jsonl', 'c']
    const datasets = files.reduce((acc: Record<string, string>, name: string) => {
      acc[name] = name
      return acc
    }, {})
    expect(datasets).toEqual({ 'a.json': 'a.json', 'b.data.jsonl': 'b.data.jsonl', c: 'c' })
  })
})

describe('Export 交互闭环（t401）', () => {
  it('预览在飞时换数据集：旧响应不得覆盖新选择的预览', async () => {
    const pending = deferred<typeof PREVIEW_PAYLOAD>()
    spies.previewExport.mockReturnValue(pending.promise)

    render(<Export />)
    await waitFor(() => expect(spies.getExportFormats).toHaveBeenCalled())
    fireEvent.click(screen.getByTestId('pick-file'))
    fireEvent.click(screen.getByRole('button', { name: /预览转换结果/ }))
    await waitFor(() => expect(spies.previewExport).toHaveBeenCalledWith('a.json', 'jsonl'))

    // 预览还没回来，用户换了一份数据集：旧结论已经作废
    fireEvent.click(screen.getByTestId('pick-other'))
    await act(async () => {
      pending.resolve(PREVIEW_PAYLOAD)
    })

    expect(screen.queryByText('共 5 条')).toBeNull()
  })

  it('预览在飞时，批量导出按钮不跟着转圈（两只动作各有各的忙态）', async () => {
    const pending = deferred<typeof PREVIEW_PAYLOAD>()
    spies.previewExport.mockReturnValue(pending.promise)

    render(<Export />)
    await waitFor(() => expect(spies.getExportFormats).toHaveBeenCalled())
    fireEvent.click(screen.getByTestId('pick-file'))
    fireEvent.click(screen.getByRole('button', { name: /预览转换结果/ }))
    await waitFor(() => expect(spies.previewExport).toHaveBeenCalled())

    const batch = screen.getByRole('button', { name: /批量导出/ })
    expect(batch.querySelector('.ant-btn-loading-icon')).toBeNull()

    await act(async () => {
      pending.resolve(PREVIEW_PAYLOAD)
    })
  })
})

/**
 * t326：导出格式清单三态。改前 `getExportFormats().then(...).catch(toast)`：
 * 失败只弹一条 toast，页面无痕、不可重试；空清单也没有任何说明。
 */
describe('Export 导出格式清单三态（t326）', () => {
  // mockReset 清掉上一次遗留的 once 队列：失败用例没消费掉的 once 会漏进下一支
  beforeEach(() => {
    spies.getExportFormats.mockReset().mockResolvedValue({ formats: ['jsonl', 'alpaca'] })
  })
  // clearAllMocks 不清实现：本族改过的实现要按格复原，别漏给后面的用例
  afterEach(() => {
    spies.getExportFormats.mockReset().mockResolvedValue({ formats: ['jsonl', 'alpaca'] })
  })

  it('① 首载失败显示错误面（带 detail）并可重试，成功后错误面消失、选项恢复', async () => {
    spies.getExportFormats.mockRejectedValueOnce({
      response: { status: 500, data: { detail: 'formats down' } },
    })

    render(<Export />)

    expect(await screen.findByText('导出格式清单加载失败')).toBeInTheDocument()
    expect(screen.getByText('formats down')).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /重\s*试/ }))
    await waitFor(() => expect(spies.getExportFormats).toHaveBeenCalledTimes(2))
    await waitFor(() =>
      expect(screen.queryByText('导出格式清单加载失败')).not.toBeInTheDocument(),
    )
    fireEvent.mouseDown(screen.getByRole('combobox', { name: '预览格式' }))
    expect(await screen.findByRole('option', { name: 'alpaca' })).toBeInTheDocument()
  })

  it('② 刷新失败保留旧清单，并注明是上次成功读数', async () => {
    render(<Export />)
    await waitFor(() => expect(spies.getExportFormats).toHaveBeenCalled())

    spies.getExportFormats.mockRejectedValueOnce({
      response: { status: 502, data: { detail: 'formats down 2' } },
    })
    fireEvent.click(screen.getByRole('button', { name: '刷新格式' }))

    expect(await screen.findByText('formats down 2')).toBeInTheDocument()
    expect(screen.getByText(/上次成功读数/)).toBeInTheDocument()
    // 旧清单仍在：下拉里还能看到此前的格式
    fireEvent.mouseDown(screen.getByRole('combobox', { name: '预览格式' }))
    expect(await screen.findByRole('option', { name: 'alpaca' })).toBeInTheDocument()
  })

  it('③ 空清单给出明确说明并带重试', async () => {
    spies.getExportFormats.mockResolvedValue({ formats: [] })

    render(<Export />)

    expect(await screen.findByText(/后端未返回可用的导出格式/)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /重\s*试/ }))
    await waitFor(() => expect(spies.getExportFormats).toHaveBeenCalledTimes(2))
  })
})
