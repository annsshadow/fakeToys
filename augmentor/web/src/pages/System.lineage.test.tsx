// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * `System` 的数据集血缘面（L232：A279 第八批接线）
 *
 * 存在理由与 L229 / L230 / L231 那三份同构：Python 侧的 `test_lineage_wiring_l232.py` 只能
 * 证明**源码写了**那三个调用形状与那几句口径，证不出渲染面上真的看得见。这一份钉七件事：
 * ① 已登记数据集按服务端回的**原样**渲染，空描述与空标签各有可见占位（不是空白格）；
 * ② 图的三格计数按回显渲染，`issues` 非空时逐条列出 `type` 与 `message`；
 * ③ 登记的必填闸两路（无名称 / 无源文件）只给一句 warning、**不发请求**；
 * ④ 登记成功按 `(名称, 文件, { description, tags })` 发，标签那一格的中英文逗号都切成数组、
 *    空段被丢掉，回执里的 id 与条数出现在提示上，列表与图**都重取**；
 * ⑤ 白名单外被判 403 时，页面上是服务端那句判决原话，不是页面自己编的「失败了」；
 * ⑥ 血缘那一面取不到只降级自己（出现「已登记数据集未取到」），服务状态与备份面照常渲染；
 * ⑦ 六条实测过的**诚实口径**留在卡上（A306 覆盖并刷新 created_at、A307 只读端点建目录、
 *    A308 CLI 与端点的默认注册表已同源、A309 边建不出来且登记删不掉、A310 成环也报出来了、
 *    A312 写那一支挂 X-API-Key 而前端没有送头的通道）。
 *
 * 夹具里的 dataset_id、item_count、路径与时间戳逐字来自探针在真实端点上量到的回执
 * （`dsA` → `8c7f0201`、3 条；`dsB` → `0d2cace8`、1 条），不是编的。服务层用
 * `importOriginal` 做部分替身，`apiErrorDetail` 留真身，理由同前三份用例。
 */
import { afterEach, describe, expect, it, vi } from 'vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { message } from 'antd'

/** antd 的 `message.*` 回的是一个可 then 的关闭句柄；替身只需要一个哑值，`mockRestore` 收得掉 */
const DUMMY_MSG = (() => {}) as unknown as ReturnType<typeof message.warning>

/** 下拉当前显示的值（antd v5 把选中项文本放在 .ant-select-content[title]） */
const selectTitles = (container: HTMLElement) =>
  Array.from(container.querySelectorAll('.ant-select-content[title]')).map((node) =>
    node.getAttribute('title'),
  )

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

const fx = vi.hoisted(() => {
  const DS_A = {
    dataset_id: '8c7f0201',
    name: 'dsA',
    description: '',
    path: 'D:\\data\\ds_a.json',
    item_count: 3,
    created_at: '2026-10-11T18:52:23.772871',
    updated_at: '2026-10-11T18:52:23.772871',
    tags: [] as string[],
    metadata: {},
  }
  const DS_B = {
    ...DS_A,
    dataset_id: '0d2cace8',
    name: 'dsB',
    description: '描述B',
    path: 'D:\\data\\ds_b.json',
    item_count: 1,
    tags: ['t1', 't2'],
  }
  const LIST = { datasets: [DS_A, DS_B] }
  // 悬空边那一条 issue 的形状逐字抄自探针：`dependency` 里是 SDK 的五键，`message` 是
  // 服务端那句「目标数据集不存在: <id>」。
  const GRAPH_DANGLING = {
    nodes: [
      { id: '8c7f0201', name: 'dsA', item_count: 3 },
      { id: '0d2cace8', name: 'dsB', item_count: 1 },
    ],
    edges: [{ source: '8c7f0201', target: 'ghost12345', type: 'derived' }],
    issues: [
      {
        type: 'missing_target',
        dependency: {
          source_dataset: '8c7f0201',
          target_dataset: 'ghost12345',
          dependency_type: 'derived',
          description: '',
          created_at: '2026-10-11T18:52:23.854090',
        },
        message: '目标数据集不存在: ghost12345',
      },
    ],
  }
  const GRAPH_EMPTY = { nodes: [], edges: [], issues: [] }
  const REGISTER_OK = { ...DS_A, name: 'dsC', dataset_id: '183fb9f0', item_count: 7 }
  const FILES = { files: [{ name: 'ds_a.json', path: 'ds_a.json' }] }
  return {
    DS_A,
    DS_B,
    LIST,
    GRAPH_DANGLING,
    GRAPH_EMPTY,
    REGISTER_OK,
    FILES,
    spies: {} as Record<string, ReturnType<typeof vi.fn>>,
  }
})

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  const s = fx.spies
  s.getServiceStatus = vi.fn().mockResolvedValue({
    status: 'ok',
    version: '3.0.0',
    model_default: 'ernie',
    model_available: true,
    model_retry_count: 0,
    model_retry_wait_seconds: 0,
    dependencies: {
      installed: { pandas: true },
      missing: [],
      degraded_features: [],
      all_required_present: true,
      available_count: 1,
    },
  })
  s.getVectorStatus = vi.fn().mockResolvedValue({
    enabled: false,
    exists: false,
    count: 0,
    backend: 'faiss',
    dimension: 768,
    collection: 'augmentor',
    storage_dir: '',
  })
  s.listBackups = vi.fn().mockResolvedValue({ backups: [] })
  s.getBackupSourceCandidates = vi.fn().mockResolvedValue(fx.FILES)
  s.listDependencyDatasets = vi.fn().mockResolvedValue(fx.LIST)
  s.getDependencyGraph = vi.fn().mockResolvedValue(fx.GRAPH_EMPTY)
  // L236 起依赖诊断自取一面（与本页血缘那一族同名不同事）。不给回执 ⇒ 页面退回综合
  // 状态里那一份，本份用例的渲染结果与 L236 之前逐格相同
  s.systemDependencies = vi.fn()
  s.registerDependencyDataset = vi.fn().mockResolvedValue(fx.REGISTER_OK)
  // t12：建边与注销从「手敲 id」改成下拉/行内按钮后，这一份菜单要能观察这两只写入口
  s.addDependencyEdge = vi.fn().mockResolvedValue({
    edge: { source_dataset: '8c7f0201', target_dataset: '0d2cace8', dependency_type: 'derived' },
  })
  s.deleteDependencyDataset = vi.fn().mockResolvedValue({ deleted: true, dataset_id: '8c7f0201' })
  s.deleteDependencyEdge = vi.fn().mockResolvedValue({
    deleted: true,
    source_dataset: '8c7f0201',
    target_dataset: 'ghost12345',
  })
  return {
    ...actual,
    getServiceStatus: s.getServiceStatus,
    getVectorStatus: s.getVectorStatus,
    listBackups: s.listBackups,
    getBackupSourceCandidates: s.getBackupSourceCandidates,
    listDependencyDatasets: s.listDependencyDatasets,
    getDependencyGraph: s.getDependencyGraph,
    systemDependencies: s.systemDependencies,
    registerDependencyDataset: s.registerDependencyDataset,
    addDependencyEdge: s.addDependencyEdge,
    deleteDependencyDataset: s.deleteDependencyDataset,
    deleteDependencyEdge: s.deleteDependencyEdge,
  }
})

