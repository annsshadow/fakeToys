// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Versions 页的渲染面（L110，A206）
 *
 * 版本管理页此前零组件测试。四条要点：① 版本表按 getVersions 渲染每行的 id/标签/
 * 条数；② 创建弹窗里未选文件就确定得到 warning、不调服务层；③ 选文件后 createVersion
 * 收到（文件, 标签, 描述）；④ 对比弹窗选两个版本后 diffVersions 被调用并渲染
 * 新增/移除/修改三个计数。
 *
 * 服务层 `importOriginal` 部分替身（`apiErrorDetail` 留真身）；清场口径承前。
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
  getVersions: null as unknown as ReturnType<typeof vi.fn>,
  getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
  createVersion: null as unknown as ReturnType<typeof vi.fn>,
  diffVersions: null as unknown as ReturnType<typeof vi.fn>,
  rollbackVersion: null as unknown as ReturnType<typeof vi.fn>,
  deleteVersion: null as unknown as ReturnType<typeof vi.fn>,
  getVersion: null as unknown as ReturnType<typeof vi.fn>,
  getVersionData: null as unknown as ReturnType<typeof vi.fn>,
  getVersionHistory: null as unknown as ReturnType<typeof vi.fn>,
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  spies.getVersions = vi.fn().mockResolvedValue({
    versions: [
      {
        version_id: 'v-1',
        label: '首版',
        description: 'd',
        created_at: 't',
        item_count: 12,
        parent_version: null,
      },
      {
        version_id: 'v-2',
        label: '次版',
        description: 'e',
        created_at: 't2',
        item_count: 20,
        parent_version: 'v-1',
      },
    ],
  })
  spies.getDataFiles = vi.fn().mockResolvedValue({ files: [{ name: 'seed.json' }] })
  spies.createVersion = vi.fn().mockResolvedValue({ success: true })
  spies.diffVersions = vi.fn()
  spies.rollbackVersion = vi.fn().mockResolvedValue({ success: true })
  spies.deleteVersion = vi.fn().mockResolvedValue({ success: true })
  spies.getVersion = vi.fn().mockResolvedValue({
    version_id: 'v-1',
    label: '首版',
    description: 'd',
    created_at: 't',
    item_count: 12,
    metadata: { source: 'seed.json' },
    parent_version: null,
  })
  spies.getVersionData = vi.fn().mockResolvedValue({
    items: [{ instruction: '租房押金多少', input: '', output: '押金一个月' }],
  })
  spies.getVersionHistory = vi.fn().mockResolvedValue({
    history: [
      {
        action: 'create',
        version_id: 'v-1',
        timestamp: '2026-10-10T00:00:00',
        detail: { label: '首版', item_count: 12 },
      },
    ],
  })
  return {
    ...actual,
    getVersions: spies.getVersions,
    getDataFiles: spies.getDataFiles,
    createVersion: spies.createVersion,
    diffVersions: spies.diffVersions,
    rollbackVersion: spies.rollbackVersion,
    deleteVersion: spies.deleteVersion,
    getVersion: spies.getVersion,
    getVersionData: spies.getVersionData,
    getVersionHistory: spies.getVersionHistory,
  }
})

import Versions from './Versions'
import { historyRowKey } from '../lib/rowKey'

/**
 * t235：文件列表三态（建版弹窗的下拉框是唯一消费者）。
 * 改前 `getDataFiles().then(setFiles).catch(toast)`：失败时弹窗里只剩
 * 「请选择文件」一项，与真空不可区分，也没有重试入口。
 */
