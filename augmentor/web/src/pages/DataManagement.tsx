// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { useState, useEffect, useCallback, useMemo, useRef, type ReactNode } from 'react'
import {
  Table,
  Button,
  Space,
  message,
  Modal,
  Input,
  Pagination,
  Upload,
  Card,
  Checkbox,
  InputNumber,
  Popconfirm,
  Tooltip,
  Alert,
  type TableColumnsType,
} from 'antd'
import {
  DownloadOutlined,
  DeleteOutlined,
  EditOutlined,
  UploadOutlined,
  PlayCircleOutlined,
} from '@ant-design/icons'
import {
  apiErrorDetail,
  bulkErrorDetail,
  isTimeoutError,
  getConfig,
  loadData,
  updateDataItem,
  deleteDataItem,
  exportData,
  uploadData,
  getDemoData,
  convertDataset,
  mergeDatasets,
  splitDataset,
  sampleDataset,
  aggregateDatasets,
  convertToRag,
  translateDataset,
} from '../services/api'
import { parsePageParam, useUrlState } from '../hooks/useUrlState'
import { useFileOptions } from '../hooks/useFileOptions'
import FileOptionsStatus from '../components/FileOptionsStatus'
import ResultError from '../components/ResultError'
import type {
  AggregateResponse,
  ConvertResponse,
  DataFileInfo,
  DataItem,
  MergeResponse,
  RagResponse,
  SampleResponse,
  SplitResponse,
  TranslateResponse,
} from '../types/api'

/**
 * 上传时可显式声明的源格式
 *
 * 这份字面量与 `augmentor/converter.py` 的 `INPUT_FORMAT_CHOICES` 必须**逐项相等**，
 * 由 `tests/unit/test_upload_declared_format_l92.py` 双向守卫（每轮 pytest 全量都跑得到）。
 * 放在页面而不是 api.ts：它是「用户在 UI 上能选什么」，不是服务层契约。
 * 空串那档（「自动」）不在这里，由 `<option value="">` 单独给。
 *
 * L229 起它同时是**转换卡「源格式」下拉**的清单：读边只有这一份权威。
 */
const UPLOAD_FORMAT_CHOICES = [
  'json',
  'jsonl',
  'csv',
  'tsv',
  'alpaca',
  'sharegpt',
  'chatml',
  'llama_factory',
  'vicuna',
  'belle',
  'excel',
  'xlsx',
  'xls',
]

/**
 * 转换卡「目标格式」下拉——与源格式那张表**不是同一份清单**
 *
 * 权威是 `augmentor/converter.py` 的 `OUTPUT_FORMAT_CHOICES`，由
 * `tests/unit/test_transform_wiring_l229.py` 逐项对账。差的那一个是 `xls`：读边认它
 * （openpyxl 读得了老 BIFF），写边**刻意不认**（写 `.xls` 会得到「扩展名是 xls、字节是
 * zip」的假容器），所以它只能出现在源下拉里。给 `target_format` 发 `xls` 的回执是 400，
 * 且 detail 里逐条列出这十二个合法目标——页面不必再自造一份解释。
 */
const CONVERT_TARGET_FORMATS = [
  'json',
  'jsonl',
  'csv',
  'tsv',
  'alpaca',
  'sharegpt',
  'chatml',
  'llama_factory',
  'vicuna',
  'belle',
  'excel',
  'xlsx',
]

/**
 * 采样卡的「方法」下拉——权威是 `augmentor/dataset_ops.py` 里 `sample()` 的分发那三支
 *
 * 由 `tests/unit/test_sample_aggregate_rag_wiring_l230.py` 用 AST 把分发里逐个字面量抓回来
 * 与本表**逐项相等**（含顺序）：加一支方法时两端必须一起动，否则那一支红。
 * 分岔的判据都写在卡上——同一个越界比例，三支的后果不一样（A292）。
 */
const SAMPLE_METHODS = ['random', 'systematic', 'stratified']

/**
 * 聚合卡的「策略」下拉——权威是 `augmentor/aggregator.py` 里 `aggregate()` 的分发那四支
 *
 * 同上，由 l230 的守卫用 AST 对账。`target_size` 那一格**只对 `weighted` 生效**，配其余三支
 * 完全空转（实测 `target_size=1` 配 union 仍交全量，A294），所以卡上把它标成加权专用。
 */
const AGGREGATE_STRATEGIES = ['union', 'intersection', 'weighted', 'consistent']

/**
 * RAG 卡的「格式」下拉——逐项等于 `augmentor/rag.py` 的 `SUPPORTED_FORMATS`
 *
 * 这一份只有三项（`llamaindex / langchain / custom`），与转换卡那两张格式表**毫无关系**：
 * 那边是数据容器格式，这边是检索库的记录格式。空串那档（「服务端默认」）不在这里，由
 * `<option value="">` 单独给——那一格读的是 `config.rag.default_format`。
 */
const RAG_FORMATS = ['llamaindex', 'langchain', 'custom']

/**
 * 列表单页的渲染窗口硬上限（t627）。
 *
 * 正常路径靠服务端分页（本页 pageSize 默认 20、分页器选项上限 100，后端
 * `/api/data/load` clamp 1000）把一次渲染压在百级；但 `dataSource` 完全信任后端
 * 返回的 `items` 条数，一旦后端异常回传超大列表（clamp 失效 / 内部直调 / 未来 bug），
 * antd Table 会一次渲染全部行——实测 10 万行直接打爆 4GB 堆（vitest worker exit 134）。
 * 这里给一次渲染套一个硬窗口：超出部分不进 DOM，避免不可恢复的卡死。
 * 200 > UI 可选上限 100，正常分页翻页不受影响。
 */
const LIST_RENDER_WINDOW = 200

/**
 * 文件类动作的统一闸：未选中文件时按钮禁用，并用 tooltip 说明为什么点不了
 *
 * 禁用态的按钮收不到鼠标事件（antd 的 Tooltip 因此不会触发），必须由这层
 * `span` 承接 hover；`blocked` 为假时 `title` 为 `undefined`，Tooltip 不渲染任何东西。
 * `hint` 供「另有前置条件」的动作复用（如聚合要先勾来源）。
 */
function FileGuard({
  blocked,
  hint = '先选择文件',
  children,
}: {
  blocked: boolean
  hint?: string
  children: ReactNode
}) {
  return (
    <Tooltip title={blocked ? hint : undefined}>
      <span style={{ display: 'inline-block' }}>{children}</span>
    </Tooltip>
  )
}