import System from './System'

const { LIST, GRAPH_DANGLING, GRAPH_EMPTY, REGISTER_OK, spies } = fx

afterEach(() => {
  cleanup()
  message.destroy()
  // `clearAllMocks` 不清实现，所以逐只把默认回执重新钉回去
  spies.listDependencyDatasets.mockClear().mockResolvedValue(LIST)
  spies.getDependencyGraph.mockClear().mockResolvedValue(GRAPH_EMPTY)
  spies.registerDependencyDataset.mockClear().mockResolvedValue(REGISTER_OK)
  spies.addDependencyEdge.mockClear().mockResolvedValue({
    edge: { source_dataset: '8c7f0201', target_dataset: '0d2cace8', dependency_type: 'derived' },
  })
  spies.deleteDependencyDataset
    .mockClear()
    .mockResolvedValue({ deleted: true, dataset_id: '8c7f0201' })
  spies.deleteDependencyEdge
    .mockClear()
    .mockResolvedValue({
      deleted: true,
      source_dataset: '8c7f0201',
      target_dataset: 'ghost12345',
    })
})

/** 等已登记数据集落地（挂载即取，所以只需等第一条的名字渲染出来） */
async function waitDatasets() {
  await waitFor(() => expect(spies.listDependencyDatasets).toHaveBeenCalled())
  expect(await screen.findByText('dsA')).toBeInTheDocument()
}

/**
 * 取某一格的**输入框**
 *
 * antd 的 AutoComplete 把 `aria-label` 同时挂在外层 div 与内层 input 上（L231 实测：
 * `getAllByLabelText` 回两个元素），所以按标签取会撞「多个匹配」。这里显式挑 INPUT。
 */
function inputOf(label: string): HTMLInputElement {
  const input = screen.getAllByLabelText(label).find((element) => element.tagName === 'INPUT')
  expect(input, `按 ${label} 取不到 INPUT`).toBeTruthy()
  return input as HTMLInputElement
}