describe('Versions 文件列表三态（t235）', () => {
  const openCreateModal = async () => {
    fireEvent.click(screen.getByRole('button', { name: /创建版本/ }))
    await waitFor(() => expect(screen.getByText('选择文件：')).toBeInTheDocument())
  }

  beforeEach(() => {
    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'seed.json' }] })
  })
  // clearAllMocks 不清实现：本族改过的实现要按格复原
  afterEach(() => {
    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'seed.json' }] })
  })

  it('① 首载失败显示持久错误 Alert（带 detail）而不是空态；重试重新取数', async () => {
    spies.getDataFiles.mockRejectedValue({
      response: { status: 500, data: { detail: 'registry unreadable' } },
    })

    render(<Versions />)
    await openCreateModal()

    expect(await screen.findByText('加载文件列表失败')).toBeInTheDocument()
    expect(screen.getByText('registry unreadable')).toBeInTheDocument()
    expect(screen.queryByText(/还没有数据集/)).not.toBeInTheDocument()

    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'seed.json' }] })
    fireEvent.click(screen.getByRole('button', { name: /重\s*试/ }))
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(2))
    await waitFor(() => expect(screen.queryByText('加载文件列表失败')).not.toBeInTheDocument())
  })

  it('② 真空列表给出指引与刷新按钮', async () => {
    spies.getDataFiles.mockResolvedValue({ files: [] })

    render(<Versions />)
    await openCreateModal()

    expect(await screen.findByText(/还没有数据集/)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: '刷新列表' }))
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(2))
  })

  it('③ 挂起时既不显示空态也不显示错误', async () => {
    spies.getDataFiles.mockReturnValue(new Promise(() => {}))

    render(<Versions />)
    await openCreateModal()

    expect(screen.queryByText(/还没有数据集/)).not.toBeInTheDocument()
    expect(screen.queryByText('加载文件列表失败')).not.toBeInTheDocument()
  })
})

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

describe('Versions 列表渲染', () => {
  it('版本表渲染每行的标签与数据条数', async () => {
    render(<Versions />)

    await waitFor(() => expect(screen.getByText('首版')).toBeInTheDocument())
    expect(screen.getByText('次版')).toBeInTheDocument()
    expect(screen.getByText('12')).toBeInTheDocument()
    expect(screen.getByText('20')).toBeInTheDocument()
  })
})

/**
 * t376：VersionInfo.parent_version 已在 API/TS/schema 契约就位，但页面此前
 * 未渲染血缘。列表给出可读父版本 ID，null 明确写「初始版本（无父版本）」，
 * 字段缺失的旧后端另给「父版本未知」，不得谎称初始版本。
 */
describe('Versions 父版本继承（t376）', () => {
  it('列表展示父版本 ID 与初始版本文案，不改变既有列内容', async () => {
    render(<Versions />)

    await waitFor(() => expect(screen.getByText('首版')).toBeInTheDocument())
    const rows = document.querySelectorAll('tbody tr.ant-table-row')
    expect(rows).toHaveLength(2)
    expect(rows[0].querySelector('[data-testid="parent-version"]')).toHaveTextContent(
      '初始版本（无父版本）',
    )
    expect(rows[1].querySelector('[data-testid="parent-version"]')).toHaveTextContent('v-1')
    // 既有版本 ID / 标签 / 条数仍完好
    expect(rows[0].textContent).toContain('v-1')
    expect(rows[1].textContent).toContain('次版')
    expect(rows[1].textContent).toContain('20')
  })

  it('详情弹窗展示父版本继承关系，null 显示初始版本文案', async () => {
    spies.getVersion
      .mockResolvedValueOnce({
        version_id: 'v-2',
        label: '次版',
        description: 'e',
        created_at: 't2',
        item_count: 20,
        metadata: {},
        parent_version: 'v-1',
      })
      .mockResolvedValueOnce({
        version_id: 'v-1',
        label: '首版',
        description: 'd',
        created_at: 't',
        item_count: 12,
        metadata: {},
        parent_version: null,
      })

    render(<Versions />)
    await waitFor(() => expect(screen.getByText('首版')).toBeInTheDocument())

    fireEvent.click(screen.getAllByRole('button', { name: /详情/ })[1])
    expect(await screen.findByTestId('detail-parent-version')).toHaveTextContent('父版本：v-1')
    fireEvent.click(screen.getByRole('button', { name: 'Close' }))

    fireEvent.click(screen.getAllByRole('button', { name: /详情/ })[0])
    await waitFor(() =>
      expect(screen.getByTestId('detail-parent-version')).toHaveTextContent(
        '父版本：初始版本（无父版本）',
      ),
    )
  })

  it('旧后端不返回 parent_version 时显示未知，不误报为初始版本', async () => {
    spies.getVersions.mockResolvedValueOnce({
      versions: [
        { version_id: 'v-9', label: '旧后端版', description: '', created_at: 't', item_count: 1 },
      ],
    })

    render(<Versions />)
    await waitFor(() => expect(screen.getByText('旧后端版')).toBeInTheDocument())
    const row = document.querySelector('tbody tr.ant-table-row') as HTMLElement
    expect(row.querySelector('[data-testid="parent-version"]')).toHaveTextContent('父版本未知')
  })
})