export default function DataManagement() {
  // t121：dataset/page 镜像到 URL 查询串（?dataset=...&page=...）：
  // 刷新、后退、收藏都能回到同一个视图；路由外（单测）url.active=false，全部 no-op。
  const url = useUrlState()
  const [selectedFile, setSelectedFile] = useState<string>(() => url.get('dataset') ?? '')
  // 刷新文件列表时按稳定键（文件名）保留用户的选择：loadFiles 也被上传成功复用，
  // 旧实现无条件 setSelectedFile(files[0]) 会把选择静默跳走（t516）。
  const selectedFileRef = useRef(selectedFile)
  useEffect(() => {
    selectedFileRef.current = selectedFile
  }, [selectedFile])
  const [data, setData] = useState<DataItem[]>([])
  /** `items` 每一行在盘上文件里的下标，写端点只认这一格（分页/搜索后与行号不等） */
  const [rowIndices, setRowIndices] = useState<number[]>([])
  const [total, setTotal] = useState(0)
  const [page, setPage] = useState(() => parsePageParam(url.get('page')))
  const [pageSize, setPageSize] = useState(20)
  const [search, setSearch] = useState('')
  // 写动作按动作键记账（t583）：8 张变换/翻译写卡与演示数据各占一格，快请求先回只删
  // 自己那格，不清掉仍在飞的慢动作（尤其是按 token 计费的翻译）的 loading。
  const busyRef = useRef<Set<string>>(new Set())
  const [busyActions, setBusyActions] = useState<ReadonlySet<string>>(new Set())
  const syncBusy = () => setBusyActions(new Set(busyRef.current))
  // 列表读自己的忙态（t488）：与写动作共用一只时，翻页/搜索的列表重取先回会把
  // 仍在飞的写动作的 loading 一起清掉（写按钮提前可点 ⇒ 可重复提交）。
  const [listLoading, setListLoading] = useState(false)
  // 主表取数失败时保留持久错误面与重试入口（t466）：失败即清掉上一份行与条数，
  // 避免表格顶着新文件名显示旧文件的数据；成功前不清 total，分页控件不闪断。
  const [dataError, setDataError] = useState<string | null>(null)
  const [uploading, setUploading] = useState(false)
  const [uploadFormat, setUploadFormat] = useState('')
  const [editModalVisible, setEditModalVisible] = useState(false)
  const [editingItem, setEditingItem] = useState<DataItem | null>(null)
  const [editingIndex, setEditingIndex] = useState(-1)
  // 编辑弹窗的保存中状态：没有它时连点「确定」会重复提交同一条
  const [savingEdit, setSavingEdit] = useState(false)
  // 文件类动作（转换/合并/分割/采样/聚合/RAG/翻译/导出）都只对「选中的那一份」有意义：
  // 没选中时禁用并提示，而不是让按钮点下去再报「需要选中源文件」。
  const noFileSelected = !selectedFile

  // t235：文件列表统一走三态取数（loading/error/空态指引 + 刷新）。
  // 成功后的选择维护沿用 t516/t121 的既有逻辑；它必须在取数落地后才跑，
  // 所以挂在 onLoaded 上而不是再抄一份。
  const handleFilesLoaded = useCallback((list: DataFileInfo[]) => {
    const current = selectedFileRef.current
    if (!current) {
      // 首次进入（或本来就没选）：沿用旧口径，默认选第一份。
      if (list.length > 0) {
        setSelectedFile(list[0].name)
        // 程序性选中不占历史：replace，避免用户按一次后退才真正离开本页（t121）。
        url.set({ dataset: list[0].name }, { replace: true })
      }
      return
    }
    // 选中的文件还在就保持不动：刷新列表可能只是多了新产物，不是丢了选择。
    if (list.some((file) => file.name === current)) return
    // 真的没了：清空并明说，别让表格继续显示一份盘上已不存在的文件。
    message.warning(`选中的文件「${current}」已不在列表里，已清空选择`)
    setSelectedFile('')
    setData([])
    setRowIndices([])
    setTotal(0)
    setDataError(null)
    // 地址栏里的 dataset 也必须跟着清，否则刷新后又把死文件名带回来（t121）。
    url.set({ dataset: null }, { replace: true })
    // url 的 get/set 每次 location 变化都是新对象；放进依赖会让本回调在每次
    // 地址栏更新后换身份、连带重跑文件列表请求（t121 实测的循环）。这里只借用其稳定语义。
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])
  // 名字仍叫 loadFiles：上传/转换等 8 处成功回调复用它，语义就是「刷新文件列表」。
  const {
    files,
    loading: filesLoading,
    error: filesError,
    reload: loadFiles,
  } = useFileOptions({ onLoaded: handleFilesLoaded })

  // 多数据目录下的同名文件：后端按白名单根目录顺序解析裸文件名，只有排在最前面的
  // 那一份可被加载/编辑/删除。其余同名项不可选，若继续列成独立选项，用户会以为
  // 选中了第二份，实际操作的仍是第一份（t575）。这里按出现顺序去重并汇总冲突用于提示。
  const { selectableFiles, duplicateNameCounts } = useMemo(() => {
    const counts = new Map<string, number>()
    for (const file of files) counts.set(file.name, (counts.get(file.name) ?? 0) + 1)
    const seen = new Set<string>()
    const kept: DataFileInfo[] = []
    for (const file of files) {
      if (seen.has(file.name)) continue
      seen.add(file.name)
      kept.push(file)
    }
    return {
      selectableFiles: kept,
      duplicateNameCounts: [...counts.entries()].filter(([, count]) => count > 1),
    }
  }, [files])

  // 列表请求序号：切文件 / 翻页 / 搜索时，先发后到的旧响应不能覆盖新结果
  // （同一类竞态在共享组件 DataList 里由 previewSeq 守着，这一页自己那份列表也要守）。
  const listSeq = useRef(0)
  // 列表是否已经真实取回过一次：clamp 必须等它，否则深链 ?page=2 在首个响应
  // 回来前（total=0 ⇒ maxPage=1）就被拉回第 1 页（t121）。用 state 而不是 ref：
  // 首个响应里 total 可能与初始值一样推出同一个 maxPage，ref 不会触发 effect 重跑，
  // 越界页就永远卡着（浏览器实测 second.json?page=2 只发了一次 page=2 请求）。
  const [listLoaded, setListLoaded] = useState(false)

  const loadDataList = useCallback(async () => {
    const seq = ++listSeq.current
    setListLoading(true)
    setDataError(null)
    try {
      const result = await loadData(selectedFile, page, pageSize, search)
      if (seq !== listSeq.current) return
      setListLoaded(true)
      setData(result.items)
      setRowIndices(result.indices)
      setTotal(result.total)
    } catch (err) {
      if (seq === listSeq.current) {
        setData([])
        setRowIndices([])
        setTotal(0)
        setDataError(apiErrorDetail(err, '加载数据失败'))
        setListLoaded(false)
      }
    } finally {
      if (seq === listSeq.current) setListLoading(false)
    }
  }, [selectedFile, page, pageSize, search])

  useEffect(() => {
    if (selectedFile) {
      loadDataList()
    }
  }, [selectedFile, loadDataList])

  // 页码越界（删掉最后一页最后一条 / 每页条数改大 / 总量缩水）时回到有效页：
  // 否则请求打到一个不存在的页，表格变空而用户不知道要手动点回去（T119）。
  const maxPage = Math.max(1, Math.ceil(total / pageSize))
  useEffect(() => {
    // 首个响应回来前不动：深链页码还没被证实越界（见 listLoaded 注释）。
    if (!listLoaded) return
    if (page > maxPage) {
      setPage(maxPage)
      // clamp 是纠正不是操作：replace，别在历史里留下一个不存在的页（t121）。
      url.set({ page: maxPage === 1 ? null : maxPage }, { replace: true })
    }
  }, [page, maxPage, url, listLoaded])

  // 后退 / 前进 / 手改地址栏：URL 是外部权威，把 dataset/page 拉回 state。
  // 只在真连着 URL 时生效；写入方（下面的 select/分页/loadFiles）已经先改了 state，
  // 这里读到同值就什么都不做，不会来回打架（t121）。
  useEffect(() => {
    if (!url.active) return
    const dataset = url.get('dataset') ?? ''
    const nextPage = parsePageParam(url.get('page'))
    setSelectedFile((prev) => (prev === dataset ? prev : dataset))
    setPage((prev) => (prev === nextPage ? prev : nextPage))
  }, [url])

  // 正在导出的「格式:动作」键集合：ref 权威 + state 渲染派生。
  // 交叉导出时先回的一只只删自己那格，不清掉另一格式的 loading。
  const exportingRef = useRef<Set<string>>(new Set())
  const [exportingActions, setExportingActions] = useState<ReadonlySet<string>>(new Set())
  const syncExporting = () => setExportingActions(new Set(exportingRef.current))
  const exportKey = (format: string) => `${format}:export`

  const handleExport = async (format: string) => {
    const key = exportKey(format)
    if (exportingRef.current.has(key)) return
    exportingRef.current.add(key)
    syncExporting()
    try {
      await exportData(selectedFile, './exports', [format])
      message.success(`导出为 ${format} 格式成功`)
    } catch (err) {
      message.error(bulkErrorDetail(err, '导出失败'))
    } finally {
      exportingRef.current.delete(key)
      syncExporting()
    }
  }

  /**
   * `format` 默认取页面上的声明值，演示数据那一条会显式传 `json`
   *
   * 两条口径在这里交汇，都得留着：
   * - 声明值来自 `uploadFormat`，因为后端「显式声明 > 扩展名」，而 `<input type=file>`
   *   给不了内容类型之外的信息（无扩展名、扩展名与内容不符都要靠这一格救）；
   * - 调用它的地方必须是 `beforeUpload={(file) => handleUpload(file)}`，不能直接
   *   `beforeUpload={handleUpload}`：antd 把 `fileList` 作为**第二个**实参传给
   *   `beforeUpload`，直传会把这个数组当成格式声明发出去。
   */
  const handleUpload = async (file: File, format = uploadFormat) => {
    // t128：上传前用 file.size 预检 —— 超限就地给可读提示，不先把整包发出去再收 413。
    // 上限来自 GET /api/config 的只读 web 节；还没取到（null）就跳过，交给后端权威判据。
    if (maxUploadBytes !== null && file.size > maxUploadBytes) {
      // 与真实上传失败走同一只判决包装器：本地判词也按服务端的 detail 信封交出去，
      // 页面里不留一处裸 message.error（A162 的同构扫描）。
      const err = {
        response: {
          data: {
            detail:
              `文件 ${(file.size / 1024 / 1024).toFixed(1)} MiB 超过服务端上限 ` +
              `${(maxUploadBytes / 1024 / 1024).toFixed(1)} MiB（web.max_upload_bytes），已在上传前拦下`,
          },
        },
      }
      message.error(bulkErrorDetail(err, '上传失败'))
      return false
    }
    setUploading(true)
    try {
      await uploadData(file, format)
      message.success('上传成功')
      loadFiles()
    } catch (err) {
      message.error(bulkErrorDetail(err, '上传失败'))
      // 超时这一支要主动刷一次列表：客户端停止等待不等于服务端失败 —— 字节已被服务端取走
      // 时（axios 的 timeout 到期正是这种优雅关闭），实测服务端照样把整份文件落完
      // （`Temp/l99q/fin_after_drain_l99.py` 的 D 档；同一支的 E 档「交完立刻关闭」就**不**落）。
      // 不刷的话，用户看到的是一句「失败」加一份已经在盘上、列表里却没显示的数据。
      if (isTimeoutError(err)) loadFiles()
    } finally {
      setUploading(false)
    }
    return false
  }

  /**
   * 载入内置演示数据
   *
   * 走服务层而不是裸 `fetch('/api/demo/data')`：端点返回的是**裸数组**，
   * `getDemoData()` 已经把「解包 + 类型」都声明好了，这里只需再包成 `File`
   * 喂给 `uploadData`（上传端点只吃 multipart，不能直接收 JSON body）。
   */
  const handleLoadDemo = async () => {
    // 防重入：这颗按钮做的是「取演示数据 + 上传」两次写，有任何写动作在飞就不再放行。
    if (busyRef.current.size > 0) return
    busyRef.current.add('demo')
    syncBusy()
    try {
      const items = await getDemoData()
      const file = new File([JSON.stringify(items, null, 2)], 'demo_data.json', {
        type: 'application/json',
      })
      // 显式传 `json` 而不是用页面上的声明值：这份内容是我们自己序列化的，格式没有
      // 未知数；若跟着用户的下拉框走，选了 `csv` 的人一点「加载演示数据」就会收到
      // 一句「内容整份是 JSON，但按 csv 解析」——那是判据在替用户撒谎。
      await handleUpload(file, 'json')
    } catch (err) {
      message.error(apiErrorDetail(err, '加载演示数据失败'))
    } finally {
      busyRef.current.delete('demo')
      syncBusy()
    }
  }

  /**
   * 行号 → 盘上下标。
   *
   * 后端 `GET /api/data/load` 交回的是**过滤后切片**，而 `PUT /api/data/update`
   * 与 `DELETE /api/data/delete` 读的是整份文件 ⇒ antd 给的行号从来不是写端点的
   * 坐标（第 2 页第 1 行 = 行号 0，而盘上是第 21 条；`search` 生效时更是对不上号）。
   * 坐标由后端在同一把读闸里算好随 `indices` 一起交回，这里只做映射。
   */
  const absoluteIndex = (rowIndex: number) => rowIndices[rowIndex] ?? rowIndex

  /**
   * 行键 → 盘上下标。
   *
   * 理由同 `absoluteIndex`：渲染行号不是记录身份，盘上下标才是（且同一页内互不重复）。
   * WeakMap 按对象身份查，内容重复的行也是不同对象 ⇒ 不会撞键；兜底取负数，
   * 保证与真实下标不撞。
   */
  const rowKeyOf = useMemo(() => {
    const fileIndexByItem = new WeakMap<DataItem, number>()
    data.forEach((item, i) => fileIndexByItem.set(item, rowIndices[i] ?? -1 - i))
    return (item: DataItem) => String(fileIndexByItem.get(item))
  }, [data, rowIndices])

  const handleEdit = (item: DataItem, index: number) => {
    setEditingItem({ ...item })
    setEditingIndex(index)
    setEditModalVisible(true)
  }

  const handleSaveEdit = async () => {
    if (editingItem && editingIndex >= 0) {
      setSavingEdit(true)
      try {
        await updateDataItem(selectedFile, editingIndex, editingItem)
        message.success('保存成功')
        setEditModalVisible(false)
        loadDataList()
      } catch (err) {
        message.error(apiErrorDetail(err, '保存失败'))
      } finally {
        setSavingEdit(false)
      }
    }
  }

  const handleDelete = async (index: number) => {
    Modal.confirm({
      title: '确认删除',
      content: '确定要删除这条数据吗？',
      onOk: async () => {
        try {
          await deleteDataItem(selectedFile, index)
          message.success('删除成功')
          loadDataList()
        } catch (err) {
          message.error(apiErrorDetail(err, '删除失败'))
        }
      },
    })
  }

  // ---- L229 写盘型变换三张卡（A279 第五批接线）----
  // 初值逐个等于请求模型的默认（`target_format="jsonl"`、`source_format=None`、
  // `deduplicate=True`、`0.8/0.1/0.1`、`seed=None`、`stratify=False`、
  // `stratify_key="instruction"`、`shuffle=True`），由 l229 的守卫逐项对账；
  // `output_file` / `output_dir` 在契约里是必填，页面**不给默认**，空着就发不出去。
  const [convertTarget, setConvertTarget] = useState('jsonl')
  const [convertSource, setConvertSource] = useState('')
  const [convertOut, setConvertOut] = useState('')
  const [convertResult, setConvertResult] = useState<ConvertResponse | null>(null)
  const [mergeInputs, setMergeInputs] = useState<string[]>([])
  const [mergeOut, setMergeOut] = useState('')
  const [mergeDedup, setMergeDedup] = useState(true)
  const [mergeResult, setMergeResult] = useState<MergeResponse | null>(null)
  const [splitOutDir, setSplitOutDir] = useState('')
  const [trainRatio, setTrainRatio] = useState<number | null>(0.8)
  const [valRatio, setValRatio] = useState<number | null>(0.1)
  const [testRatio, setTestRatio] = useState<number | null>(0.1)
  const [splitSeed, setSplitSeed] = useState<number | null>(null)
  const [splitStratify, setSplitStratify] = useState(false)
  const [stratifyKey, setStratifyKey] = useState('instruction')
  const [splitShuffle, setSplitShuffle] = useState(true)
  const [splitResult, setSplitResult] = useState<SplitResponse | null>(null)

  const handleConvert = async () => {
    // 两个必填都要有：`input_file` 与 `output_file` 在契约里都没有默认，写哪儿由调用方点名。
    if (!selectedFile || !convertOut) {
      message.warning('格式转换需要选中源文件并点名输出文件名')
      return
    }
    if (busyRef.current.has('convert')) return
    busyRef.current.add('convert')
    syncBusy()
    try {
      // `convertSource` 是空串（「自动」）时服务层会把这一格整个丢掉，
      // 让「省略」与「显式声明」在 API 面上保持两种形状。
      setConvertResult(
        await convertDataset(selectedFile, convertOut, {
          targetFormat: convertTarget,
          sourceFormat: convertSource,
        }),
      )
      loadFiles()
    } catch (err) {
      message.error(apiErrorDetail(err, '格式转换失败'))
    } finally {
      busyRef.current.delete('convert')
      syncBusy()
    }
  }

  const handleMerge = async () => {
    if (!mergeInputs.length || !mergeOut) {
      message.warning('合并至少要勾一个输入文件并点名输出文件名')
      return
    }
    if (busyRef.current.has('merge')) return
    busyRef.current.add('merge')
    syncBusy()
    try {
      setMergeResult(await mergeDatasets(mergeInputs, mergeOut, { deduplicate: mergeDedup }))
      loadFiles()
    } catch (err) {
      message.error(apiErrorDetail(err, '合并失败'))
    } finally {
      busyRef.current.delete('merge')
      syncBusy()
    }
  }

  const handleSplit = async () => {
    if (!selectedFile || !splitOutDir) {
      message.warning('分割需要选中源文件并点名输出目录')
      return
    }
    if (busyRef.current.has('split')) return
    busyRef.current.add('split')
    syncBusy()
    try {
      // 比例用 `?? undefined` 而不是 `|| undefined`：`0` 是有意义的档位
      // （实测 `1.0/0/0` 回 `6/0/0` 且三段键都在），清空输入才是「交回服务端默认」。
      setSplitResult(
        await splitDataset(selectedFile, splitOutDir, {
          trainRatio: trainRatio ?? undefined,
          valRatio: valRatio ?? undefined,
          testRatio: testRatio ?? undefined,
          seed: splitSeed ?? undefined,
          stratify: splitStratify,
          stratifyKey,
          shuffle: splitShuffle,
        }),
      )
      loadFiles()
    } catch (err) {
      message.error(apiErrorDetail(err, '分割失败'))
    } finally {
      busyRef.current.delete('split')
      syncBusy()
    }
  }

  // ---- L230 采样 / 聚合 / RAG 三张卡（A279 第六批接线）----
  // 初值逐个等于请求模型的默认（`method="random"`、`stratify_key="instruction"`、
  // `strategy="union"`），由 l230 的守卫逐项对账；`size` / `ratio` / `seed` / `target_size`
  // 的默认都是 `None`、`format` 也是 ⇒ 页面上留空就是「那一格不发」。三个 `output_file`
  // 在契约里必填，页面**不给默认**，空着就发不出去。
  const [sampleMethod, setSampleMethod] = useState('random')
  const [sampleSize, setSampleSize] = useState<number | null>(null)
  const [sampleRatio, setSampleRatio] = useState<number | null>(null)
  const [sampleSeed, setSampleSeed] = useState<number | null>(null)
  const [sampleKey, setSampleKey] = useState('instruction')
  const [sampleOut, setSampleOut] = useState('')
  const [sampleResult, setSampleResult] = useState<SampleResponse | null>(null)
  const [aggSelected, setAggSelected] = useState<string[]>([])
  const [aggNames, setAggNames] = useState<Record<string, string>>({})
  const [aggStrategy, setAggStrategy] = useState('union')
  const [aggTargetSize, setAggTargetSize] = useState<number | null>(null)
  const [aggOut, setAggOut] = useState('')
  const [aggResult, setAggResult] = useState<AggregateResponse | null>(null)
  const [ragFormat, setRagFormat] = useState('')
  const [ragOut, setRagOut] = useState('')
  const [ragResult, setRagResult] = useState<RagResponse | null>(null)
  // 翻译卡的四格初值 == 契约默认（`TranslateRequest.model_fields` 逐项对账，见
  // tests/unit/test_last_two_wiring_l236.py）：页面不写第二套默认，写出来的初值必须与
  // 后端那一份同值，否则「什么都不改就点一下」的行为会与契约默认分家。
  const [trOut, setTrOut] = useState('')
  const [trLang, setTrLang] = useState('')
  const [trTextKey, setTrTextKey] = useState('instruction')
  const [trKeep, setTrKeep] = useState(true)
  const [trAck, setTrAck] = useState(false)
  const [trResult, setTrResult] = useState<TranslateResponse | null>(null)
  const [trError, setTrError] = useState<string | null>(null)
  // 多语言是否启用：GET /api/config 的 multilingual 节（L327 起整节只读回显）。
  // `null` = 还没读到 / 读失败 ⇒ **不拦**（让后端去判），只有明确读到 false 才禁用。
  const [multilingualEnabled, setMultilingualEnabled] = useState<boolean | null>(null)
  /** 服务端上传上限（t128）：取不到就跳过预检，绝不拿猜的值误杀合法上传 */
  const [maxUploadBytes, setMaxUploadBytes] = useState<number | null>(null)

  useEffect(() => {
    getConfig()
      .then((cfg) => {
        setMultilingualEnabled(cfg.multilingual?.enabled ?? true)
        setMaxUploadBytes(cfg.web?.max_upload_bytes ?? null)
      })
      .catch(() => setMultilingualEnabled(true))
  }, [])

  const handleSample = async () => {
    if (!selectedFile || !sampleOut) {
      message.warning('采样需要选中源文件并点名输出文件名')
      return
    }
    if (busyRef.current.has('sample')) return
    busyRef.current.add('sample')
    syncBusy()
    try {
      // 数值格一律 `?? undefined` 而不是 `|| undefined`：`0` 是有意义的档位（实测 `size=0`
      // ⇒ 200 并在盘上留一份 `[]`），清空输入才是「这一格不发」。
      setSampleResult(
        await sampleDataset(selectedFile, sampleOut, {
          method: sampleMethod,
          size: sampleSize ?? undefined,
          ratio: sampleRatio ?? undefined,
          seed: sampleSeed ?? undefined,
          stratifyKey: sampleKey,
        }),
      )
      loadFiles()
    } catch (err) {
      message.error(apiErrorDetail(err, '采样失败'))
    } finally {
      busyRef.current.delete('sample')
      syncBusy()
    }
  }

  const toggleAggSource = (fileName: string, checked: boolean) => {
    if (!checked) {
      setAggSelected(aggSelected.filter((name) => name !== fileName))
      return
    }
    // 来源名由**页面**起：契约只收「名字 → 文件」的映射，既没有默认也不会替你取 stem，
    // 所以这里拿文件名去掉扩展名当初始名，用户可以在输入框里改。
    setAggNames({ ...aggNames, [fileName]: fileName.replace(/\.[^.]+$/, '') })
    setAggSelected([...aggSelected, fileName])
  }

  const handleAggregate = async () => {
    if (!aggSelected.length || !aggOut) {
      message.warning('聚合至少要勾一个来源并点名输出文件名')
      return
    }
    const datasets: Record<string, string> = {}
    for (const fileName of aggSelected) {
      const sourceName = (aggNames[fileName] ?? '').trim()
      if (!sourceName) {
        message.warning(`请给 ${fileName} 起一个来源名`)
        return
      }
      // 重名在映射里互相覆盖 ⇒ 回执的 source_counts 会少一格，那是静默丢源，发之前先拦
      if (sourceName in datasets) {
        message.warning(`来源名「${sourceName}」重复：两格会互相覆盖`)
        return
      }
      datasets[sourceName] = fileName
    }
    if (busyRef.current.has('aggregate')) return
    busyRef.current.add('aggregate')
    syncBusy()
    try {
      setAggResult(
        await aggregateDatasets(datasets, aggOut, {
          strategy: aggStrategy,
          targetSize: aggTargetSize ?? undefined,
        }),
      )
      loadFiles()
    } catch (err) {
      message.error(apiErrorDetail(err, '聚合失败'))
    } finally {
      busyRef.current.delete('aggregate')
      syncBusy()
    }
  }

  const handleRag = async () => {
    if (!selectedFile || !ragOut) {
      message.warning('RAG 转换需要选中源文件并点名输出文件名')
      return
    }
    if (busyRef.current.has('rag')) return
    busyRef.current.add('rag')
    syncBusy()
    try {
      setRagResult(await convertToRag(selectedFile, ragOut, { format: ragFormat }))
      loadFiles()
    } catch (err) {
      message.error(apiErrorDetail(err, 'RAG 转换失败'))
    } finally {
      busyRef.current.delete('rag')
      syncBusy()
    }
  }

  /**
   * 翻译是这一页唯一**按 token 计费**的动作，所以它比同族多三道页面级的闸：
   * ① 必须点名落盘文件（契约里 `output_file` 是可选的，页面刻意收紧——花了钱却只留在
   *    响应体里，刷新即失，那不是能用的入口，A283 立项的原话）；
   * ② 必须勾上计费确认（`trAck`），按钮同时 `disabled`，两处拦的是同一件事的两面；
   * ③ 翻译字段不许为空——后端自 L238 起对空串 / 纯空白 / 数据集里不存在的键一律 400
   *    且模型调用 0 次（A322 改前那一档回的是 200），页面这道闸只是让用户少跑一个来回。
   */
  const handleTranslate = async () => {
    if (busyRef.current.has('translate')) return
    if (!selectedFile || !trOut) {
      message.warning('翻译需要选中源文件并点名输出文件名：这条路径按 token 计费，产物必须留得住')
      return
    }
    if (!trTextKey.trim()) {
      message.warning('翻译字段不能为空：后端会回 400 且不调用模型')
      return
    }
    if (!trAck) {
      message.warning('先勾上「我知道这会逐条调用模型」')
      return
    }
    busyRef.current.add('translate')
    syncBusy()
    try {
      setTrError(null)
      setTrResult(
        await translateDataset(selectedFile, {
          outputFile: trOut,
          targetLang: trLang,
          textKey: trTextKey,
          keepOriginal: trKeep,
        }),
      )
      loadFiles()
    } catch (err) {
      setTrResult(null)
      const detail = apiErrorDetail(err, '翻译失败')
      setTrError(detail)
      // l92 守卫要求 message.error 直接过 apiErrorDetail 包装，不裸传字符串
      message.error(apiErrorDetail(err, '翻译失败'))
    } finally {
      busyRef.current.delete('translate')
      syncBusy()
    }
  }

  const columns: TableColumnsType<DataItem> = [
    {
      title: '索引',
      width: 60,
      render: (_, __, index) => absoluteIndex(index) + 1,
    },
    {
      title: '问题 (instruction)',
      dataIndex: 'instruction',
      key: 'instruction',
      ellipsis: true,
    },
    {
      title: '回答 (output)',
      dataIndex: 'output',
      key: 'output',
      ellipsis: true,
    },
    {
      title: '操作',
      width: 120,
      render: (_, record, index) => (
        <Space>
          <Button
            type="link"
            size="small"
            icon={<EditOutlined />}
            aria-label="编辑这条数据"
            title="编辑这条数据"
            onClick={() => handleEdit(record, absoluteIndex(index))}
          />
          <Popconfirm
            title="删除这条数据？"
            description={
              record.instruction
                ? `「${String(record.instruction).slice(0, 40)}」删除后不可恢复。`
                : '删除后不可恢复。'
            }
            okText="删除"
            cancelText="取消"
            onConfirm={() => handleDelete(absoluteIndex(index))}
          >
            <Button
              type="link"
              size="small"
              danger
              icon={<DeleteOutlined />}
              aria-label="删除这条数据"
              title="删除这条数据"
            />
          </Popconfirm>
        </Space>
      ),
    },
  ]

  return (
    <div>
      <div style={{ marginBottom: 12, fontSize: 12, opacity: 0.75 }}>
        批量翻译与向量库启用见 <a href="/system">系统状态页</a>。
      </div>
      {/* t235：文件列表三态 —— 失败不再冒充「没有数据」，空列表给出上传指引 */}
      <FileOptionsStatus
        loading={filesLoading}
        error={filesError}
        empty={selectableFiles.length === 0}
        onReload={loadFiles}
        emptyText="还没有数据集：上传第一份数据后即可在这里选择"
        style={{ marginBottom: 12 }}
      />
      {duplicateNameCounts.length > 0 && (
        <Alert
          type="warning"
          showIcon
          style={{ marginBottom: 12 }}
          message="多个数据目录下存在同名文件"
          description={`${duplicateNameCounts
            .map(([name, count]) => `${name}（${count} 份）`)
            .join('、')}：列表只保留优先数据目录中的那一份，其余同名文件不可选择，以免加载或编辑到另一份。`}
        />
      )}
      {/* 顶部操作条在 1264 视口下不能撑出横向滚动：外层与两组按钮都允许换行，
          导出按钮宁可落到第二行完整可见，也不被右侧裁切。 */}
      <div
        style={{
          marginBottom: 16,
          display: 'flex',
          flexWrap: 'wrap',
          alignItems: 'center',
          gap: 8,
        }}
      >
        <Space wrap>
          <select
            aria-label="选择数据文件"
            value={selectedFile}
            onChange={(e) => {
              setSelectedFile(e.target.value)
              // 切文件是换数据集：沿用上一份文件的页码会请求到空页（T116）
              setPage(1)
              // 用户主动切换：push 一条历史，后退能回到上一份文件（t121）。
              url.set({ dataset: e.target.value, page: null })
            }}
            style={{ padding: '4px 8px', borderRadius: 4 }}
          >
            {selectableFiles.map((file) => (
              <option key={file.name} value={file.name}>
                {file.name}
              </option>
            ))}
          </select>
          <Input.Search
            placeholder="搜索问题或回答"
            onSearch={(value) => {
              setSearch(value)
              setPage(1)
              // 搜索词不进 URL（不可深链），页码复位就必须同步清掉地址栏里的旧页，
              // 否则「URL→state」同步会把它又拉回去；用 replace，不为不可恢复的
              // 搜索动作留历史（t121）。
              url.set({ page: null }, { replace: true })
            }}
            style={{ width: 300 }}
          />
        </Space>
        <Space wrap>
          <select
            value={uploadFormat}
            onChange={(e) => setUploadFormat(e.target.value)}
            style={{ padding: '4px 8px', borderRadius: 4 }}
            aria-label="上传源格式"
            title="显式声明源格式；选「自动」则按文件扩展名推断"
          >
            <option value="">自动（按扩展名）</option>
            {UPLOAD_FORMAT_CHOICES.map((fmt) => (
              <option key={fmt} value={fmt}>
                {fmt}
              </option>
            ))}
          </select>
          <Upload
            accept=".json,.jsonl,.csv,.tsv,.xlsx,.xls"
            showUploadList={false}
            beforeUpload={(file) => handleUpload(file)}
            disabled={uploading}
          >
            <Button icon={<UploadOutlined />} loading={uploading}>
              上传数据
            </Button>
          </Upload>
          <Button
            icon={<PlayCircleOutlined />}
            loading={busyActions.has('demo')}
            onClick={handleLoadDemo}
          >
            加载演示数据
          </Button>
          <FileGuard blocked={noFileSelected}>
            <Button
              icon={<DownloadOutlined />}
              loading={exportingActions.has(exportKey('jsonl'))}
              onClick={() => handleExport('jsonl')}
              disabled={noFileSelected}
            >
              导出 JSONL
            </Button>
          </FileGuard>
          <FileGuard blocked={noFileSelected}>
            <Button
              icon={<DownloadOutlined />}
              loading={exportingActions.has(exportKey('llama_factory'))}
              onClick={() => handleExport('llama_factory')}
              disabled={noFileSelected}
            >
              导出 Llama-Factory
            </Button>
          </FileGuard>
          <FileGuard blocked={noFileSelected}>
            <Button
              icon={<DownloadOutlined />}
              loading={exportingActions.has(exportKey('alpaca'))}
              onClick={() => handleExport('alpaca')}
              disabled={noFileSelected}
            >
              导出 Alpaca
            </Button>
          </FileGuard>
          <FileGuard blocked={noFileSelected}>
            <Button
              icon={<DownloadOutlined />}
              loading={exportingActions.has(exportKey('sharegpt'))}
              onClick={() => handleExport('sharegpt')}
              disabled={noFileSelected}
            >
              导出 ShareGPT
            </Button>
          </FileGuard>
        </Space>
      </div>

      <Table
        columns={columns}
        // 渲染窗口硬上限（t627）：正常分页下 data 就是当前页（≤100 条），slice 不改变
        // 任何东西；只有后端异常回传超大列表时才截断到 200 行，避免一次渲染打爆堆。
        // 编辑/删除用的 rowIndices 与 data 平行，取的是同一批对象的前 200 项，下标仍对齐。
        dataSource={data.slice(0, LIST_RENDER_WINDOW)}
        // 行的身份用「该行在盘上文件里的下标」（rowIndices 与 data 平行；写端点只认这一格，
        // 分页/搜索后与渲染行号不等），不用渲染下标：换页会把不同记录认成同一行。
        // WeakMap 按对象身份取值：内容重复的行也是不同对象，因此不会撞键；
        // 兜底下标取负数，保证与真实下标不撞。
        rowKey={rowKeyOf}
        loading={listLoading}
        pagination={false}
      />
      {dataError ? (
        <ResultError
          title="加载数据失败"
          detail={dataError}
          onRetry={loadDataList}
          style={{ marginTop: 12 }}
        />
      ) : null}

      <div style={{ marginTop: 16, textAlign: 'right' }}>
        <Pagination
          current={page}
          pageSize={pageSize}
          total={total}
          showSizeChanger
          showQuickJumper
          showTotal={(total) => `共 ${total} 条`}
          onChange={(p, ps) => {
            setPage(p)
            setPageSize(ps)
            // 翻页同属视图切换：push，后退回到上一页（t121）。
            url.set({ dataset: selectedFile || null, page: p === 1 ? null : p })
          }}
        />
      </div>

      <Modal
        title="编辑数据"
        open={editModalVisible}
        onOk={handleSaveEdit}
        // 不能用 confirmLoading：antd 的 Modal.handleCancel 在 confirmLoading 为真时直接
        // return，取消按钮与右上角关闭图标都会失灵，保存慢时用户被关在弹窗里出不去。
        // 改成只让「确定」按钮转圈，取消始终可用。
        okButtonProps={{ loading: savingEdit }}
        onCancel={() => setEditModalVisible(false)}
        width={600}
      >
        {editingItem && (
          <div>
            <div style={{ marginBottom: 12 }}>
              <label>问题 (instruction):</label>
              <Input.TextArea
                aria-label="问题内容"
                rows={3}
                value={editingItem.instruction}
                onChange={(e) => setEditingItem({ ...editingItem, instruction: e.target.value })}
              />
            </div>
            <div style={{ marginBottom: 12 }}>
              <label>回答 (output):</label>
              <Input.TextArea
                aria-label="回答内容"
                rows={5}
                value={editingItem.output}
                onChange={(e) => setEditingItem({ ...editingItem, output: e.target.value })}
              />
            </div>
          </div>
        )}
      </Modal>

      <Card title="格式转换" size="small" style={{ marginTop: 16 }}>
        <Space wrap>
          <label>
            目标格式
            <select
              value={convertTarget}
              onChange={(e) => setConvertTarget(e.target.value)}
              aria-label="转换目标格式"
              style={{ marginLeft: 6, padding: '4px 8px', borderRadius: 4 }}
            >
              {CONVERT_TARGET_FORMATS.map((fmt) => (
                <option key={fmt} value={fmt}>
                  {fmt}
                </option>
              ))}
            </select>
          </label>
          <label>
            源格式
            <select
              value={convertSource}
              onChange={(e) => setConvertSource(e.target.value)}
              aria-label="转换源格式"
              style={{ marginLeft: 6, padding: '4px 8px', borderRadius: 4 }}
            >
              <option value="">自动（按扩展名）</option>
              {UPLOAD_FORMAT_CHOICES.map((fmt) => (
                <option key={fmt} value={fmt}>
                  {fmt}
                </option>
              ))}
            </select>
          </label>
          <Input
            placeholder="输出文件名，如 out.jsonl"
            aria-label="转换输出文件名"
            value={convertOut}
            onChange={(e) => setConvertOut(e.target.value)}
            style={{ width: 220 }}
          />
          <FileGuard blocked={noFileSelected}>
            <Button
              onClick={handleConvert}
              loading={busyActions.has('convert')}
              disabled={noFileSelected}
            >
              转换选中的文件
            </Button>
          </FileGuard>
        </Space>
        <div style={{ marginTop: 8, fontSize: 12, opacity: 0.75 }}>
          <code>xls</code> 读边认它，写边刻意不认。
        </div>
        {convertResult && (
          <div aria-label="转换回执" style={{ marginTop: 8 }}>
            按 <code>{convertResult.source_format}</code> 读入，落成{' '}
            <code>{convertResult.target_format}</code>：{convertResult.input_count} 条进 /{' '}
            {convertResult.output_count} 条出 ⇒ {convertResult.output_file}（源{' '}
            {convertResult.input_file}）
          </div>
        )}
      </Card>

      <Card title="合并数据集" size="small" style={{ marginTop: 16 }}>
        <Space wrap orientation="vertical" align="start">
          <Space wrap>
            {selectableFiles.map((file) => (
              <Checkbox
                key={file.name}
                checked={mergeInputs.includes(file.name)}
                onChange={(e) =>
                  setMergeInputs(
                    e.target.checked
                      ? [...mergeInputs, file.name]
                      : mergeInputs.filter((name) => name !== file.name),
                  )
                }
              >
                {file.name}
              </Checkbox>
            ))}
          </Space>
          <Space wrap>
            <Input
              placeholder="输出文件名，如 merged.json"
              aria-label="合并输出文件名"
              value={mergeOut}
              onChange={(e) => setMergeOut(e.target.value)}
              style={{ width: 220 }}
            />
            <Checkbox checked={mergeDedup} onChange={(e) => setMergeDedup(e.target.checked)}>
              去重
            </Checkbox>
            <FileGuard blocked={noFileSelected}>
              <Button
                onClick={handleMerge}
                loading={busyActions.has('merge')}
                disabled={noFileSelected}
              >
                合并勾选的文件
              </Button>
            </FileGuard>
          </Space>
        </Space>
        <div style={{ marginTop: 8, fontSize: 12, opacity: 0.75 }}>
          <span
            title="A290：去重阈值 dedup_threshold、顺序保留与最大条数四档全可调（改前只控开 / 关）"
            style={{ cursor: 'help' }}
          >
            口径
          </span>{' '}
          去重阈值 <code>dedup_threshold</code>
          、顺序保留与最大条数四档全可调；回执分别报去重删除与截断条数。
        </div>
        {mergeResult && (
          <div aria-label="合并回执" style={{ marginTop: 8 }}>
            {mergeResult.input_files} 份输入共 {mergeResult.total_input} 条 ⇒{' '}
            {mergeResult.total_output} 条出，其中去重删掉 {mergeResult.removed_duplicates} 条、
            max_items 截断 {mergeResult.truncated_by_max_items} 条 ⇒ {mergeResult.output_file}
          </div>
        )}
      </Card>

      <Card title="训练 / 验证 / 测试分割" size="small" style={{ marginTop: 16 }}>
        <Space wrap orientation="vertical" align="start">
          <Space wrap>
            <Input
              placeholder="输出目录，如 splits"
              aria-label="分割输出目录"
              value={splitOutDir}
              onChange={(e) => setSplitOutDir(e.target.value)}
              style={{ width: 180 }}
            />
            <label>
              train
              <InputNumber
                aria-label="train 比例"
                value={trainRatio}
                onChange={setTrainRatio}
                step={0.05}
                style={{ marginLeft: 6, width: 90 }}
              />
            </label>
            <label>
              val
              <InputNumber
                aria-label="val 比例"
                value={valRatio}
                onChange={setValRatio}
                step={0.05}
                style={{ marginLeft: 6, width: 90 }}
              />
            </label>
            <label>
              test
              <InputNumber
                aria-label="test 比例"
                value={testRatio}
                onChange={setTestRatio}
                step={0.05}
                style={{ marginLeft: 6, width: 90 }}
              />
            </label>
            <label>
              seed
              <InputNumber
                aria-label="分割随机种子"
                value={splitSeed}
                onChange={setSplitSeed}
                style={{ marginLeft: 6, width: 90 }}
              />
            </label>
          </Space>
          <Space wrap>
            <Checkbox checked={splitStratify} onChange={(e) => setSplitStratify(e.target.checked)}>
              分层
            </Checkbox>
            <Input
              aria-label="分层字段名"
              value={stratifyKey}
              onChange={(e) => setStratifyKey(e.target.value)}
              style={{ width: 160 }}
            />
            <Checkbox checked={splitShuffle} onChange={(e) => setSplitShuffle(e.target.checked)}>
              先打乱
            </Checkbox>
            <FileGuard blocked={noFileSelected}>
              <Button
                onClick={handleSplit}
                loading={busyActions.has('split')}
                disabled={noFileSelected}
              >
                分割选中的文件
              </Button>
            </FileGuard>
          </Space>
        </Space>
        <div style={{ marginTop: 8, fontSize: 12, opacity: 0.75 }}>
          <span
            title="默认支是 0.01、分层支是 1e-6；负数只有分层支会拦；分层字段不存在时全部条目塌成一个分组。"
            style={{ cursor: 'help' }}
          >
            口径
          </span>{' '}
          比例之和须在 0–1 内；分层字段不存在时全部条目会并入同一组。
        </div>
        {splitResult && (
          <Table
            aria-label="分割回执"
            size="small"
            style={{ marginTop: 8 }}
            pagination={false}
            rowKey="name"
            dataSource={Object.entries(splitResult.splits).map(([name, part]) => ({
              name,
              count: part.count,
              file: part.file.split(/[\\/]/).pop(),
            }))}
            columns={[
              { title: '段名', dataIndex: 'name', key: 'name' },
              { title: '条数', dataIndex: 'count', key: 'count' },
              { title: '落盘文件', dataIndex: 'file', key: 'file' },
            ]}
          />
        )}
        {splitResult && (
          <div style={{ marginTop: 4, fontSize: 12 }}>
            目录：{splitResult.output_dir}（输入 {splitResult.input_file}）
          </div>
        )}
      </Card>

      <Card title="采样" size="small" style={{ marginTop: 16 }}>
        <Space wrap>
          <label>
            方法
            <select
              value={sampleMethod}
              onChange={(e) => setSampleMethod(e.target.value)}
              aria-label="采样方法"
              style={{ marginLeft: 6, padding: '4px 8px', borderRadius: 4 }}
            >
              {SAMPLE_METHODS.map((method) => (
                <option key={method} value={method}>
                  {method}
                </option>
              ))}
            </select>
          </label>
          <label>
            条数
            <InputNumber
              aria-label="采样条数"
              value={sampleSize}
              onChange={setSampleSize}
              style={{ marginLeft: 6, width: 90 }}
            />
          </label>
          <label>
            比例
            <InputNumber
              aria-label="采样比例"
              value={sampleRatio}
              onChange={setSampleRatio}
              step={0.05}
              style={{ marginLeft: 6, width: 90 }}
            />
          </label>
          <label>
            seed
            <InputNumber
              aria-label="采样随机种子"
              value={sampleSeed}
              onChange={setSampleSeed}
              style={{ marginLeft: 6, width: 90 }}
            />
          </label>
          <label>
            分层字段
            <Input
              aria-label="采样分层字段名"
              value={sampleKey}
              onChange={(e) => setSampleKey(e.target.value)}
              style={{ marginLeft: 6, width: 140 }}
            />
          </label>
          <Input
            placeholder="输出文件名，如 sampled.json"
            aria-label="采样输出文件名"
            value={sampleOut}
            onChange={(e) => setSampleOut(e.target.value)}
            style={{ width: 220 }}
          />
          <FileGuard blocked={noFileSelected}>
            <Button
              onClick={handleSample}
              loading={busyActions.has('sample')}
              disabled={noFileSelected}
            >
              采样选中的文件
            </Button>
          </FileGuard>
        </Space>
        <div style={{ marginTop: 8, fontSize: 12, opacity: 0.75 }}>
          <span
            title="A292 / A296：条数与比例同给时条数赢，比例越界一律 400、不落盘，只这一种结局；负数切片仅作改前取证；不再按前 10 个字符折叠，按全值分组，分层字段不存在时全部塌成一个分组。"
            style={{ cursor: 'help' }}
          >
            口径
          </span>{' '}
          条数与比例同给时以条数为准；seed 留空则每次采样结果不同。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          比例越界一律 400、不落盘；分层字段不存在时不报错，全部并成一组。
        </div>
        {sampleResult && (
          <div aria-label="采样回执" style={{ marginTop: 8 }}>
            {sampleResult.input_count} 条进 / {sampleResult.output_count} 条出 ⇒{' '}
            {sampleResult.output_file}（源 {sampleResult.input_file}）
            {sampleResult.stratify_group_count > 0 &&
              ` · 分层 ${sampleResult.stratify_group_count} 组（全值分组）`}
          </div>
        )}
      </Card>

      <Card title="多源聚合" size="small" style={{ marginTop: 16 }}>
        <Space wrap orientation="vertical" align="start">
          <Space wrap>
            {selectableFiles.map((file) => (
              <span
                key={file.name}
                style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}
              >
                <Checkbox
                  aria-label={`聚合来源 ${file.name}`}
                  checked={aggSelected.includes(file.name)}
                  onChange={(e) => toggleAggSource(file.name, e.target.checked)}
                >
                  {file.name}
                </Checkbox>
                {aggSelected.includes(file.name) && (
                  <Input
                    aria-label={`来源名 ${file.name}`}
                    value={aggNames[file.name]}
                    onChange={(e) => setAggNames({ ...aggNames, [file.name]: e.target.value })}
                    style={{ width: 120 }}
                  />
                )}
              </span>
            ))}
          </Space>
          <Space wrap>
            <label>
              策略
              <select
                value={aggStrategy}
                onChange={(e) => setAggStrategy(e.target.value)}
                aria-label="聚合策略"
                style={{ marginLeft: 6, padding: '4px 8px', borderRadius: 4 }}
              >
                {AGGREGATE_STRATEGIES.map((strategy) => (
                  <option key={strategy} value={strategy}>
                    {strategy}
                  </option>
                ))}
              </select>
            </label>
            <label>
              目标条数（只 weighted 吃这一格）
              <InputNumber
                aria-label="聚合目标条数"
                value={aggTargetSize}
                onChange={setAggTargetSize}
                style={{ marginLeft: 6, width: 100 }}
              />
            </label>
            <Input
              placeholder="输出文件名，如 agg.json"
              aria-label="聚合输出文件名"
              value={aggOut}
              onChange={(e) => setAggOut(e.target.value)}
              style={{ width: 220 }}
            />
            <FileGuard
              blocked={noFileSelected || aggSelected.length === 0}
              hint={noFileSelected ? '先选择文件' : '先勾选至少一个来源'}
            >
              <Button
                onClick={handleAggregate}
                loading={busyActions.has('aggregate')}
                disabled={noFileSelected || aggSelected.length === 0}
              >
                聚合勾选的来源
              </Button>
            </FileGuard>
          </Space>
        </Space>
        <div style={{ marginTop: 8, fontSize: 12, opacity: 0.75 }}>
          <span
            title="A293 / A294 / A297：来源名由**页面**起；key_fields 与 random_state 静默忽略、不可复现；union 的 target_size 完全空转；consistent 连同一个源内部的冲突也算，冲突条目不落盘。"
            style={{ cursor: 'help' }}
          >
            口径
          </span>{' '}
          来源名默认取文件名（可改）；指定 random_state 后 weighted 可复现；冲突明细最多显示 20 条。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          目标条数仅对 weighted 生效；consistent 连同一来源内的冲突也算，冲突条目不落盘。
        </div>
        {aggResult && (
          <div aria-label="聚合回执" style={{ marginTop: 8 }}>
            落盘 {aggResult.aggregated_count} 条，去重删掉 {aggResult.removed_duplicates} 条 ⇒{' '}
            {aggResult.output_file}；冲突 {aggResult.conflict_count} 处（明细收窄{' '}
            {aggResult.conflicts_truncated} 条）
            {/* L334/A293：conflict_count 与 conflicts_truncated 都是回执真读数 */}
            <div style={{ marginTop: 4, fontSize: 12 }}>
              各源读入：
              {Object.entries(aggResult.source_counts)
                .map(([name, count]) => `${name} ${count} 条`)
                .join(' / ')}
            </div>
            {aggResult.conflicts.length > 0 && (
              <div style={{ marginTop: 4, fontSize: 12 }}>
                一致性冲突 {aggResult.conflicts.length} 处（这些条目**没有**落盘）：
                {aggResult.conflicts.map((conflict) => (
                  <div key={conflict.key}>
                    「{conflict.key}」各源答案不一致：{conflict.values.join(' / ')}
                    （来源 {conflict.sources.join(' / ')}
                    {conflict.same_source
                      ? '——同一个来源内部的分歧（这份文件里同问不同答）'
                      : '——跨来源的分歧'}
                    ）
                  </div>
                ))}
              </div>
            )}
          </div>
        )}
      </Card>

      <Card title="转成 RAG 检索格式" size="small" style={{ marginTop: 16 }}>
        <Space wrap>
          <label>
            格式
            <select
              value={ragFormat}
              onChange={(e) => setRagFormat(e.target.value)}
              aria-label="RAG 格式"
              style={{ marginLeft: 6, padding: '4px 8px', borderRadius: 4 }}
            >
              <option value="">服务端默认（config.rag.default_format）</option>
              {RAG_FORMATS.map((fmt) => (
                <option key={fmt} value={fmt}>
                  {fmt}
                </option>
              ))}
            </select>
          </label>
          <Input
            placeholder="输出文件名，如 rag.json"
            aria-label="RAG 输出文件名"
            value={ragOut}
            onChange={(e) => setRagOut(e.target.value)}
            style={{ width: 220 }}
          />
          <FileGuard blocked={noFileSelected}>
            <Button onClick={handleRag} loading={busyActions.has('rag')} disabled={noFileSelected}>
              转成 RAG 格式
            </Button>
          </FileGuard>
        </Space>
        <div style={{ marginTop: 8, fontSize: 12, opacity: 0.75 }}>
          <span
            title="A295：第四份默认字面量只从服务端配置读，页面传的切块参数静默忽略。"
            style={{ cursor: 'help' }}
          >
            口径
          </span>{' '}
          格式留空用服务端默认；切块参数只从服务端配置读取。
        </div>
        {ragResult && (
          <div aria-label="RAG 回执" style={{ marginTop: 8 }}>
            按 <code>{ragResult.format}</code> 落 {ragResult.record_count} 条记录 （输入{' '}
            {ragResult.input_count} 条）⇒ {ragResult.output_file}
          </div>
        )}
      </Card>

      <Card title="批量翻译（逐条调模型，按 token 计费）" size="small" style={{ marginTop: 16 }}>
        {/* 出厂 multilingual.enabled=false：先说清为什么点不了，而不是点完收一句 400 */}
        {multilingualEnabled === false && (
          <Alert
            type="warning"
            showIcon
            style={{ marginBottom: 12 }}
            title="多语言功能未启用，翻译按钮已禁用"
            description="需在设置中启用多语言并配置模型，或编辑 config.yaml 的 multilingual.enabled 后重启服务。"
          />
        )}
        <Space wrap>
          <Input
            placeholder="输出文件名，如 translated.json"
            aria-label="翻译输出文件名"
            value={trOut}
            onChange={(e) => setTrOut(e.target.value)}
            style={{ width: 220 }}
          />
          <Input
            placeholder="目标语言，留空即服务端默认"
            aria-label="翻译目标语言"
            value={trLang}
            onChange={(e) => setTrLang(e.target.value)}
            style={{ width: 200 }}
          />
          <Input
            aria-label="翻译字段名"
            value={trTextKey}
            onChange={(e) => setTrTextKey(e.target.value)}
            style={{ width: 140 }}
          />
          <Checkbox checked={trKeep} onChange={(e) => setTrKeep(e.target.checked)}>
            保留原文到 字段_original
          </Checkbox>
          <Checkbox checked={trAck} onChange={(e) => setTrAck(e.target.checked)}>
            我知道这会逐条调用模型、按 token 计费
          </Checkbox>
          <FileGuard blocked={noFileSelected}>
            <Button
              onClick={handleTranslate}
              loading={busyActions.has('translate')}
              disabled={!trAck || noFileSelected || multilingualEnabled === false}
            >
              翻译并落盘
            </Button>
          </FileGuard>
        </Space>
        <div style={{ marginTop: 8, fontSize: 12, opacity: 0.75 }}>
          <span
            title="别把「200 且 failed=0」读成翻成了：空字段后端判三档，一次模型都不调（A322）。"
            style={{ cursor: 'help' }}
          >
            口径
          </span>{' '}
          落盘文件名留空即不落盘；越界回 403。翻译字段必填；未翻成条目回退原文，errors 仅前 20 条。
        </div>
        {trError && (
          <div aria-label="翻译失败回执" style={{ marginTop: 8, color: '#cf1322' }}>
            {trError}
          </div>
        )}
        {trResult && (
          <div aria-label="翻译回执" style={{ marginTop: 8 }}>
            共 {trResult.total} 条、分 {trResult.batches} 批（批宽 {trResult.batch_size}）、
            目标语言 <code>{trResult.target_lang}</code>
            {trResult.output_file
              ? ` ⇒ 落盘 ${trResult.output_file}`
              : ' ⇒ 未落盘（只在本次响应里）'}
            <div aria-label="token 账本" style={{ marginTop: 4 }}>
              Token 账本：调用 {trResult.token_usage?.calls ?? 0} 次、prompt{' '}
              {trResult.token_usage?.prompt_tokens ?? 0} + completion{' '}
              {trResult.token_usage?.completion_tokens ?? 0} = 合计{' '}
              {trResult.token_usage?.total_tokens ?? 0} token，估算费用 $
              {trResult.token_usage?.estimated_cost_usd?.toFixed(6) ?? '0.000000'}
              {trResult.token_usage?.estimated === false ? '' : '（估算值，单价未配置时费用为 0）'}
            </div>
            {trResult.failed > 0 && (
              <div aria-label="翻译失败回执" style={{ marginTop: 4, color: '#cf1322' }}>
                {trResult.failed} 条没翻成（下标 {trResult.failed_indices.slice(0, 10).join('、')}
                {trResult.failed_indices.length > 10 ? ' …' : ''}）——产物里回退原文；错误样本{' '}
                {trResult.errors.length} 条{trResult.errors_truncated ? '（已收窄）' : ''}
              </div>
            )}
            {trResult.skipped > 0 && (
              <div style={{ marginTop: 4, color: '#8c8c8c' }}>
                {trResult.skipped} 条未调用模型（源文本为空/已是目标语言），实际经模型翻译{' '}
                {trResult.total - trResult.failed - trResult.skipped} 条
              </div>
            )}
          </div>
        )}
      </Card>
    </div>
  )
}