describe('System 数据集血缘列表与图', () => {
  it('已登记数据集按回显原样渲染，空描述与空标签各有可见占位', async () => {
    render(<System />)
    await waitDatasets()
    expect(screen.getByText('dsB')).toBeInTheDocument()
    // 描述那一格：dsB 有值、dsA 是空串 ⇒ 空的那格要出占位，不能留白
    expect(screen.getByText('描述B')).toBeInTheDocument()
    expect(screen.getByText('（空）')).toBeInTheDocument()
    // 标签那一格：dsB 的两只标签渲成 Tag，dsA 无标签出占位
    expect(screen.getByText('t1')).toBeInTheDocument()
    expect(screen.getByText('t2')).toBeInTheDocument()
    expect(screen.getByText('（无）')).toBeInTheDocument()
    // 条数与服务端绝对路径照抄回显
    expect(screen.getByText('3')).toBeInTheDocument()
    expect(screen.getByText('D:\\data\\ds_a.json')).toBeInTheDocument()
  })

  it('图的三格计数按回显渲染，issues 非空时逐条列出 type 与 message', async () => {
    spies.getDependencyGraph.mockResolvedValue(GRAPH_DANGLING)
    render(<System />)
    await waitDatasets()
    await waitFor(() => expect(spies.getDependencyGraph).toHaveBeenCalled())
    expect(await screen.findByText('图中节点')).toBeInTheDocument()
    expect(screen.getByText('图中边')).toBeInTheDocument()
    expect(screen.getByText('校验问题')).toBeInTheDocument()
    // 悬空边那一条 issue 要带着服务端那句原话出现在页面上
    expect(await screen.findByText(/依赖关系上有 1 处问题/)).toBeInTheDocument()
    expect(screen.getByText('missing_target：目标数据集不存在: ghost12345')).toBeInTheDocument()
  })

  it('血缘那一面取不到只降级自己，服务状态与备份面照常渲染', async () => {
    spies.listDependencyDatasets.mockRejectedValue(new Error('boom'))
    spies.getDependencyGraph.mockRejectedValue(new Error('boom'))
    render(<System />)
    expect(await screen.findByText('已登记数据集未取到')).toBeInTheDocument()
    // 上面那两张卡不受影响：服务状态照渲，备份面那句白名单口径还在
    expect(screen.getByText('服务状态')).toBeInTheDocument()
    expect(screen.getByText('数据备份')).toBeInTheDocument()
  })
})

describe('System 血缘卡状态反馈（t72 审计）', () => {
  it('首载在途时是加载态，不提前报「已登记数据集未取到」', async () => {
    let release!: (value: { datasets: (typeof LIST)['datasets'] }) => void
    spies.listDependencyDatasets.mockReturnValue(
      new Promise((resolve) => {
        release = resolve
      }),
    )
    spies.getDependencyGraph.mockReturnValue(new Promise(() => {}))
    render(<System />)
    await waitFor(() => expect(spies.listDependencyDatasets).toHaveBeenCalled())
    // 还在飞：这不是失败，不许先亮警告
    expect(screen.queryByText('已登记数据集未取到')).not.toBeInTheDocument()
    release({ datasets: [fx.DS_A] })
    expect(await screen.findByText('dsA')).toBeInTheDocument()
  })

  it('校验问题很多时只展开前 20 条，其余给总数（不全量铺 DOM）', async () => {
    const base = GRAPH_DANGLING.issues[0]
    const manyIssues = Array.from({ length: 25 }, (_, i) => ({
      ...base,
      dependency: { ...base.dependency, target_dataset: `ghost${i}` },
      message: `目标数据集不存在: ghost${i}`,
    }))
    spies.getDependencyGraph.mockResolvedValue({ nodes: [], edges: [], issues: manyIssues })
    render(<System />)
    await waitDatasets()
    await waitFor(() => expect(spies.getDependencyGraph).toHaveBeenCalled())

    expect(await screen.findByText(/依赖关系上有 25 处问题/)).toBeInTheDocument()
    expect(screen.getAllByText(/目标数据集不存在: ghost/)).toHaveLength(20)
    expect(screen.getByText(/还有 5 条未展开/)).toBeInTheDocument()
  })
})