describe('Versions 详情并发（t522）', () => {
  it('同一行的详情与数据乱序返回：后发的数据响应不许被先发的详情响应清掉', async () => {
    // 同一行的两只动作键不同 ⇒ 忙态不互斥（disabled 只挡「别的行」）。
    // 详情后回时，旧实现 setDetailItems([]) 会把已经拿到的数据条目清空。
    let resolveDetail!: (value: unknown) => void
    spies.getVersion
      .mockReturnValueOnce(
        new Promise((resolve) => {
          resolveDetail = resolve
        }),
      )
      .mockResolvedValueOnce({
        version_id: 'v-1',
        label: '首版',
        description: 'd',
        created_at: 't',
        item_count: 12,
        metadata: {},
      })
    let resolveData!: (value: unknown) => void
    spies.getVersionData.mockReturnValueOnce(
      new Promise((resolve) => {
        resolveData = resolve
      }),
    )

    render(<Versions />)
    await waitFor(() => expect(screen.getByText('首版')).toBeInTheDocument())
    fireEvent.click(screen.getAllByRole('button', { name: /详\s*情/ })[0])
    fireEvent.click(screen.getAllByRole('button', { name: /数\s*据/ })[0])

    // 后发的「数据」先回，先发的「详情」后回
    await act(async () => {
      resolveData({ items: [{ instruction: '租房押金多少', input: '', output: '押金一个月' }] })
    })
    expect(await screen.findByText('租房押金多少')).toBeInTheDocument()
    await act(async () => {
      resolveDetail({
        version_id: 'v-1',
        label: '首版',
        description: 'd',
        created_at: 't',
        item_count: 12,
        metadata: {},
      })
    })

    expect(screen.queryByText('租房押金多少')).toBeInTheDocument()
  })
})

describe('Versions 当前版本', () => {
  it('历史里最新一条 create/rollback 指向的版本打「当前版本」标并禁用删除', async () => {
    render(<Versions />)

    // 桩历史最新一条是 create v-1 ⇒ v-1 就是当前版本
    await waitFor(() => expect(screen.getByText('当前版本')).toBeInTheDocument())
    const rows = document.querySelectorAll('tbody tr.ant-table-row')
    expect(rows[0].textContent).toContain('当前版本')
    const delBtn = Array.from(rows[0].querySelectorAll('button')).find((b) =>
      b.textContent?.includes('删除'),
    ) as HTMLButtonElement
    expect(delBtn.disabled).toBe(true)
    // 非当前版本那行不打标、删除仍可用（在 Popconfirm 里）
    expect(rows[1].textContent).not.toContain('当前版本')
  })

  it('current 字段与历史推导不一致时以 current 为准', async () => {
    // 历史推导会说 v-1（桩历史首条 create v-1），但后端明确说 v-2 才是当前版本
    spies.getVersions.mockResolvedValueOnce({
      versions: [
        {
          version_id: 'v-1',
          label: '首版',
          description: 'd',
          created_at: 't',
          item_count: 12,
          current: false,
        },
        {
          version_id: 'v-2',
          label: '次版',
          description: 'e',
          created_at: 't2',
          item_count: 20,
          current: true,
        },
      ],
    })

    render(<Versions />)

    await waitFor(() => expect(screen.getByText('当前版本')).toBeInTheDocument())
    const rows = document.querySelectorAll('tbody tr.ant-table-row')
    expect(rows[0].textContent).not.toContain('当前版本')
    expect(rows[1].textContent).toContain('当前版本')
    // 字段在就是权威来源：不该再为兜底去读历史
    expect(spies.getVersionHistory).not.toHaveBeenCalled()
  })
})