describe('System 登记数据集', () => {
  it('未填名称就点登记：只给一句 warning，不发请求', async () => {
    const warn = vi.spyOn(message, 'warning').mockImplementation(() => DUMMY_MSG)
    render(<System />)
    await waitDatasets()
    fireEvent.click(screen.getByLabelText('登记数据集'))
    expect(warn).toHaveBeenCalledWith('先填数据集名称——登记 id 只由名字算出来')
    expect(spies.registerDependencyDataset).not.toHaveBeenCalled()
    warn.mockRestore()
  })

  it('填了名称没填源文件：仍是 warning，不发请求', async () => {
    const warn = vi.spyOn(message, 'warning').mockImplementation(() => DUMMY_MSG)
    render(<System />)
    await waitDatasets()
    fireEvent.change(inputOf('数据集名称'), { target: { value: 'dsC' } })
    fireEvent.click(screen.getByLabelText('登记数据集'))
    expect(warn).toHaveBeenCalledWith('先填要登记的那份服务端数据文件')
    expect(spies.registerDependencyDataset).not.toHaveBeenCalled()
    warn.mockRestore()
  })

  it('填齐后按 (名称, 文件, { description, tags }) 发，逗号切成数组且空段被丢，回执报 id 与条数，列表与图都重取', async () => {
    const ok = vi.spyOn(message, 'success').mockImplementation(() => DUMMY_MSG)
    render(<System />)
    await waitDatasets()
    const before = spies.listDependencyDatasets.mock.calls.length
    const graphBefore = spies.getDependencyGraph.mock.calls.length

    fireEvent.change(inputOf('数据集名称'), { target: { value: 'dsC' } })
    fireEvent.change(inputOf('数据集源文件'), { target: { value: 'ds_a.json' } })
    fireEvent.change(inputOf('数据集描述'), { target: { value: '第三份' } })
    // 中英文逗号混着写、还带首尾空格与一个空段：切完必须是 ['t1','t2']，不许把空串送上去
    fireEvent.change(inputOf('数据集标签'), { target: { value: 't1， t2 ,, ' } })
    fireEvent.click(screen.getByLabelText('登记数据集'))

    await waitFor(() =>
      expect(spies.registerDependencyDataset).toHaveBeenCalledWith('dsC', 'ds_a.json', {
        description: '第三份',
        tags: ['t1', 't2'],
      }),
    )
    expect(ok).toHaveBeenCalledWith('已登记 dsC（183fb9f0，7 条）')
    // 登记成功后列表与图都要重取（不是只刷一边）
    await waitFor(() =>
      expect(spies.listDependencyDatasets.mock.calls.length).toBeGreaterThan(before),
    )
    await waitFor(() =>
      expect(spies.getDependencyGraph.mock.calls.length).toBeGreaterThan(graphBefore),
    )
    ok.mockRestore()
  })

  it('白名单外被判 403 时，页面上是服务端那句判决而不是「失败了」', async () => {
    const err = vi.spyOn(message, 'error').mockImplementation(() => DUMMY_MSG)
    spies.registerDependencyDataset.mockRejectedValue({
      response: { status: 403, data: { detail: '路径超出允许的数据目录范围' } },
    })
    render(<System />)
    await waitDatasets()
    fireEvent.change(inputOf('数据集名称'), { target: { value: 'dsC' } })
    fireEvent.change(inputOf('数据集源文件'), { target: { value: 'D:\\outside\\x.json' } })
    fireEvent.click(screen.getByLabelText('登记数据集'))
    await waitFor(() =>
      expect(err).toHaveBeenCalledWith(expect.stringContaining('路径超出允许的数据目录范围')),
    )
    err.mockRestore()
  })
})

/**
 * 在 `label` 那一只 Select 里挑一项（t12）
 *
 * 与 System.ops.test.tsx 的 pickOption 同构：按 aria-label 落到那一格自己的
 * `.ant-select`，只认还没被收起的下拉。建边入口现在只有下拉，没有手敲 id 的输入框。
 */
function pickOption(container: HTMLElement, label: string, optionLabel: string) {
  const holder = container.querySelector(`[aria-label="${label}"]`)
  expect(holder, `页面上没有「${label}」这一格`).toBeTruthy()
  const select = holder!.closest('.ant-select')
  expect(select, `「${label}」不是一只 Select`).toBeTruthy()
  fireEvent.mouseDown(select!)
  const dropdowns = document.querySelectorAll(
    '.ant-select-dropdown:not(.ant-select-dropdown-hidden)',
  )
  expect(dropdowns.length, `「${label}」的下拉没打开`).toBeGreaterThan(0)
  const option = Array.from(
    dropdowns[dropdowns.length - 1].querySelectorAll('.ant-select-item-option'),
  ).find((node) => node.textContent === optionLabel)
  expect(option, `下拉里没有「${optionLabel}」这一项`).toBeTruthy()
  fireEvent.click(option!)
}

describe('System 建边与注销（t12：从已登记数据集里选，不再手敲 id）', () => {
  it('源/目标/类型都从下拉里选，建边送两个 id 与所选类型，成功后清空选择并重取血缘', async () => {
    const ok = vi.spyOn(message, 'success').mockImplementation(() => DUMMY_MSG)
    const { container } = render(<System />)
    await waitDatasets()
    const dsBefore = spies.listDependencyDatasets.mock.calls.length
    const graphBefore = spies.getDependencyGraph.mock.calls.length

    pickOption(container, '源数据集', 'dsA（8c7f0201）')
    pickOption(container, '目标数据集', 'dsB（0d2cace8）')
    pickOption(container, '依赖类型', 'merged · 合并')
    fireEvent.click(screen.getByRole('button', { name: '建立依赖边' }))

    await waitFor(() =>
      expect(spies.addDependencyEdge).toHaveBeenCalledWith({
        sourceDataset: '8c7f0201',
        targetDataset: '0d2cace8',
        dependencyType: 'merged',
      }),
    )
    expect(ok).toHaveBeenCalledWith('依赖边已建立')
    // 建完列表与图都要重取（不是只刷一边）
    await waitFor(() =>
      expect(spies.listDependencyDatasets.mock.calls.length).toBeGreaterThan(dsBefore),
    )
    await waitFor(() =>
      expect(spies.getDependencyGraph.mock.calls.length).toBeGreaterThan(graphBefore),
    )
    // 成功后清空两个数据集选择（类型保留，方便连续建同类边）
    const selected = selectTitles(container)
    expect(selected).not.toContain('dsA（8c7f0201）')
    expect(selected).not.toContain('dsB（0d2cace8）')
    ok.mockRestore()
  })

  it('注册表为空时建边只提示，不发请求', async () => {
    spies.listDependencyDatasets.mockResolvedValue([])
    const warn = vi.spyOn(message, 'warning').mockImplementation(() => DUMMY_MSG)
    render(<System />)
    await waitFor(() => expect(spies.listDependencyDatasets).toHaveBeenCalled())

    fireEvent.click(screen.getByRole('button', { name: '建立依赖边' }))

    expect(warn).toHaveBeenCalledWith('先选源数据集和目标数据集')
    expect(spies.addDependencyEdge).not.toHaveBeenCalled()
    warn.mockRestore()
  })

  it('请求在途时按钮 loading，重复点击不会再发一次', async () => {
    let release!: (value: { edge: Record<string, unknown> }) => void
    spies.addDependencyEdge.mockReturnValue(
      new Promise((resolve) => {
        release = resolve
      }),
    )
    const { container } = render(<System />)
    await waitDatasets()
    pickOption(container, '源数据集', 'dsA（8c7f0201）')
    pickOption(container, '目标数据集', 'dsB（0d2cace8）')
    const button = screen.getByRole('button', { name: '建立依赖边' })

    fireEvent.click(button)
    await waitFor(() => expect(button.className).toContain('ant-btn-loading'))
    fireEvent.click(button)
    expect(spies.addDependencyEdge).toHaveBeenCalledTimes(1)

    release({ edge: {} })
    await waitFor(() => expect(button.className).not.toContain('ant-btn-loading'))
  })

  it('没选齐就不发请求；源与目标选成同一个也不发（自环）', async () => {
    const warn = vi.spyOn(message, 'warning').mockImplementation(() => DUMMY_MSG)
    const { container } = render(<System />)
    await waitDatasets()

    // 一个都没选
    fireEvent.click(screen.getByRole('button', { name: '建立依赖边' }))
    expect(warn).toHaveBeenCalledWith('先选源数据集和目标数据集')
    expect(spies.addDependencyEdge).not.toHaveBeenCalled()

    // 只选了源
    warn.mockClear()
    pickOption(container, '源数据集', 'dsA（8c7f0201）')
    fireEvent.click(screen.getByRole('button', { name: '建立依赖边' }))
    expect(warn).toHaveBeenCalledWith('先选源数据集和目标数据集')
    expect(spies.addDependencyEdge).not.toHaveBeenCalled()

    // 源与目标同一个：自环
    warn.mockClear()
    pickOption(container, '目标数据集', 'dsA（8c7f0201）')
    fireEvent.click(screen.getByRole('button', { name: '建立依赖边' }))
    expect(warn).toHaveBeenCalledWith('源数据集和目标数据集不能是同一个——那会形成自环')
    expect(spies.addDependencyEdge).not.toHaveBeenCalled()
    warn.mockRestore()
  })

  it('建边被拒时把服务端判决原话带出来，而不是只说「建边失败」', async () => {
    const err = vi.spyOn(message, 'error').mockImplementation(() => DUMMY_MSG)
    spies.addDependencyEdge.mockRejectedValue({
      response: { status: 400, data: { detail: 'dependency_type 不合法' } },
    })
    const { container } = render(<System />)
    await waitDatasets()
    pickOption(container, '源数据集', 'dsA（8c7f0201）')
    pickOption(container, '目标数据集', 'dsB（0d2cace8）')
    fireEvent.click(screen.getByRole('button', { name: '建立依赖边' }))
    await waitFor(() =>
      expect(err).toHaveBeenCalledWith(expect.stringContaining('dependency_type 不合法')),
    )
    // 失败不清选择：用户改一下类型就能重试，不该从头再选
    const selected = Array.from(container.querySelectorAll('.ant-select-content[title]')).map(
      (node) => node.getAttribute('title'),
    )
    expect(selected).toContain('dsA（8c7f0201）')
    expect(selected).toContain('dsB（0d2cace8）')
    err.mockRestore()
  })

  it('每一行都能直接注销：确认前不发，确认后按该行 id 注销并重取血缘', async () => {
    const ok = vi.spyOn(message, 'success').mockImplementation(() => DUMMY_MSG)
    render(<System />)
    await waitDatasets()
    const dsBefore = spies.listDependencyDatasets.mock.calls.length
    const graphBefore = spies.getDependencyGraph.mock.calls.length

    fireEvent.click(screen.getByRole('button', { name: '注销数据集 dsB' }))
    expect(spies.deleteDependencyDataset).not.toHaveBeenCalled()
    expect(await screen.findByText('注销后与它相连的边会一起清掉')).toBeInTheDocument()
    // 先取消：什么都不该发生（Popconfirm 的浮层仍挂在 DOM 里，只看有没有落请求）
    fireEvent.click(screen.getByRole('button', { name: /Cancel|取消/ }))
    await new Promise((resolve) => setTimeout(resolve, 0))
    expect(spies.deleteDependencyDataset).not.toHaveBeenCalled()
    // 再确认
    fireEvent.click(screen.getByRole('button', { name: '注销数据集 dsB' }))
    fireEvent.click(screen.getByRole('button', { name: /OK|确定/ }))

    await waitFor(() => expect(spies.deleteDependencyDataset).toHaveBeenCalledWith('0d2cace8'))
    await waitFor(() => expect(ok).toHaveBeenCalledWith('已注销（连边一起清掉）'))
    await waitFor(() =>
      expect(spies.listDependencyDatasets.mock.calls.length).toBeGreaterThan(dsBefore),
    )
    await waitFor(() =>
      expect(spies.getDependencyGraph.mock.calls.length).toBeGreaterThan(graphBefore),
    )
    ok.mockRestore()
  })

  it('注销已选中的数据集后，下拉值与内部选择一起清空（不留悬空 id）', async () => {
    const warn = vi.spyOn(message, 'warning').mockImplementation(() => DUMMY_MSG)
    const { container } = render(<System />)
    await waitDatasets()
    pickOption(container, '源数据集', 'dsA（8c7f0201）')
    pickOption(container, '目标数据集', 'dsB（0d2cace8）')
    // 注销后服务端列表里不再有 dsA（刷新拿到的是新列表）
    spies.listDependencyDatasets.mockResolvedValue({ datasets: [fx.DS_B] })

    fireEvent.click(screen.getByRole('button', { name: '注销数据集 dsA' }))
    fireEvent.click(screen.getByRole('button', { name: /OK|确定/ }))
    await waitFor(() => expect(spies.deleteDependencyDataset).toHaveBeenCalledWith('8c7f0201'))
    await waitFor(() => expect(screen.queryByText('dsA')).not.toBeInTheDocument())

    const selected = Array.from(container.querySelectorAll('.ant-select-content[title]')).map(
      (node) => node.getAttribute('title'),
    )
    expect(selected).not.toContain('dsA（8c7f0201）')
    expect(selected).not.toContain('8c7f0201')
    // 内部状态也失效了：只剩目标时建边只提示，不会拿已注销的 id 发请求
    fireEvent.click(screen.getByRole('button', { name: '建立依赖边' }))
    expect(warn).toHaveBeenCalledWith('先选源数据集和目标数据集')
    expect(spies.addDependencyEdge).not.toHaveBeenCalled()
    warn.mockRestore()
  })

  it('注销在途：同一行 loading、其它行 disabled', async () => {
    let release!: (value: { deleted: boolean; dataset_id: string }) => void
    spies.deleteDependencyDataset.mockReturnValue(
      new Promise((resolve) => {
        release = resolve
      }),
    )
    render(<System />)
    await waitDatasets()

    fireEvent.click(screen.getByRole('button', { name: '注销数据集 dsA' }))
    fireEvent.click(screen.getByRole('button', { name: /OK|确定/ }))
    expect(spies.deleteDependencyDataset).toHaveBeenCalledTimes(1)

    const rowButton = screen.getByRole('button', { name: '注销数据集 dsA' })
    await waitFor(() => expect(rowButton.className).toContain('ant-btn-loading'))
    expect(screen.getByRole('button', { name: '注销数据集 dsB' })).toBeDisabled()

    release({ deleted: true, dataset_id: '8c7f0201' })
    await waitFor(() => expect(rowButton.className).not.toContain('ant-btn-loading'))
  })

  it('两行确认框都开着时，第二行的确认不会再发一次 DELETE（单飞守卫真正生效）', async () => {
    let release!: (value: { deleted: boolean; dataset_id: string }) => void
    spies.deleteDependencyDataset.mockReturnValue(
      new Promise((resolve) => {
        release = resolve
      }),
    )
    render(<System />)
    await waitDatasets()

    // 同一行的 OK 在第一次点击后就随浮层关闭，第二次点根本到不了 onConfirm；
    // 两行各开一个确认框再依次确认，第二次确认才会真正进 handler，只有守卫能挡住
    fireEvent.click(screen.getByRole('button', { name: '注销数据集 dsA' }))
    fireEvent.click(screen.getByRole('button', { name: '注销数据集 dsB' }))
    const oks = screen.getAllByRole('button', { name: /OK|确定/ })
    expect(oks).toHaveLength(2)
    fireEvent.click(oks[0])
    fireEvent.click(oks[1])
    expect(spies.deleteDependencyDataset).toHaveBeenCalledTimes(1)

    release({ deleted: true, dataset_id: '8c7f0201' })
    await waitFor(() =>
      expect(screen.getByRole('button', { name: '注销数据集 dsA' }).className).not.toContain(
        'ant-btn-loading',
      ),
    )
  })

  it('注册表刷新失败（datasets 变 null）时保留已选，不被 prune 误清', async () => {
    const err = vi.spyOn(message, 'error').mockImplementation(() => DUMMY_MSG)
    const { container } = render(<System />)
    await waitDatasets()
    pickOption(container, '源数据集', 'dsA（8c7f0201）')
    pickOption(container, '目标数据集', 'dsB（0d2cace8）')

    const listBefore = spies.listDependencyDatasets.mock.calls.length
    spies.listDependencyDatasets.mockRejectedValue(new Error('registry down'))
    const card = screen.getByText('数据集血缘').closest('.ant-card') as HTMLElement
    // antd 按钮会在两字中文间插空格，loading 时名字还带 icon 的 aria-label，用正则匹配
    fireEvent.click(within(card).getByRole('button', { name: /刷\s*新/ }))
    await waitFor(() =>
      expect(spies.listDependencyDatasets.mock.calls.length).toBeGreaterThan(listBefore),
    )
    await waitFor(() => expect(err).toHaveBeenCalled())

    // 列表取失败时 prune 必须收手：下拉还显示原值，内部 state 也还可用
    expect(selectTitles(container)).toContain('dsA（8c7f0201）')
    fireEvent.click(screen.getByRole('button', { name: '建立依赖边' }))
    await waitFor(() =>
      expect(spies.addDependencyEdge).toHaveBeenCalledWith({
        sourceDataset: '8c7f0201',
        targetDataset: '0d2cace8',
        dependencyType: 'derived',
      }),
    )
    err.mockRestore()
  })

  it('注销成功但列表刷新失败时，已注销的 id 仍从下拉与内部状态清掉', async () => {
    const err = vi.spyOn(message, 'error').mockImplementation(() => DUMMY_MSG)
    const warn = vi.spyOn(message, 'warning').mockImplementation(() => DUMMY_MSG)
    const { container } = render(<System />)
    await waitDatasets()
    pickOption(container, '源数据集', 'dsA（8c7f0201）')
    pickOption(container, '目标数据集', 'dsB（0d2cace8）')

    const listBefore = spies.listDependencyDatasets.mock.calls.length
    // 注销成功，但紧接着的重取失败：prune 拿不到列表，清空只能来自注销成功后的立即清理
    spies.listDependencyDatasets.mockRejectedValue(new Error('registry down'))
    fireEvent.click(screen.getByRole('button', { name: '注销数据集 dsA' }))
    fireEvent.click(screen.getByRole('button', { name: /OK|确定/ }))
    await waitFor(() =>
      expect(spies.listDependencyDatasets.mock.calls.length).toBeGreaterThan(listBefore),
    )
    await waitFor(() => expect(err).toHaveBeenCalled())

    expect(selectTitles(container)).not.toContain('dsA（8c7f0201）')
    fireEvent.click(screen.getByRole('button', { name: '建立依赖边' }))
    expect(warn).toHaveBeenCalledWith('先选源数据集和目标数据集')
    expect(spies.addDependencyEdge).not.toHaveBeenCalled()
    err.mockRestore()
    warn.mockRestore()
  })

  it('注销确认框的按钮是原生 button 且可聚焦（Enter 激活属浏览器默认行为）', async () => {
    render(<System />)
    await waitDatasets()
    fireEvent.click(screen.getByRole('button', { name: '注销数据集 dsA' }))
    const ok = await screen.findByRole('button', { name: /OK|确定/ })
    ok.focus()
    expect(ok).toHaveFocus()
    expect(ok.tagName).toBe('BUTTON')
  })

  it('注销被拒时把服务端原话带出来', async () => {
    const err = vi.spyOn(message, 'error').mockImplementation(() => DUMMY_MSG)
    spies.deleteDependencyDataset.mockRejectedValue({
      response: { status: 401, data: { detail: '缺少或无效的 X-API-Key' } },
    })
    render(<System />)
    await waitDatasets()
    fireEvent.click(screen.getByRole('button', { name: '注销数据集 dsA' }))
    fireEvent.click(screen.getByRole('button', { name: /OK|确定/ }))
    await waitFor(() => expect(spies.deleteDependencyDataset).toHaveBeenCalledWith('8c7f0201'))
    await waitFor(() =>
      expect(err).toHaveBeenCalledWith(expect.stringContaining('缺少或无效的 X-API-Key')),
    )
    err.mockRestore()
  })

  it('源数据集下拉可用键盘打开并选中（jsdom 能覆盖的键盘路径）', async () => {
    const { container } = render(<System />)
    await waitDatasets()
    const input = container.querySelector('[aria-label="源数据集"]') as HTMLInputElement

    input.focus()
    // rc-select 的键位判定读的是 keyCode/which（React 合成事件），只给 key 不够
    fireEvent.keyDown(input, { key: 'ArrowDown', keyCode: 40, which: 40 })
    fireEvent.keyDown(input, { key: 'Enter', keyCode: 13, which: 13 })

    await waitFor(() =>
      expect(
        container
          .querySelector('[aria-label="源数据集"]')
          ?.closest('.ant-select')
          ?.querySelector('.ant-select-content')
          ?.getAttribute('title'),
      ).toBe('dsA（8c7f0201）'),
    )
  })
})