describe('Versions 创建版本', () => {
  it('未选文件就确定得到 warning，不调服务层', async () => {
    render(<Versions />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    fireEvent.click(screen.getByRole('button', { name: /创建版本/ }))
    // 弹窗的确定按钮
    fireEvent.click(screen.getByRole('button', { name: /OK|确定/ }))

    await waitFor(() => expect(document.body.textContent).toContain('请选择文件'))
    expect(spies.createVersion).not.toHaveBeenCalled()
  })

  it('选文件后 createVersion 收到（文件, 标签, 描述）', async () => {
    render(<Versions />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    fireEvent.click(screen.getByRole('button', { name: /创建版本/ }))

    // Modal 渲进 document.body 的 portal，不在 render 容器内 ⇒ 用 document 查询
    const fileSelect = await screen.findByRole('combobox')
    fireEvent.change(fileSelect, { target: { value: 'seed.json' } })
    const labelInput = document.querySelector('input[placeholder="例如: v1.0"]') as HTMLInputElement
    fireEvent.change(labelInput, { target: { value: 'v1.0' } })
    const descInput = document.querySelector('textarea') as HTMLTextAreaElement
    fireEvent.change(descInput, { target: { value: '初始快照' } })

    fireEvent.click(screen.getByRole('button', { name: /OK|确定/ }))

    await waitFor(() =>
      expect(spies.createVersion).toHaveBeenCalledWith('seed.json', 'v1.0', '初始快照'),
    )
  })
})

describe('Versions 对比', () => {
  it('选两个版本后 diffVersions 被调用并渲染三个计数', async () => {
    spies.diffVersions.mockResolvedValue({
      version1: 'v-1',
      version2: 'v-2',
      added_count: 8,
      removed_count: 2,
      modified_count: 3,
    })

    render(<Versions />)

    await waitFor(() => expect(screen.getByText('首版')).toBeInTheDocument())
    fireEvent.click(screen.getByRole('button', { name: /版本对比/ }))

    const selects = await screen.findAllByRole('combobox')
    // 对比弹窗里两个原生 select
    fireEvent.change(selects[0], { target: { value: 'v-1' } })
    fireEvent.change(selects[1], { target: { value: 'v-2' } })
    fireEvent.click(screen.getByRole('button', { name: /OK|确定/ }))

    await waitFor(() => expect(spies.diffVersions).toHaveBeenCalledWith('v-1', 'v-2'))
    expect(await screen.findByText('8')).toBeInTheDocument()
    expect(screen.getByText('对比结果')).toBeInTheDocument()
  })

  it('改了下拉就清掉上一次的对比结果，不把旧计数挂在新选择下', async () => {
    spies.diffVersions.mockResolvedValue({
      version1: 'v-1',
      version2: 'v-2',
      added_count: 8,
      removed_count: 2,
      modified_count: 3,
    })

    render(<Versions />)

    await waitFor(() => expect(screen.getByText('首版')).toBeInTheDocument())
    fireEvent.click(screen.getByRole('button', { name: /版本对比/ }))

    const selects = await screen.findAllByRole('combobox')
    fireEvent.change(selects[0], { target: { value: 'v-1' } })
    fireEvent.change(selects[1], { target: { value: 'v-2' } })
    fireEvent.click(screen.getByRole('button', { name: /OK|确定/ }))
    expect(await screen.findByText('对比结果')).toBeInTheDocument()

    // 换比较对象：结果属于上一对，必须消失
    fireEvent.change(selects[1], { target: { value: 'v-1' } })
    await waitFor(() => expect(screen.queryByText('对比结果')).not.toBeInTheDocument())
  })

  it('对比请求在途时换了选择：停掉 loading，迟到的旧响应也不得把结果卡挂回来', async () => {
    type DiffResult = {
      version1: string
      version2: string
      added_count: number
      removed_count: number
      modified_count: number
    }
    let resolveDiff!: (value: DiffResult) => void
    spies.diffVersions.mockImplementation(
      () =>
        new Promise<DiffResult>((resolve) => {
          resolveDiff = resolve
        }),
    )

    render(<Versions />)

    await waitFor(() => expect(screen.getByText('首版')).toBeInTheDocument())
    fireEvent.click(screen.getByRole('button', { name: /版本对比/ }))
    const selects = await screen.findAllByRole('combobox')
    fireEvent.change(selects[0], { target: { value: 'v-1' } })
    fireEvent.change(selects[1], { target: { value: 'v-2' } })
    const okButton = screen.getByRole('button', { name: /OK|确定/ })
    fireEvent.click(okButton)
    await waitFor(() => expect(spies.diffVersions).toHaveBeenCalledWith('v-1', 'v-2'))
    expect(okButton).toHaveClass('ant-btn-loading')

    // 请求还没回来就换了比较对象：这一对已经作废，转圈也得停
    fireEvent.change(selects[1], { target: { value: 'v-1' } })
    expect(okButton).not.toHaveClass('ant-btn-loading')
    await act(async () => {
      resolveDiff({
        version1: 'v-1',
        version2: 'v-2',
        added_count: 8,
        removed_count: 2,
        modified_count: 3,
      })
    })

    expect(screen.queryByText('对比结果')).not.toBeInTheDocument()
    expect(screen.queryByText('8')).not.toBeInTheDocument()
  })

  it('对比请求在途时关掉弹窗：迟到的响应不得留在状态里，重新打开仍是干净的空态', async () => {
    type DiffResult = {
      version1: string
      version2: string
      added_count: number
      removed_count: number
      modified_count: number
    }
    let resolveDiff!: (value: DiffResult) => void
    spies.diffVersions.mockImplementation(
      () =>
        new Promise<DiffResult>((resolve) => {
          resolveDiff = resolve
        }),
    )

    render(<Versions />)

    await waitFor(() => expect(screen.getByText('首版')).toBeInTheDocument())
    fireEvent.click(screen.getByRole('button', { name: /版本对比/ }))
    const selects = await screen.findAllByRole('combobox')
    fireEvent.change(selects[0], { target: { value: 'v-1' } })
    fireEvent.change(selects[1], { target: { value: 'v-2' } })
    fireEvent.click(screen.getByRole('button', { name: /OK|确定/ }))
    await waitFor(() => expect(spies.diffVersions).toHaveBeenCalledWith('v-1', 'v-2'))

    // 请求还在途就关掉弹窗：这次对比已经被放弃
    fireEvent.click(screen.getByRole('button', { name: /Cancel|取消/ }))
    await act(async () => {
      resolveDiff({
        version1: 'v-1',
        version2: 'v-2',
        added_count: 8,
        removed_count: 2,
        modified_count: 3,
      })
    })

    // 重新打开：不得顶着上一次的结果卡
    fireEvent.click(screen.getByRole('button', { name: /版本对比/ }))
    await screen.findAllByRole('combobox')
    expect(screen.queryByText('对比结果')).not.toBeInTheDocument()
    expect(screen.queryByText('8')).not.toBeInTheDocument()
  })

  it('渲染逐条差异摘要，被截断时提示仅显示前 N 条', async () => {
    spies.diffVersions.mockResolvedValue({
      version1: 'v-1',
      version2: 'v-2',
      added_count: 3,
      removed_count: 0,
      modified_count: 0,
      added_items: [
        { instruction: '问题一', output: '答案一' },
        { instruction: '问题二', output: '答案二' },
      ],
      removed_items: [],
      modified_items: [],
    })

    render(<Versions />)

    await waitFor(() => expect(screen.getByText('首版')).toBeInTheDocument())
    fireEvent.click(screen.getByRole('button', { name: /版本对比/ }))

    const selects = await screen.findAllByRole('combobox')
    fireEvent.change(selects[0], { target: { value: 'v-1' } })
    fireEvent.change(selects[1], { target: { value: 'v-2' } })
    fireEvent.click(screen.getByRole('button', { name: /OK|确定/ }))

    await waitFor(() => expect(spies.diffVersions).toHaveBeenCalledWith('v-1', 'v-2'))
    // 摘要逐条渲染（身份键 instruction + output 摘录）
    expect(await screen.findByText('问题一')).toBeInTheDocument()
    expect(screen.getByText('答案二')).toBeInTheDocument()
    expect(screen.getAllByTestId('diff-item')).toHaveLength(2)
    // added_count=3 但只回了 2 条 ⇒ 必须提示被截断
    expect(screen.getByText('仅显示前 2 条（共 3 条）')).toBeInTheDocument()
  })
})

describe('Versions 详情/数据/操作历史（L211 接线）', () => {
  it('点详情：getVersion 被调用，metadata 以 JSON 渲出', async () => {
    render(<Versions />)
    await waitFor(() => expect(screen.getByText('首版')).toBeInTheDocument())

    fireEvent.click(screen.getAllByRole('button', { name: /详情/ })[0])

    await waitFor(() => expect(spies.getVersion).toHaveBeenCalledWith('v-1'))
    expect(await screen.findByTestId('version-metadata')).toHaveTextContent('"source": "seed.json"')
  })

  it('点数据：getVersionData 被调用，条目渲进表格', async () => {
    render(<Versions />)
    await waitFor(() => expect(screen.getByText('首版')).toBeInTheDocument())

    fireEvent.click(screen.getAllByRole('button', { name: /数据/ })[0])

    await waitFor(() => expect(spies.getVersionData).toHaveBeenCalledWith('v-1'))
    expect(await screen.findByText('租房押金多少')).toBeInTheDocument()
    expect(screen.getByText('押金一个月')).toBeInTheDocument()
  })

  it('操作历史：getVersionHistory(50) 被调用，行渲出操作/版本/详情 JSON', async () => {
    render(<Versions />)
    await waitFor(() => expect(screen.getByText('首版')).toBeInTheDocument())

    fireEvent.click(screen.getByRole('button', { name: /操作历史/ }))

    await waitFor(() => expect(spies.getVersionHistory).toHaveBeenCalledWith(50))
    expect(await screen.findByText('create')).toBeInTheDocument()
    // detail 渲的是 JSON.stringify 现量（冒号后无空格），不是格式化 JSON
    expect(screen.getByText(/"item_count":12/)).toBeInTheDocument()
  })

  it('操作历史行键取业务字段：同一页数据里无重复，且与渲染顺序无关', () => {
    const pageData = [
      {
        action: 'create',
        version_id: 'v-1',
        timestamp: '2026-12-16T22:00:00.000001',
        detail: {},
      },
      {
        action: 'rollback',
        version_id: 'v-1',
        timestamp: '2026-12-16T22:00:00.000002',
        detail: {},
      },
    ]
    // 同一页数据里键不重复（显式单参调用：不能把 map 的位置参数喂给行键函数）
    const keys = pageData.map((entry) => historyRowKey(entry))
    expect(new Set(keys).size).toBe(pageData.length)
    // 键跟着事件走，不跟着位置走：翻转顺序后同一事件仍是同一个键。
    // （换回 `(_, i) => String(i)` 时两次单参调用都拿到位置默认值 ⇒ 上面那条必红。）
    const reversedKeys = [...pageData].reverse().map((entry) => historyRowKey(entry))
    expect(reversedKeys).toEqual([...keys].reverse())
  })
})

describe('Versions 行内动作并发（忙态）', () => {
  it('同一行两只动作并发：先回的那只不许清掉另一只的 loading，也不许让它重复提交', async () => {
    // 缺陷形状：rowBusy 是单个字符串，四只行内动作的 finally 都 setRowBusy(null)。
    // 删除确认框的「确定」不受行按钮 loading 约束 ⇒ 删除与详情可同时在飞；
    // 详情先回就把删除的 loading 一起清掉 ⇒ 删除按钮提前可点、可重复提交。
    let resolveDetail!: (value: unknown) => void
    let resolveDelete!: (value: unknown) => void
    spies.getVersion.mockReturnValueOnce(
      new Promise((resolve) => {
        resolveDetail = resolve
      }),
    )
    spies.deleteVersion.mockReturnValueOnce(
      new Promise((resolve) => {
        resolveDelete = resolve
      }),
    )

    render(<Versions />)
    await waitFor(() => expect(screen.getByText('次版')).toBeInTheDocument())

    // 每次重新查 DOM：表格重渲染后不能拿旧节点。
    const rowButtons = () => {
      const row = document.querySelectorAll('tbody tr.ant-table-row')[1] as HTMLElement
      return Array.from(row.querySelectorAll('button'))
    }
    const findBtn = (text: string) =>
      rowButtons().find((button) => button.textContent?.includes(text)) as HTMLButtonElement

    // 先打开删除确认，再点同行的详情：两只动作同时在飞。
    fireEvent.click(findBtn('删除'))
    const firstConfirm = await screen.findByRole('button', { name: /OK|确定/ })
    fireEvent.click(findBtn('详情'))
    await waitFor(() => expect(spies.getVersion).toHaveBeenCalledWith('v-2'))
    fireEvent.click(firstConfirm)
    await waitFor(() => expect(spies.deleteVersion).toHaveBeenCalledWith('v-2'))

    // 详情先回：删除仍在飞。
    await act(async () => {
      resolveDetail({
        version_id: 'v-2',
        label: '次版',
        description: 'e',
        created_at: 't2',
        item_count: 20,
        metadata: {},
      })
    })

    // 删除按钮必须还带着 loading（旧实现已被详情的 finally 清掉）。
    expect(findBtn('删除').className).toContain('ant-btn-loading')
    // 再点也不能发出第二次删除请求。
    fireEvent.click(findBtn('删除'))
    const confirms = screen.queryAllByRole('button', { name: /OK|确定/ })
    if (confirms.length > 0) fireEvent.click(confirms[confirms.length - 1])
    await act(async () => {
      resolveDelete({ success: true })
    })
    expect(spies.deleteVersion).toHaveBeenCalledTimes(1)
  })
})

describe('Versions 列表刷新并发（乱序响应）', () => {
  it('迟到的旧列表响应不许覆盖新列表', async () => {
    // 缺陷形状：loadVersions 没有请求序号，每次刷新都直接 setVersions。
    // 回滚/删除/创建成功都会触发一次不 await 的刷新，两次刷新重叠时，
    // 先发出的旧请求后返回，会把新请求的列表盖回旧数据。
    render(<Versions />)
    await waitFor(() => expect(screen.getByText('次版')).toBeInTheDocument())

    let resolveOld!: (value: unknown) => void
    let resolveNew!: (value: unknown) => void
    spies.getVersions
      .mockReturnValueOnce(
        new Promise((resolve) => {
          resolveOld = resolve
        }),
      )
      .mockReturnValueOnce(
        new Promise((resolve) => {
          resolveNew = resolve
        }),
      )

    const rowButtons = () => {
      const row = document.querySelectorAll('tbody tr.ant-table-row')[1] as HTMLElement
      return Array.from(row.querySelectorAll('button'))
    }
    const findBtn = (text: string) =>
      rowButtons().find((button) => button.textContent?.includes(text)) as HTMLButtonElement
    const confirmRollback = async () => {
      const confirm = await screen.findByRole('button', { name: /OK|确定/ })
      fireEvent.click(confirm)
    }

    // 第一次回滚 → 刷新请求 A 挂起。
    fireEvent.click(findBtn('回滚'))
    await confirmRollback()
    await waitFor(() => expect(spies.getVersions).toHaveBeenCalledTimes(2))

    // 第二次回滚（A 在途但行内忙态已清）→ 刷新请求 B 挂起。
    fireEvent.click(findBtn('回滚'))
    await confirmRollback()
    await waitFor(() => expect(spies.getVersions).toHaveBeenCalledTimes(3))

    // 后发的新请求先回。
    await act(async () => {
      resolveNew({
        versions: [
          { version_id: 'v-9', label: '新列表', description: '', created_at: 't9', item_count: 1 },
        ],
      })
    })
    // 先发的旧请求迟到：不得把旧列表挂回来。
    await act(async () => {
      resolveOld({
        versions: [
          { version_id: 'v-1', label: '首版', description: 'd', created_at: 't', item_count: 12 },
          { version_id: 'v-2', label: '次版', description: 'e', created_at: 't2', item_count: 20 },
        ],
      })
    })

    expect(screen.getByText('新列表')).toBeInTheDocument()
    expect(screen.queryByText('次版')).not.toBeInTheDocument()
  })
})

/**
 * t462：列表加载失败的持久面与旧读数标记。
 * 改前 catch 里只有一句转瞬的 toast：旧表留在屏幕上却没有任何标记，
 * 首载失败则是空表 + toast，刷新入口也没有。
 */
describe('Versions 列表加载失败（t462）', () => {
  afterEach(() => {
    // clearAllMocks 不清实现：本族改过的实现要按格复原。
    spies.getVersions.mockResolvedValue({
      versions: [
        {
          version_id: 'v-1',
          label: '首版',
          description: 'd',
          created_at: 't',
          item_count: 12,
          parent_version: null,
        },
        {
          version_id: 'v-2',
          label: '次版',
          description: 'e',
          created_at: 't2',
          item_count: 20,
          parent_version: 'v-1',
        },
      ],
    })
    spies.deleteVersion.mockResolvedValue({ success: true })
  })

  it('首载失败显示持久错误面（带 detail 与重试），重试成功后消失', async () => {
    spies.getVersions.mockRejectedValueOnce({
      response: { status: 500, data: { detail: 'versions down' } },
    })

    render(<Versions />)

    expect(await screen.findByText('加载版本列表失败')).toBeInTheDocument()
    expect(screen.getByText('versions down')).toBeInTheDocument()
    // 首载失败没有旧读数：不得打「显示的是上次读数」。
    expect(screen.queryByText(/显示的是上次读数/)).not.toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /重\s*试/ }))
    await waitFor(() => expect(spies.getVersions).toHaveBeenCalledTimes(2))
    expect(await screen.findByText('首版')).toBeInTheDocument()
    await waitFor(() =>
      expect(screen.queryByText('加载版本列表失败')).not.toBeInTheDocument(),
    )
  })

  it('刷新失败时旧表保留并带旧读数标记，重试成功清除', async () => {
    render(<Versions />)
    await waitFor(() => expect(screen.getByText('首版')).toBeInTheDocument())

    // 删除成功会触发一次列表刷新；让这次刷新失败。
    spies.getVersions.mockRejectedValueOnce({
      response: { status: 500, data: { detail: 'refresh down' } },
    })
    const row = document.querySelectorAll('tbody tr.ant-table-row')[1] as HTMLElement
    const del = Array.from(row.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('删除'),
    )!
    fireEvent.click(del)
    fireEvent.click(await screen.findByRole('button', { name: /OK|确定/ }))

    expect(await screen.findByText('加载版本列表失败')).toBeInTheDocument()
    // 旧表没被清掉，且明确标明是旧读数。
    expect(screen.getByText('首版')).toBeInTheDocument()
    expect(screen.getByText(/显示的是上次读数/)).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /重\s*试/ }))
    await waitFor(() => expect(screen.queryByText(/显示的是上次读数/)).not.toBeInTheDocument())
    expect(screen.queryByText('加载版本列表失败')).not.toBeInTheDocument()
  })
})