describe('System 血缘卡的诚实口径', () => {
  it('关键业务约束保留在卡上，审计过程话术不堆在界面上', async () => {
    render(<System />)
    await waitDatasets()
    expect(screen.getByText(/md5\(名称\) 前 8 位/s)).toBeInTheDocument()
    expect(screen.getByText(/同名再登记回 409/s)).toBeInTheDocument()
    expect(screen.getByText(/描述与标签随登记持久化/s)).toBeInTheDocument()
    expect(screen.getAllByText(/白名单外 403/s).length).toBeGreaterThan(0)
    expect(screen.getByText(/数据文件的顶层必须是 JSON 数组|顶层非 JSON 数组 400/s)).toBeInTheDocument()
    // t197 ②：注册表落点、CLI 与 SDK 默认差异、只读端点不建目录，至少留一句
    expect(screen.getByText(/registry_path 由服务端定/s)).toBeInTheDocument()
    expect(screen.getByText(/只读端点不建目录/s)).toBeInTheDocument()
    expect(screen.getByText(/依赖成环（cycle）/s)).toBeInTheDocument()
    expect(screen.getByText(/为 0 才表示无问题/s)).toBeInTheDocument()
    // 与 Python 守卫 test_api_key_channel_l233.py:329 同一口径：三张含挂门禁写操作的卡各指一次
    expect(screen.getAllByText(/配置管理 → 写操作鉴权/s)).toHaveLength(3)
    expect(screen.getByText(/错误体统一是一句中文/s)).toBeInTheDocument()
    // 历史审计编号不再堆在界面上
    const lineageCard = screen.getByText('数据集血缘').closest('.ant-card')
    expect(lineageCard?.textContent).not.toMatch(/L338\/A309|A305|A307|A308|A311/)
  })
})

describe('System 血缘边的删除闭环与图失败态', () => {
  it('边列表的删除经二次确认调用 DELETE 端点并刷新图', async () => {
    spies.getDependencyGraph.mockResolvedValue(GRAPH_DANGLING)
    render(<System />)
    await waitDatasets()
    expect(await screen.findByText('ghost12345')).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: '删除依赖边 8c7f0201 -> ghost12345' }))
    fireEvent.click(await screen.findByRole('button', { name: '确认删除' }))

    await waitFor(() =>
      expect(spies.deleteDependencyEdge).toHaveBeenCalledWith({
        sourceDataset: '8c7f0201',
        targetDataset: 'ghost12345',
      }),
    )
    await waitFor(() => expect(spies.getDependencyGraph).toHaveBeenCalledTimes(2))
  })

  it('依赖图取数失败时在卡内报错，不静默显示「-」', async () => {
    spies.getDependencyGraph.mockRejectedValue(new Error('graph down'))
    render(<System />)
    await waitDatasets()
    expect(await screen.findByText('数据集依赖图未取到')).toBeInTheDocument()
    expect(screen.getAllByText('获取数据集依赖图失败').length).toBeGreaterThan(0)
  })
})

describe('System 血缘刷新请求序号（t582）', () => {
  it('挂载首取延迟回空表时，不覆盖登记成功后的新数据集', async () => {
    let releaseStale!: (value: { datasets: (typeof LIST)['datasets'] }) => void
    const stale = new Promise<{ datasets: (typeof LIST)['datasets'] }>((resolve) => {
      releaseStale = resolve
    })
    spies.listDependencyDatasets
      .mockReturnValueOnce(stale)
      .mockResolvedValue({ datasets: [...LIST.datasets, fx.REGISTER_OK] })

    render(<System />)
    await waitFor(() => expect(spies.listDependencyDatasets).toHaveBeenCalledTimes(1))
    // 首取还在飞时完成登记，登记后的刷新先回
    fireEvent.change(inputOf('数据集名称'), { target: { value: 'dsC' } })
    fireEvent.change(inputOf('数据集源文件'), { target: { value: 'ds_a.json' } })
    fireEvent.click(screen.getByLabelText('登记数据集'))
    expect(await screen.findByText('dsC')).toBeInTheDocument()
    await waitFor(() => expect(spies.listDependencyDatasets).toHaveBeenCalledTimes(2))

    // 挂载那次旧空表晚到：必须丢弃，不许把刚登记的结果回滚成空表
    await act(async () => {
      releaseStale({ datasets: [] })
    })
    expect(screen.getByText('dsC')).toBeInTheDocument()
    expect(screen.getByText('dsA')).toBeInTheDocument()
    expect(screen.queryByText('已登记数据集未取到')).not.toBeInTheDocument()
  })

  it('过期的依赖图响应晚到时，不覆盖更新的图快照', async () => {
    let releaseStale!: (value: typeof GRAPH_DANGLING) => void
    const stale = new Promise<typeof GRAPH_DANGLING>((resolve) => {
      releaseStale = resolve
    })
    spies.getDependencyGraph
      .mockReturnValueOnce(stale)
      .mockResolvedValue(GRAPH_EMPTY)

    render(<System />)
    await waitDatasets()
    fireEvent.change(inputOf('数据集名称'), { target: { value: 'dsC' } })
    fireEvent.change(inputOf('数据集源文件'), { target: { value: 'ds_a.json' } })
    fireEvent.click(screen.getByLabelText('登记数据集'))
    await waitFor(() => expect(spies.getDependencyGraph).toHaveBeenCalledTimes(2))
    await act(async () => {
      releaseStale(GRAPH_DANGLING)
    })
    expect(screen.queryByText('ghost12345')).not.toBeInTheDocument()
    expect(screen.queryByText(/依赖关系上有 1 处问题/)).not.toBeInTheDocument()
  })
})
