// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { useEffect, useRef, useState } from 'react'
import {
  Alert,
  AutoComplete,
  Button,
  Card,
  Col,
  Input,
  InputNumber,
  Popconfirm,
  Row,
  Select,
  Space,
  Statistic,
  Table,
  Tag,
  message,
} from 'antd'
import {
  apiErrorDetail,
  cleanupBackups,
  createBackup,
  clearResponseCache,
  deleteBackup,
  getBackupSourceCandidates,
  getDependencyGraph,
  addDependencyEdge,
  deleteDependencyEdge,
  deleteDependencyDataset,
  getServiceStatus,
  getVectorStatus,
  listBackups,
  listDependencyDatasets,
  migrateDataset,
  registerDependencyDataset,
  restoreBackup,
  runDatasetAutoTest,
  runQualityMonitor,
  streamProcess,
  systemDependencies,
  verifyBackups,
} from '../services/api'
import type {
  BackupInfo,
  BackupVerifyEntry,
  DatasetRegistryEntry,
  DependencyDiagnostics,
  DependencyEdgeDeleteResponse,
  DependencyGraphResponse,
  DependencyGraphEdge,
  MigrationResponse,
  QualitySnapshotResponse,
  StreamReportResponse,
  TestSuiteResponse,
} from '../types/api'
import type { StatusResponse, VectorStatusResponse } from '../types/api'
import ResultError from '../components/ResultError'

/**
 * 依赖边的四档类型：与 `augmentor/dependency.py` 的 `DEPENDENCY_TYPES` 逐项相同（t12）。
 * 以前页面只会送服务端默认的 `derived`，另外三档从界面上根本送不出去。
 */
const DEPENDENCY_TYPE_OPTIONS = [
  { value: 'derived', label: 'derived · 派生' },
  { value: 'merged', label: 'merged · 合并' },
  { value: 'filtered', label: 'filtered · 过滤' },
  { value: 'transformed', label: 'transformed · 转换' },
]

/**
 * 「校验问题」逐条展开的上限（t72）。
 *
 * 总数仍在三格计数与标题里，这里只是不把上千条 issue 一次铺进 DOM：超大图下每条都是一个
 * <li>，全量渲染会先卡死页面、再把真正要紧的前几条挤出视野。超出的部分给一句汇总，
 * 不假装它们不存在。
 */
const GRAPH_ISSUE_PREVIEW_LIMIT = 20

/**
 * `stream` 的 `operation` 档：与 CLI `--operation` 的 choices、与 `/api/system/stream` 认的那
 * 四档**必须逐项相同**（三向对账由 `tests/unit/test_system_ops_wiring_l234.py` 钉住）。
 * 空串那一档是「页面不送、由服务端取默认」的哨兵，服务层把它丢成 `undefined`——送空串是
 * **400**「不支持的 operation: 」（实测），所以这一格不是形状卫生，是躲判决。
 * L234（A313）之前 CLI 那份写的是 `export`：handler 的 `else` 分支只是原样搬运，名字承诺的
 * 导出从来没发生过，而 HTTP 侧合法的 `none` 反被 argparse 拒；两端现已同一份清单。
 */
const STREAM_OPERATION_OPTIONS = [
  { value: '', label: '服务端默认（none）' },
  { value: 'quality', label: 'quality · 按质量分过滤' },
  { value: 'dedup', label: 'dedup · 去重' },
  { value: 'clean', label: 'clean · 清洗后保留' },
  { value: 'none', label: 'none · 原样搬运' },
]

/**
 * `stream` 的 `output_format` 档：权威是 `augmentor/streaming.py` 的 `WRITER_FORMATS`
 * （`("json", "jsonl")`）。parquet 那一档页面不给，因为服务端是 **400**「format 必须是
 * json / jsonl 之一」（实测）。
 */
const STREAM_FORMAT_OPTIONS = [
  { value: '', label: '服务端默认（jsonl）' },
  { value: 'json', label: 'json · 一整个数组' },
  { value: 'jsonl', label: 'jsonl · 逐行' },
]

/**
 * `migrate` 的规则档：权威是 `augmentor/migration.py` 的 `BUILTIN_MIGRATION_RULE_IDS`。
 * 这里**没有**「服务端默认」那一项——一个都不选就是默认（三条全用），placeholder 写着。
 * 实测 `rules: []` 与省略等价，所以「不选」不是「不迁移」，页面上不能给这一档。
 */
const MIGRATION_RULE_OPTIONS = [
  { value: 'rename_instruction', label: 'rename_instruction · instruction → question' },
  { value: 'rename_output', label: 'rename_output · output → answer' },
  { value: 'flatten_conversations', label: 'flatten_conversations · 拍平 conversations' },
]

/**
 * 系统状态
 *
 * 展示 `GET /api/status`：与仪表盘上的 `GET /api/health` 是两件事 ——
 * health 只报存活（给容器探针用，刻意不含可能失败的字段），status 会真的
 * 构造管道并逐个检查可选依赖，因此能回答「当前环境缺什么、哪些功能会降级」。
 *
 * 下面那张卡是 `GET /api/dataset/vector-status`：向量库的闸门生效值与磁盘上到底有没有
 * 一份可读回的索引。它和服务状态是两回事，所以单独取、单独刷新。
 *
 * 第三张卡是备份那一族四只端点（A279 第七批接线，L231）：`GET` / `POST /api/system/backups`、
 * `POST …/{backup_id}/restore`、`DELETE …/{backup_id}`。它同样自取、自报错——备份面挂了不该
 * 把上面两张卡一起拖掉。这一族的实测脾气（同名覆盖时索引只更新那一行、校验和不匹配就拦、落点键
 * 叫 `output_path`）写在卡片正文里，别处不复述。
 *
 * 第四张卡是数据集血缘那一族三条（A279 第八批接线，L232）：`GET` / `POST
 * /api/system/dependency/datasets` 与 `GET /api/system/dependency/graph`。它跟上面那张
 * 「依赖明细」不是一件事——那张讲的是**可选依赖包**装没装，这张讲的是**数据集之间**谁由谁
 * 派生，所以标题刻意不叫「依赖」。这一族最要紧的一条实测脾气是：L338/A309 之后 HTTP 已有
 * 建边与注销入口（`POST …/edges`、`DELETE …/datasets/{id}`），页面上的两只按钮就是入口；
 * CLI 的 `dependency --action` 仍只有 register/list/graph/validate。
 *
 * 第五张卡是监控与自测两只（A279 第九批接线，L234）：`POST /api/system/monitor` 与
 * `POST /api/system/auto-test`。两支都**不写盘、不挂门禁**，但都是 POST——这一族没有 GET。
 * 它们最要紧的两条实测脾气写在卡片正文里：`alerts` 为空只说明「这一份没触三个阈值」，
 * 不是「质量合格」；`total_tests` 恒 5，`suite` 只认 default，所以页面上不给假下拉。
 *
 * 第六张卡是迁移与流式两只（同批接线）：`POST /api/system/migrate` 与
 * `POST /api/system/stream`，**都写盘、都挂鉴权门禁**。这两支的判决面比上面四张卡都硬：
 * 迁移会改字段名（`instruction` → `question`、`output` → `answer`），输入输出同一个文件时
 * 就地改写而服务端放行；流式的 `processed` 恒等于 `total_input`，取舍只在 `total_output` 上。
 * 两句都写在正文里，按钮上另加二次确认。
 *
 * 「依赖诊断」那两张卡（依赖明细 / 降级功能）在 L236 之前是包在服务状态那道整体门里的：
 * 综合状态拉不动（它要**真构造管道**）就连带看不见「这台机器缺什么」。现在它读
 * `GET /api/system/dependencies`——那条端点不碰管道（把 `get_pipeline` 换成抛异常的替身
 * 仍 200，L236 实测），所以依赖诊断能单独取、单独刷新、在综合状态失败时照样显示。
 * 两面数据**逐字节相同**（同一次实测），因此它涨的是取法不是数据；首载失败时退回综合状态
 * 里那一份，刷新失败时留着上一次读数——不为了「独立」把已经拿到的东西丢掉。
 */
/**
 * 字节数的人类可读形式（B / KB / MB / GB，1024 进制）。
 *
 * 只做展示：非有限值与负数回 '-'，不猜单位、不四舍五入成整数。
 */
const formatBytes = (n: number): string => {
  if (!Number.isFinite(n) || n < 0) return '-'
  if (n < 1024) return `${n} B`
  const units = ['KB', 'MB', 'GB', 'TB']
  let value = n / 1024
  let unit = 0
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024
    unit += 1
  }
  return `${value.toFixed(1)} ${units[unit]}`
}

export default function System() {
  const [status, setStatus] = useState<StatusResponse | null>(null)
  const [loading, setLoading] = useState(false)
  const [vector, setVector] = useState<VectorStatusResponse | null>(null)
  const [vectorLoading, setVectorLoading] = useState(false)
  const [backups, setBackups] = useState<BackupInfo[] | null>(null)
  const [backupsLoading, setBackupsLoading] = useState(false)
  // t241 S1/S2（A 模式）：向量库与备份列表是只读汇总，刷新失败保留旧读数，
  // 但必须标明「显示的是上次读数」并可重试；首次就失败则只给错误面。
  const [vectorError, setVectorError] = useState('')
  const [vectorLastOkAt, setVectorLastOkAt] = useState<number | null>(null)
  const [backupsError, setBackupsError] = useState('')
  const [backupsLastOkAt, setBackupsLastOkAt] = useState<number | null>(null)
  const [dataFiles, setDataFiles] = useState<string[]>([])
  const [sourceFile, setSourceFile] = useState('')
  const [backupName, setBackupName] = useState('')
  const [restoreTarget, setRestoreTarget] = useState('')
  const [verifyRows, setVerifyRows] = useState<BackupVerifyEntry[] | null>(null)
  const [keepCount, setKeepCount] = useState(10)
  // 备份写动作的忙态按动作记账（t488）：单字符串会被先完成的那只清空，
  // 把仍在飞的动作的 loading 一起摘掉（按钮提前可点 ⇒ 可重复提交）。
  // ref 是并发下的权威（同步读改写），state 只为触发渲染。
  const busyRef = useRef<Set<string>>(new Set())
  const [busyActions, setBusyActions] = useState<ReadonlySet<string>>(new Set())
  const syncBusy = () => setBusyActions(new Set(busyRef.current))
  // t600：恢复与删除是同一行上互斥的破坏性动作，busy 键按「动作 + 行键」命名。
  // 存量索引允许同 backup_id 两行（见下方 rowKey），只用 id 会让两行串扰；
  // 同行恢复在飞时删除禁点，删除在飞时恢复禁点，避免覆盖目标文件的同时删掉备份源文件。
  const backupRowKey = (row: BackupInfo) => `${row.backup_id}#${row.timestamp}`
  const backupBusyKey = (action: 'restore' | 'delete', row: BackupInfo) =>
    `${action}:${backupRowKey(row)}`
  const [datasets, setDatasets] = useState<DatasetRegistryEntry[] | null>(null)
  const [datasetsLoading, setDatasetsLoading] = useState(false)
  const [datasetsError, setDatasetsError] = useState<string | null>(null)
  const [graph, setGraph] = useState<DependencyGraphResponse | null>(null)
  const [graphLoading, setGraphLoading] = useState(false)
  const [graphError, setGraphError] = useState<string | null>(null)
  const [dsFile, setDsFile] = useState('')
  const [dsName, setDsName] = useState('')
  const [dsDesc, setDsDesc] = useState('')
  const [dsTags, setDsTags] = useState('')
  const [dsBusy, setDsBusy] = useState(false)
  // t12：建边不再让人手敲两个 md5——源/目标从已登记数据集里选，类型从服务端认的四档里选
  const [edgeSource, setEdgeSource] = useState('')
  const [edgeTarget, setEdgeTarget] = useState('')
  const [edgeType, setEdgeType] = useState('derived')
  // 第五、六张卡（监控/自测 与 迁移/流式）的动作忙态同样按动作记账（t488）。
  const opsBusyRef = useRef<Set<string>>(new Set())
  const [opsBusyActions, setOpsBusyActions] = useState<ReadonlySet<string>>(new Set())
  const syncOpsBusy = () => setOpsBusyActions(new Set(opsBusyRef.current))
  const [edgeLoading, setEdgeLoading] = useState(false)
  const [deletingEdge, setDeletingEdge] = useState<string | null>(null)
  // t72：注销是逐行的写动作，在途时同一行 loading、其它行 disabled。
  // ref 是并发下的权威（同步读改写），state 只为触发渲染。
  const deletingDatasetRef = useRef<string | null>(null)
  const [deletingDatasetId, setDeletingDatasetId] = useState<string | null>(null)
  const [qaFile, setQaFile] = useState('')
  const [snapshot, setSnapshot] = useState<QualitySnapshotResponse | null>(null)
  const [suiteResult, setSuiteResult] = useState<TestSuiteResponse | null>(null)
  const [wsIn, setWsIn] = useState('')
  const [migOut, setMigOut] = useState('')
  const [migRules, setMigRules] = useState<string[]>([])
  // A317：迁移的二次确认框受控打开 —— 判空在确认之前，只有真要写盘时才弹。
  const [migrateConfirmOpen, setMigrateConfirmOpen] = useState(false)
  const [migration, setMigration] = useState<MigrationResponse | null>(null)
  const [stOut, setStOut] = useState('')
  const [stOp, setStOp] = useState('')
  const [stChunk, setStChunk] = useState<number | null>(null)
  const [stFmt, setStFmt] = useState('')
  const [streamReport, setStreamReport] = useState<StreamReportResponse | null>(null)
  // 依赖诊断自取一面（L236）：与综合状态里那份逐字节相同，但它走的是不碰管道的端点
  const [deps, setDeps] = useState<DependencyDiagnostics | null>(null)
  const [depsLoading, setDepsLoading] = useState(false)
  const [depsError, setDepsError] = useState<string | null>(null)
  const [statusError, setStatusError] = useState<string | null>(null)
  // 清空响应缓存那颗按钮的请求中状态（与统计刷新分开：刷新走 refresh 的 loading）
  const [cacheClearing, setCacheClearing] = useState(false)

  const refresh = async () => {
    setLoading(true)
    try {
      setStatus(await getServiceStatus())
      setStatusError(null)
    } catch (err) {
      const detail = apiErrorDetail(err, '获取服务状态失败，请确认后端已启动')
      setStatusError(detail)
      message.error(apiErrorDetail(err, '获取服务状态失败，请确认后端已启动'))
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    refresh()
  }, [])

  const refreshDeps = async () => {
    setDepsLoading(true)
    setDepsError(null)
    try {
      setDeps(await systemDependencies())
    } catch (err) {
      const detail = apiErrorDetail(err, '获取依赖诊断失败')
      setDepsError(detail)
      // 首载失败 deps 本为 null；只有刷新失败才保留上次读数
      message.error(apiErrorDetail(err, '获取依赖诊断失败'))
    } finally {
      setDepsLoading(false)
    }
  }

  useEffect(() => {
    refreshDeps()
  }, [])

  const handleClearResponseCache = async () => {
    setCacheClearing(true)
    try {
      const result = await clearResponseCache()
      message.success(result.message || `已清空 ${result.cleared} 条响应缓存`)
      // 重新拉一次 /api/status：不清的话页面还挂着清空前的读数
      await refresh()
    } catch (err) {
      message.error(apiErrorDetail(err, '清空响应缓存失败'))
    } finally {
      setCacheClearing(false)
    }
  }

  const refreshVector = async () => {
    setVectorLoading(true)
    try {
      setVector(await getVectorStatus())
      setVectorError('')
      setVectorLastOkAt(Date.now())
    } catch (err) {
      const detail = apiErrorDetail(err, '获取向量库状态失败')
      // 不丢旧读数：失败只记在错误面上，标记由渲染层按「有没有旧数据」决定
      setVectorError(detail)
    } finally {
      setVectorLoading(false)
    }
  }

  // 向量库那一面单独取、单独报错：它失败不该把整页服务状态一起拖掉
  useEffect(() => {
    refreshVector()
  }, [])

  const refreshBackups = async () => {
    setBackupsLoading(true)
    // 列表一变，上一次逐只哈希的读数就可能是关于已被删掉的备份 ⇒ 一起清掉，不留旧判决
    setVerifyRows(null)
    try {
      setBackups((await listBackups()).backups)
      setBackupsError('')
      setBackupsLastOkAt(Date.now())
    } catch (err) {
      const detail = apiErrorDetail(err, '获取备份列表失败')
      setBackupsError(detail)
    } finally {
      setBackupsLoading(false)
    }
  }

  useEffect(() => {
    refreshBackups()
  }, [])

  // 本页六处候选都是**服务端上的路径**，不是浏览器里的文件；宽档一次取回六处共用（A304 / L251）。
  // 这一面失败只影响候选，不该连带把备份列表也判死，所以只清候选并报一句。
  useEffect(() => {
    getBackupSourceCandidates()
      .then((result) => setDataFiles(result.files.map((file) => file.path)))
      .catch((err) => {
        setDataFiles([])
        message.error(apiErrorDetail(err, '获取数据文件列表失败，备份源需手填路径'))
      })
  }, [])

  const handleCreateBackup = async () => {
    if (!sourceFile) {
      message.warning('先填要备份的那份服务端数据文件')
      return
    }
    busyRef.current.add('create')
    syncBusy()
    try {
      const info = await createBackup(sourceFile, { name: backupName })
      message.success(`已备份 ${info.item_count} 条 ⇒ ${info.backup_id}`)
      setBackupName('')
      await refreshBackups()
    } catch (err) {
      message.error(apiErrorDetail(err, '创建备份失败'))
    } finally {
      busyRef.current.delete('create')
      syncBusy()
    }
  }

  const handleRestore = async (row: BackupInfo) => {
    if (!restoreTarget) {
      message.warning('先填恢复目标文件名')
      return
    }
    const busyKey = backupBusyKey('restore', row)
    if (busyRef.current.has(busyKey) || busyRef.current.has(backupBusyKey('delete', row))) return
    busyRef.current.add(busyKey)
    syncBusy()
    try {
      const result = await restoreBackup(row.backup_id, restoreTarget)
      message.success(`已恢复 ${result.item_count} 条 ⇒ ${result.output_path}`)
    } catch (err) {
      message.error(apiErrorDetail(err, '恢复备份失败'))
    } finally {
      busyRef.current.delete(busyKey)
      syncBusy()
    }
  }

  const handleDelete = async (row: BackupInfo) => {
    const busyKey = backupBusyKey('delete', row)
    if (busyRef.current.has(busyKey) || busyRef.current.has(backupBusyKey('restore', row))) return
    busyRef.current.add(busyKey)
    syncBusy()
    try {
      await deleteBackup(row.backup_id)
      message.success(`已删除备份 ${row.backup_id}`)
      await refreshBackups()
    } catch (err) {
      message.error(apiErrorDetail(err, '删除备份失败'))
    } finally {
      busyRef.current.delete(busyKey)
      syncBusy()
    }
  }

  /**
   * 完整性是「点一次查一次」，不随列表自动刷：这一只端点要把目录下每份文件读一遍并算
   * sha256（本路由里最慢的读操作），不该在每次进页面时替用户付这笔钱。查完的结果留在
   * `verifyRows` 里，直到下一次刷新列表或清理动作把它清掉——留着旧读数比假装它在动更好。
   */
  const handleVerify = async () => {
    busyRef.current.add('verify')
    syncBusy()
    try {
      const result = await verifyBackups()
      setVerifyRows(result.results)
      const broken = result.results.filter((item) => !item.checksum_match)
      if (broken.length) {
        message.warning(`${broken.length} 只备份的校验和对不上，恢复它们会拿 409`)
      } else {
        message.success(`已校验 ${result.results.length} 只备份，全部对得上`)
      }
    } catch (err) {
      setVerifyRows(null)
      message.error(apiErrorDetail(err, '校验备份完整性失败'))
    } finally {
      busyRef.current.delete('verify')
      syncBusy()
    }
  }

  const handleCleanup = async () => {
    busyRef.current.add('cleanup')
    syncBusy()
    try {
      const result = await cleanupBackups({ maxBackups: keepCount })
      message.success(`已删除 ${result.deleted_count} 只旧备份，保留最新 ${result.max_backups} 只`)
      setVerifyRows(null)
      await refreshBackups()
    } catch (err) {
      message.error(apiErrorDetail(err, '清理旧备份失败'))
    } finally {
      busyRef.current.delete('cleanup')
      syncBusy()
    }
  }

  // 血缘两面独立取数、独立报错，任一失败不连带判死其它卡
  // t582：挂载取数与写后刷新可重叠，用递增序号丢弃过期响应，避免旧空快照覆盖刚登记/建边的结果
  const lineageSeqRef = useRef(0)
  const refreshLineage = async () => {
    const seq = ++lineageSeqRef.current
    setDatasetsLoading(true)
    setGraphLoading(true)
    setDatasetsError(null)
    setGraphError(null)
    try {
      const result = await listDependencyDatasets()
      if (seq === lineageSeqRef.current) setDatasets(result.datasets)
    } catch (err) {
      if (seq === lineageSeqRef.current) {
        setDatasets(null)
        const detail = apiErrorDetail(err, '获取已登记数据集失败')
        setDatasetsError(detail)
        message.error(apiErrorDetail(err, '获取已登记数据集失败'))
      }
    } finally {
      if (seq === lineageSeqRef.current) setDatasetsLoading(false)
    }
    if (seq !== lineageSeqRef.current) return
    try {
      const result = await getDependencyGraph()
      if (seq === lineageSeqRef.current) setGraph(result)
    } catch (err) {
      if (seq === lineageSeqRef.current) {
        setGraph(null)
        const detail = apiErrorDetail(err, '获取数据集依赖图失败')
        setGraphError(detail)
        message.error(apiErrorDetail(err, '获取数据集依赖图失败'))
      }
    } finally {
      if (seq === lineageSeqRef.current) setGraphLoading(false)
    }
  }

  useEffect(() => {
    refreshLineage()
  }, [])

  // t72：注册表一变就 prune 悬空选择。注销（本页或别的会话）之后下拉里不能再留着一个
  // 已不存在的 id 假装还能建边；取列表失败时 datasets 为 null，此时不动用户已选的。
  useEffect(() => {
    if (!datasets) return
    const ids = new Set(datasets.map((ds) => ds.dataset_id))
    setEdgeSource((prev) => (prev && !ids.has(prev) ? '' : prev))
    setEdgeTarget((prev) => (prev && !ids.has(prev) ? '' : prev))
  }, [datasets])

  const handleRegisterDataset = async () => {
    if (!dsName) {
      message.warning('先填数据集名称——登记 id 只由名字算出来')
      return
    }
    if (!dsFile) {
      message.warning('先填要登记的那份服务端数据文件')
      return
    }
    setDsBusy(true)
    try {
      const info = await registerDependencyDataset(dsName, dsFile, {
        description: dsDesc,
        // 中英文逗号都当分隔符：这一格是自由输入，不是受控多选
        tags: dsTags
          .split(/[,，]/)
          .map((tag) => tag.trim())
          .filter(Boolean),
      })
      message.success(`已登记 ${info.name}（${info.dataset_id}，${info.item_count} 条）`)
      setDsName('')
      setDsDesc('')
      setDsTags('')
      await refreshLineage()
    } catch (err) {
      message.error(apiErrorDetail(err, '登记数据集失败'))
    } finally {
      setDsBusy(false)
    }
  }

  // 下拉只列已登记的数据集：手敲一个不存在的 id 后端也会收下（开放 SDK），页面却会说「已建立」
  const edgeDatasetOptions = (datasets ?? []).map((ds) => ({
    value: ds.dataset_id,
    label: `${ds.name}（${ds.dataset_id}）`,
  }))

  const handleAddEdge = async () => {
    if (!edgeSource || !edgeTarget) {
      message.warning('先选源数据集和目标数据集')
      return
    }
    if (edgeSource === edgeTarget) {
      message.warning('源数据集和目标数据集不能是同一个——那会形成自环')
      return
    }
    setEdgeLoading(true)
    try {
      await addDependencyEdge({
        sourceDataset: edgeSource,
        targetDataset: edgeTarget,
        dependencyType: edgeType,
      })
      message.success('依赖边已建立')
      setEdgeSource('')
      setEdgeTarget('')
      await refreshLineage()
    } catch (err) {
      message.error(apiErrorDetail(err, '建边失败'))
    } finally {
      setEdgeLoading(false)
    }
  }

  const handleDeleteDataset = async (datasetId: string) => {
    // t72：连点/多行并发时只放行一次 DELETE（ref 同步判定，state 更新是异步的）
    if (deletingDatasetRef.current) return
    deletingDatasetRef.current = datasetId
    setDeletingDatasetId(datasetId)
    try {
      const receipt = await deleteDependencyDataset(datasetId)
      message.success(receipt.deleted ? '已注销（连边一起清掉）' : '这个 id 本来就不在注册表里')
      // 不等刷新：即使列表重取失败，已注销的 id 也不能留在下拉与内部状态里
      setEdgeSource((prev) => (prev === datasetId ? '' : prev))
      setEdgeTarget((prev) => (prev === datasetId ? '' : prev))
      await refreshLineage()
    } catch (err) {
      message.error(apiErrorDetail(err, '注销失败'))
    } finally {
      deletingDatasetRef.current = null
      setDeletingDatasetId(null)
    }
  }

  const handleDeleteEdge = async (edge: DependencyGraphEdge) => {
    const key = `${edge.source}->${edge.target}`
    if (deletingEdge) return
    setDeletingEdge(key)
    try {
      const receipt: DependencyEdgeDeleteResponse = await deleteDependencyEdge({
        sourceDataset: edge.source,
        targetDataset: edge.target,
      })
      message.success(receipt.deleted ? '依赖边已删除' : '这条依赖边已不存在')
      await refreshLineage()
    } catch (err) {
      message.error(apiErrorDetail(err, '删除依赖边失败'))
    } finally {
      setDeletingEdge(null)
    }
  }

  // 监控与自测都是「读一份数据、回一份判决」，不写盘也不挂门禁，所以共用一格输入、各自报错
  const handleMonitor = async () => {
    if (!qaFile) {
      message.warning('先填要做质量监控的那份服务端数据文件')
      return
    }
    opsBusyRef.current.add('monitor')
    syncOpsBusy()
    try {
      setSnapshot(await runQualityMonitor(qaFile))
    } catch (err) {
      setSnapshot(null)
      message.error(apiErrorDetail(err, '质量监控失败'))
    } finally {
      opsBusyRef.current.delete('monitor')
      syncOpsBusy()
    }
  }

  const handleAutoTest = async () => {
    if (!qaFile) {
      message.warning('先填要跑自动化测试的那份服务端数据文件')
      return
    }
    opsBusyRef.current.add('auto-test')
    syncOpsBusy()
    try {
      const result = await runDatasetAutoTest(qaFile)
      setSuiteResult(result)
      message.success(
        `通过率 ${(result.pass_rate * 100).toFixed(0)}%（${result.passed_tests}/${result.total_tests}）`,
      )
    } catch (err) {
      setSuiteResult(null)
      message.error(apiErrorDetail(err, '自动化测试失败'))
    } finally {
      opsBusyRef.current.delete('auto-test')
      syncOpsBusy()
    }
  }

  // 迁移是**破坏性**的：字段被改名，输入输出同一个文件时就地改写（服务端放行）⇒ 二次确认
  //
  // A317：二次确认框是**为一次破坏性写盘授权**用的，所以它只该在真要写盘时出现。
  // 改前两格判空都挂在 `onConfirm` 指向的那个函数里 ⇒ 交互顺序是「点『迁移结构』→
  // 先读一段『迁移会改字段名』的警告 → 点『照改』→ 才发现自己没填东西」：
  // 授权语义被空表单消耗掉了一次，而真正要拦的那次点击与这次白确认长得一模一样。
  // 修法取「判空提到确认之前」：两格判空抽成 `checkMigrateInput`，确认框受控打开
  // （`open` + `onOpenChange`），打开动作先过判空；`handleMigrate` 里那两道保留作
  // 第二道防线（确认框是异步渲染的，字段可能在打开与确认之间被清空）。
  const checkMigrateInput = (): boolean => {
    if (!wsIn) {
      message.warning('先填要迁移的那份服务端数据文件')
      return false
    }
    if (!migOut) {
      message.warning('先填迁移产物的文件名')
      return false
    }
    return true
  }

  const handleMigrate = async () => {
    setMigrateConfirmOpen(false)
    if (!checkMigrateInput()) return
    opsBusyRef.current.add('migrate')
    syncOpsBusy()
    try {
      const result = await migrateDataset(wsIn, migOut, { rules: migRules })
      setMigration(result)
      message.success(
        `已迁移 ${result.migrated_items}/${result.total_items} 条 ⇒ ${result.target_path}`,
      )
    } catch (err) {
      setMigration(null)
      message.error(apiErrorDetail(err, '迁移数据集失败'))
    } finally {
      opsBusyRef.current.delete('migrate')
      syncOpsBusy()
    }
  }

  const handleStream = async () => {
    if (!wsIn) {
      message.warning('先填要流式处理的那份服务端数据文件')
      return
    }
    if (!stOut) {
      message.warning('先填流式产物的文件名')
      return
    }
    opsBusyRef.current.add('stream')
    syncOpsBusy()
    try {
      const report = await streamProcess(wsIn, stOut, {
        operation: stOp,
        chunkSize: stChunk ?? undefined,
        outputFormat: stFmt,
      })
      setStreamReport(report)
      message.success(`读入 ${report.total_input} 条，写出 ${report.total_output} 条`)
    } catch (err) {
      setStreamReport(null)
      message.error(apiErrorDetail(err, '流式处理失败'))
    } finally {
      opsBusyRef.current.delete('stream')
      syncOpsBusy()
    }
  }

  // 依赖诊断的两个来源：自己那条端点优先（不碰管道），首载失败时退回综合状态里那一份
  const diag = deps ?? status?.dependencies ?? null
  // t342：响应缓存读数。null（后端未启用）与缺键（旧后端）同渲染「未启用缓存」，
  // 不折成 0 —— 与上面重试读数同一条判据。
  const cache = status?.response_cache ?? null

  const installedRows = Object.entries(diag?.installed || {}).map(([name, available]) => ({
    name,
    available,
  }))

  return (
    <div>
      <Card
        title="服务状态"
        style={{ marginBottom: 16 }}
        extra={
          <Button onClick={refresh} loading={loading}>
            刷新
          </Button>
        }
      >
        {statusError && status && (
          <Alert
            type="warning"
            showIcon
            style={{ marginBottom: 16 }}
            title="服务状态刷新失败，显示的是上次读数"
            description={statusError}
          />
        )}
        <Row gutter={16}>
          <Col span={6}>
            <Statistic
              title="运行状态"
              value={
                status?.status === 'ok' ? '正常' : status?.status === 'degraded' ? '降级' : '未知'
              }
              styles={{ content: { color: status?.status === 'ok' ? '#3f8600' : '#cf1322' } }}
            />
          </Col>
          <Col span={6}>
            <Statistic title="版本" value={status?.version || '-'} />
          </Col>
          <Col span={6}>
            <Statistic title="默认模型" value={status?.model_default || '-'} />
          </Col>
          <Col span={6}>
            <Statistic
              title="模型可用"
              value={status ? (status.model_available ? '是' : '否') : '-'}
              styles={{
                content: {
                  color: status?.model_available ? '#3f8600' : '#cf1322',
                },
              }}
            />
          </Col>
        </Row>
        {/*
          三个读数共用一条判据：`== null`（松散比较）。
          ⚠️ 必须是 `== null` 而不是 `=== null`：契约明示「无后端」回 null，
          但**旧后端根本不发这些键**（运行时是 undefined）。只判 `=== null` 时
          `undefined.toFixed(1)` 会把整个页面抛崩（2026-10-25 实测），
          而另两格会渲染出字面量 "undefined"。缺键与 null 同渲染「无后端」；
          0 仍是 0 ——「后端在、重试过 0 次」是另一句话，这里不折。
        */}
        <Row gutter={16} style={{ marginTop: 16 }}>
          <Col span={6}>
            <Statistic
              title="模型重试次数"
              value={
                status
                  ? status.model_retry_count == null
                    ? '无后端'
                    : status.model_retry_count
                  : '-'
              }
            />
          </Col>
          <Col span={6}>
            <Statistic
              title="重试等待（秒）"
              value={
                status
                  ? status.model_retry_wait_seconds == null
                    ? '无后端'
                    : status.model_retry_wait_seconds
                  : '-'
              }
            />
          </Col>
          <Col span={6}>
            <Statistic
              title="累计生成耗时（秒）"
              value={
                status
                  ? status.model_generate_seconds == null
                    ? '无后端'
                    : Number(status.model_generate_seconds.toFixed(1))
                  : '-'
              }
            />
          </Col>
        </Row>
        <div style={{ marginTop: 8, fontSize: 12, opacity: 0.75 }}>
          累计生成耗时只算真实 API
          调用的墙上时间，不含缓存命中与退避等待；「无后端」是后端未上报（管道或模型后端缺失），与后端在、读数为
          0 不折。
        </div>
        <Row gutter={16} style={{ marginTop: 16 }}>
          <Col span={6}>
            <Statistic
              title="缓存条目"
              value={status ? (cache ? cache.entries : '未启用缓存') : '-'}
            />
          </Col>
          <Col span={6}>
            <Statistic
              title="缓存大小"
              value={status ? (cache ? formatBytes(cache.total_size_bytes) : '未启用缓存') : '-'}
            />
          </Col>
          <Col span={6}>
            <Statistic
              title="缓存命中 / 未命中"
              value={status ? (cache ? `${cache.hits} / ${cache.misses}` : '未启用缓存') : '-'}
            />
          </Col>
          <Col span={6}>
            <Statistic
              title="缓存命中率"
              value={
                status ? (cache ? `${(cache.hit_rate * 100).toFixed(1)}%` : '未启用缓存') : '-'
              }
            />
          </Col>
        </Row>
        <div style={{ marginTop: 8 }}>
          <Popconfirm
            title="清空响应缓存？"
            description="只清磁盘上的模型响应缓存，不动数据文件；清空后统计归零。"
            okText="清空"
            cancelText="取消"
            okButtonProps={{ danger: true }}
            onConfirm={handleClearResponseCache}
            disabled={!cache}
          >
            <Button danger size="small" loading={cacheClearing} disabled={!cache}>
              清空响应缓存
            </Button>
          </Popconfirm>
        </div>
        <div style={{ marginTop: 8, fontSize: 12, opacity: 0.75 }}>
          「无后端」是 <code>null</code>，不是 0；<code>/api/health</code> 不含这些字段。
        </div>
      </Card>

      <Card
        title="依赖诊断"
        style={{ marginBottom: 16 }}
        extra={
          <Button onClick={refreshDeps} loading={depsLoading} aria-label="刷新依赖诊断">
            刷新
          </Button>
        }
      >
        {depsLoading && !diag ? (
          <Alert type="info" showIcon title="正在加载依赖诊断…" />
        ) : !diag ? (
          <Alert
            type="error"
            showIcon
            title="依赖诊断未取到"
            description={depsError || statusError || '请确认后端已启动后重试'}
          />
        ) : (
          <>
            {statusError && (
              <Alert
                type="warning"
                showIcon
                style={{ marginBottom: 16 }}
                title="综合状态没取到，这份依赖诊断来自不碰管道的那条端点"
                description={statusError}
              />
            )}
            {depsError && (
              <Alert
                type="warning"
                showIcon
                style={{ marginBottom: 16 }}
                title={deps === null ? '依赖诊断未取到' : '依赖诊断刷新失败，显示的是上次读数'}
                description={depsError}
              />
            )}
            <Alert
              type={diag.all_required_present ? 'success' : 'warning'}
              showIcon
              style={{ marginBottom: 16 }}
              title={
                diag.all_required_present
                  ? `必需依赖齐备（共 ${diag.available_count} 项可用）`
                  : '缺少必需依赖，部分功能将不可用'
              }
              description={
                diag.all_required_present ? undefined : (
                  <span>缺失：{diag.missing.join('、') || '未知'}</span>
                )
              }
            />

            {diag && (
              <Row gutter={16}>
                <Col span={12}>
                  <Card title="依赖明细">
                    <Table
                      size="small"
                      rowKey="name"
                      pagination={false}
                      columns={[
                        { title: '依赖', dataIndex: 'name' },
                        {
                          title: '状态',
                          dataIndex: 'available',
                          width: 100,
                          render: (available: boolean) => (
                            <Tag color={available ? 'green' : 'red'}>
                              {available ? '已安装' : '未安装'}
                            </Tag>
                          ),
                        },
                      ]}
                      dataSource={installedRows}
                    />
                  </Card>
                </Col>
                <Col span={12}>
                  <Card title="降级功能">
                    {(diag.degraded_features || []).length > 0 ? (
                      <Space wrap>
                        {diag.degraded_features.map((feature) => (
                          <Tag key={feature} color="orange">
                            {feature}
                          </Tag>
                        ))}
                      </Space>
                    ) : (
                      <Alert type="success" showIcon title="没有功能因依赖缺失而降级" />
                    )}
                  </Card>
                </Col>
              </Row>
            )}
          </>
        )}
      </Card>

      <Card
        title="向量库状态"
        style={{ marginTop: 16 }}
        extra={
          <Button aria-label="刷新向量库状态" onClick={refreshVector} loading={vectorLoading}>
            刷新
          </Button>
        }
      >
        {vectorError && (
          <ResultError
            style={{ marginBottom: 12 }}
            title={vector ? '向量库状态刷新失败' : '向量库状态未取到'}
            detail={vectorError}
            staleAt={vector ? vectorLastOkAt : null}
            onRetry={refreshVector}
          />
        )}
        {vector ? (
          <>
            <Row gutter={16}>
              <Col span={6}>
                <Statistic
                  title="自动建库"
                  value={vector.enabled ? '开' : '关'}
                  styles={{ content: { color: vector.enabled ? '#3f8600' : '#cf1322' } }}
                />
              </Col>
              <Col span={6}>
                <Statistic
                  title="磁盘索引"
                  value={vector.exists ? '已存在' : '不存在'}
                  styles={{ content: { color: vector.exists ? '#3f8600' : '#cf1322' } }}
                />
              </Col>
              <Col span={6}>
                <Statistic title="向量条数" value={vector.count} />
              </Col>
              <Col span={6}>
                <Statistic title="维度" value={vector.dimension} />
              </Col>
            </Row>
            <Space wrap style={{ marginTop: 12 }}>
              <Tag color="blue">backend: {vector.backend}</Tag>
              <Tag color="purple">collection: {vector.collection}</Tag>
              <Tag>storage_dir: {vector.storage_dir || '未配置'}</Tag>
            </Space>
          </>
        ) : vectorError ? null : (
          <Alert type="warning" showIcon title="向量库状态未取到" />
        )}
      </Card>

      <Card
        title="数据备份"
        style={{ marginTop: 16 }}
        extra={
          <Button aria-label="刷新备份列表" onClick={refreshBackups} loading={backupsLoading}>
            刷新
          </Button>
        }
      >
        {backupsError && (
          <ResultError
            style={{ marginBottom: 12 }}
            title={backups ? '备份列表刷新失败' : '备份列表未取到'}
            detail={backupsError}
            staleAt={backups ? backupsLastOkAt : null}
            onRetry={refreshBackups}
          />
        )}
        <Space wrap>
          <AutoComplete
            aria-label="备份源文件"
            placeholder="服务端数据文件路径"
            style={{ width: 280 }}
            value={sourceFile}
            onChange={(value) => setSourceFile(value)}
            options={dataFiles.map((path) => ({ value: path }))}
          />
          <Input
            aria-label="备份名称"
            placeholder="备份名称（留空则用时间戳 id）"
            style={{ width: 240 }}
            value={backupName}
            onChange={(e) => setBackupName(e.target.value)}
          />
          <Button
            type="primary"
            aria-label="创建备份"
            loading={busyActions.has('create')}
            onClick={handleCreateBackup}
          >
            创建备份
          </Button>
        </Space>

        <Space wrap style={{ marginTop: 12 }}>
          <Input
            aria-label="恢复目标文件名"
            placeholder="恢复目标文件名，如 restored.json"
            style={{ width: 280 }}
            value={restoreTarget}
            onChange={(e) => setRestoreTarget(e.target.value)}
          />
          <span style={{ fontSize: 12, opacity: 0.75 }}>
            填目标文件名后点「恢复」，会覆盖同名目标
          </span>
        </Space>

        <Space wrap style={{ marginTop: 12 }}>
          <Button
            aria-label="校验备份完整性"
            loading={busyActions.has('verify')}
            onClick={handleVerify}
          >
            校验完整性
          </Button>
          <InputNumber
            aria-label="保留备份份数"
            min={1}
            precision={0}
            style={{ width: 96 }}
            value={keepCount}
            onChange={(value) => setKeepCount(value ?? 1)}
          />
          <Popconfirm
            title={`只保留最新 ${keepCount} 份备份？`}
            description="按时间从新到旧排序，多出的连文件一起删掉"
            onConfirm={handleCleanup}
          >
            <Button danger aria-label="清理旧备份" loading={busyActions.has('cleanup')}>
              清理旧备份
            </Button>
          </Popconfirm>
        </Space>

        {backups ? (
          <Table
            size="small"
            style={{ marginTop: 12 }}
            // L250 之前写出的索引可以有两行同 id（同名创建两次时旧行也留着），所以行键继续拼
            // 时间戳兜住存量形状；不用 antd 那个 `index` 形参——它已被标记 deprecated
            rowKey={backupRowKey}
            dataSource={backups}
            pagination={false}
            columns={[
              {
                title: '备份 id',
                dataIndex: 'backup_id',
                // A335 / L329：回执多了 `name` 那一格 = **调用方自己起的那个名字**
                // （没给就是 `null`，那时 id 是服务端编的 `backup_<YYYYmmdd_HHMMSS>`）。
                // 给了名字时 `name` **逐字等于** `backup_id`（`backup_id = name or backup_<ts>`）
                // ⇒ 另开一列会把同一串字印两遍 ⇒ 改成在**自动生成**的那几行标一个记号，
                // 这一列就从「读 id 猜来源」变成「一眼看得出哪几只是我起的」。
                render: (backupId: string, row: BackupInfo) => (
                  <Space size={4}>
                    <span>{backupId}</span>
                    {row.name === null ? <Tag>自动生成</Tag> : null}
                  </Space>
                ),
              },
              { title: '时间', dataIndex: 'timestamp', width: 190 },
              { title: '条数', dataIndex: 'item_count', width: 70 },
              { title: '字节', dataIndex: 'file_size', width: 80 },
              {
                title: '校验和（sha256）',
                dataIndex: 'checksum',
                width: 130,
                render: (checksum: string) => <span title={checksum}>{checksum.slice(0, 12)}</span>,
              },
              {
                title: '操作',
                width: 150,
                render: (_: unknown, row: BackupInfo) => (
                  <Space>
                    <Popconfirm
                      title={`恢复备份 ${row.backup_id}？`}
                      description="会用该备份覆盖上面填的目标文件，原内容不可撤销。"
                      okText="恢复"
                      cancelText="取消"
                      onConfirm={() => handleRestore(row)}
                    >
                      <Button
                        size="small"
                        aria-label={`恢复备份 ${row.backup_id}`}
                        loading={busyActions.has(backupBusyKey('restore', row))}
                        disabled={busyActions.has(backupBusyKey('delete', row))}
                      >
                        恢复
                      </Button>
                    </Popconfirm>
                    <Popconfirm
                      title={`删除备份 ${row.backup_id}？`}
                      description="同 id 索引与文件一起删除"
                      onConfirm={() => handleDelete(row)}
                    >
                      <Button
                        size="small"
                        danger
                        aria-label={`删除备份 ${row.backup_id}`}
                        loading={busyActions.has(backupBusyKey('delete', row))}
                        disabled={busyActions.has(backupBusyKey('restore', row))}
                      >
                        删除
                      </Button>
                    </Popconfirm>
                  </Space>
                ),
              },
            ]}
          />
        ) : backupsError ? null : (
          <Alert type="warning" showIcon style={{ marginTop: 12 }} title="备份列表未取到" />
        )}

        {verifyRows ? (
          <Table
            size="small"
            style={{ marginTop: 12 }}
            rowKey={(row) => `${row.backup_id}#${row.timestamp}`}
            dataSource={verifyRows}
            pagination={false}
            columns={[
              { title: '备份 id', dataIndex: 'backup_id' },
              { title: '时间', dataIndex: 'timestamp', width: 190 },
              { title: '条数', dataIndex: 'item_count', width: 70 },
              {
                title: '文件在不在',
                dataIndex: 'exists',
                width: 110,
                render: (exists: boolean) =>
                  exists ? <Tag>在</Tag> : <Tag color="red">文件丢了</Tag>,
              },
              {
                title: '校验和',
                dataIndex: 'checksum_match',
                width: 110,
                render: (match: boolean, row: BackupVerifyEntry) =>
                  match ? (
                    <Tag color="green">对得上</Tag>
                  ) : (
                    <Tag color="red">{row.exists ? '对不上' : '没法比'}</Tag>
                  ),
              },
            ]}
          />
        ) : null}

        <div style={{ marginTop: 8, fontSize: 12, opacity: 0.75 }}>
          源文件与恢复目标共用白名单：越界绝对路径 403「路径超出允许的数据目录范围」，含 ..
          400「路径包含非法组件」，空目标 400「文件路径 不能为 空」。候选下拉取自
          /api/data/list?all_files=true（默认档只列 train_data*.json）；白名单外路径可手填。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          备份 id
          即创建时填的名称（留空由服务端生成）。同名备份会覆盖同一份文件，索引同步更新；删除按 id
          一次全清（含旧索引遗留同名行）。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          恢复前校验 checksum（sha256）：不匹配它现在**会拦** 409，一个字节都不写；回执落点键为
          output_path。「校验完整性」对索引登记的每一行逐份哈希，点一次查一次，零字节文件按丢失计。
        </div>
        {/* prettier-ignore */}
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          「清理旧备份」与「校验完整性」现已有 HTTP 入口：前者写操作需 X-API-Key（配置管理 → 写操作鉴权），后者只读。「保留份数」送的是保留条数，页面把下限钉在 1。backup_dir
          落在白名单首个根目录下的 .backups，与备份这一族端点同一份；CLI 自 L244 起也是六档，verify
          判负退出码 1。
        </div>
      </Card>

      <Card
        title="数据集血缘"
        style={{ marginTop: 16 }}
        extra={
          <Button onClick={refreshLineage} loading={datasetsLoading || graphLoading}>
            刷新
          </Button>
        }
      >
        <Space wrap>
          <Input
            aria-label="数据集名称"
            placeholder="数据集名称（登记 id 只由它算）"
            style={{ width: 220 }}
            value={dsName}
            onChange={(e) => setDsName(e.target.value)}
          />
          <AutoComplete
            aria-label="数据集源文件"
            placeholder="服务端数据文件路径"
            style={{ width: 280 }}
            value={dsFile}
            onChange={(value) => setDsFile(value)}
            options={dataFiles.map((path) => ({ value: path }))}
          />
          <Input
            aria-label="数据集描述"
            placeholder="描述"
            style={{ width: 180 }}
            value={dsDesc}
            onChange={(e) => setDsDesc(e.target.value)}
          />
          <Input
            aria-label="数据集标签"
            placeholder="标签，逗号分隔"
            style={{ width: 180 }}
            value={dsTags}
            onChange={(e) => setDsTags(e.target.value)}
          />
          <Button
            type="primary"
            aria-label="登记数据集"
            loading={dsBusy}
            onClick={handleRegisterDataset}
          >
            登记数据集
          </Button>
        </Space>

        <Space size="small" wrap style={{ marginTop: 12 }}>
          <Select
            size="small"
            style={{ width: 250 }}
            aria-label="源数据集"
            placeholder="源数据集（从已登记的里选）"
            value={edgeSource || undefined}
            options={edgeDatasetOptions}
            onChange={(value: string) => setEdgeSource(value)}
          />
          <Select
            size="small"
            style={{ width: 250 }}
            aria-label="目标数据集"
            placeholder="目标数据集（从已登记的里选）"
            value={edgeTarget || undefined}
            options={edgeDatasetOptions}
            onChange={(value: string) => setEdgeTarget(value)}
          />
          <Select
            size="small"
            style={{ width: 170 }}
            aria-label="依赖类型"
            value={edgeType}
            options={DEPENDENCY_TYPE_OPTIONS}
            onChange={(value: string) => setEdgeType(value)}
          />
          <Button size="small" type="primary" loading={edgeLoading} onClick={handleAddEdge}>
            建立依赖边
          </Button>
        </Space>

        {datasets || datasetsLoading ? (
          <Table
            size="small"
            style={{ marginTop: 12 }}
            rowKey="dataset_id"
            loading={datasetsLoading}
            dataSource={datasets ?? []}
            pagination={false}
            columns={[
              { title: '名称', dataIndex: 'name' },
              { title: '登记 id', dataIndex: 'dataset_id', width: 100 },
              { title: '条数', dataIndex: 'item_count', width: 70 },
              {
                title: '描述',
                dataIndex: 'description',
                render: (description: string) =>
                  description || <span style={{ opacity: 0.45 }}>（空）</span>,
              },
              {
                title: '标签',
                dataIndex: 'tags',
                width: 160,
                render: (tags: string[]) =>
                  tags.length > 0 ? (
                    tags.map((tag) => <Tag key={tag}>{tag}</Tag>)
                  ) : (
                    <span style={{ opacity: 0.45 }}>（无）</span>
                  ),
              },
              { title: '服务端路径', dataIndex: 'path', ellipsis: true },
              { title: '更新时间', dataIndex: 'updated_at', width: 190 },
              {
                title: '操作',
                key: 'actions',
                width: 90,
                render: (_: unknown, record: DatasetRegistryEntry) => (
                  <Popconfirm
                    title="注销后与它相连的边会一起清掉"
                    onConfirm={() => handleDeleteDataset(record.dataset_id)}
                  >
                    <Button
                      size="small"
                      danger
                      aria-label={`注销数据集 ${record.name}`}
                      loading={deletingDatasetId === record.dataset_id}
                      disabled={
                        deletingDatasetId !== null && deletingDatasetId !== record.dataset_id
                      }
                    >
                      注销
                    </Button>
                  </Popconfirm>
                ),
              },
            ]}
          />
        ) : (
          <Alert
            type="error"
            showIcon
            style={{ marginTop: 12 }}
            title="已登记数据集未取到"
            description={datasetsError || '请稍后重试'}
          />
        )}

        {graphLoading && !graph ? (
          <Alert type="info" showIcon style={{ marginTop: 12 }} title="正在加载数据集依赖图…" />
        ) : !graph ? (
          <Alert
            type="error"
            showIcon
            style={{ marginTop: 12 }}
            title="数据集依赖图未取到"
            description={graphError || '请稍后重试'}
          />
        ) : (
          <>
            <Row gutter={16} style={{ marginTop: 12 }}>
              <Col span={6}>
                <Statistic title="图中节点" value={graph.nodes.length} />
              </Col>
              <Col span={6}>
                <Statistic title="图中边" value={graph.edges.length} />
              </Col>
              <Col span={12}>
                <Statistic
                  title="校验问题"
                  value={graph.issues.length}
                  styles={{
                    content: {
                      color: graph.issues.length > 0 ? '#cf1322' : undefined,
                    },
                  }}
                />
              </Col>
            </Row>

            {graph.edges.length > 0 && (
              <Table
                size="small"
                style={{ marginTop: 12 }}
                rowKey={(edge) => `${edge.source}->${edge.target}:${edge.type}`}
                pagination={false}
                dataSource={graph.edges}
                columns={[
                  { title: '源数据集', dataIndex: 'source', ellipsis: true },
                  { title: '目标数据集', dataIndex: 'target', ellipsis: true },
                  { title: '类型', dataIndex: 'type', width: 120 },
                  {
                    title: '操作',
                    key: 'actions',
                    width: 90,
                    render: (_: unknown, edge: DependencyGraphEdge) => (
                      <Popconfirm
                        title="删除这条依赖边？"
                        description="同向的依赖边会一并删除。"
                        okText="确认删除"
                        cancelText="取消"
                        okButtonProps={{ danger: true }}
                        onConfirm={() => handleDeleteEdge(edge)}
                      >
                        <Button
                          size="small"
                          danger
                          aria-label={`删除依赖边 ${edge.source} -> ${edge.target}`}
                          loading={deletingEdge === `${edge.source}->${edge.target}`}
                          disabled={deletingEdge !== null}
                        >
                          删除
                        </Button>
                      </Popconfirm>
                    ),
                  },
                ]}
              />
            )}
          </>
        )}

        {graph && graph.issues.length > 0 && (
          <Alert
            type="error"
            showIcon
            style={{ marginTop: 12 }}
            title={`依赖关系上有 ${graph.issues.length} 处问题`}
            description={
              <ul style={{ margin: 0, paddingLeft: 18 }}>
                {graph.issues.slice(0, GRAPH_ISSUE_PREVIEW_LIMIT).map((issue) => (
                  <li key={`${issue.type}:${issue.message}`}>
                    {issue.type}：{issue.message}
                  </li>
                ))}
                {graph.issues.length > GRAPH_ISSUE_PREVIEW_LIMIT && (
                  <li>
                    还有 {graph.issues.length - GRAPH_ISSUE_PREVIEW_LIMIT}{' '}
                    条未展开（总数见「校验问题」）
                  </li>
                )}
              </ul>
            }
          />
        )}

        <div style={{ marginTop: 8, fontSize: 12, opacity: 0.75 }}>
          登记 id = md5(名称) 前 8 位；同名再登记回 409，原有 created_at、描述与标签不变。
          描述与标签随登记持久化；源文件须在白名单内，不存在 404、白名单外 403、含 .. 或顶层非 JSON
          数组 400。registry_path 由服务端定：白名单首根下 .dependency_registry（出厂
          data/.dependency_registry）；CLI 默认指向同一份，SDK 库级默认是工作目录下的
          .dependency_registry；只读端点不建目录。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          校验问题报悬空端点（missing_source / missing_target）与依赖成环（cycle）；为 0
          才表示无问题。 写操作需 X-API-Key（配置管理 → 写操作鉴权），错误体统一是一句中文。
        </div>
      </Card>

      <Card title="质量监控与自测" style={{ marginTop: 16 }}>
        <Space wrap>
          <AutoComplete
            aria-label="监控数据文件"
            placeholder="服务端数据文件路径"
            style={{ width: 300 }}
            value={qaFile}
            onChange={(value) => setQaFile(value)}
            options={dataFiles.map((path) => ({ value: path }))}
          />
          <Button
            aria-label="生成质量快照"
            loading={opsBusyActions.has('monitor')}
            onClick={handleMonitor}
          >
            质量监控快照
          </Button>
          <Button
            aria-label="运行自动化测试"
            loading={opsBusyActions.has('auto-test')}
            onClick={handleAutoTest}
          >
            运行自动化测试
          </Button>
        </Space>

        {snapshot && (
          <>
            <Row gutter={16} style={{ marginTop: 12 }}>
              <Col span={6}>
                <Statistic title="完整度" value={snapshot.metrics.completeness ?? '-'} />
              </Col>
              <Col span={6}>
                <Statistic title="多样性" value={snapshot.metrics.diversity ?? '-'} />
              </Col>
              <Col span={6}>
                <Statistic title="一致性" value={snapshot.metrics.consistency ?? '-'} />
              </Col>
              <Col span={6}>
                <Statistic
                  title="触发告警"
                  value={snapshot.alerts.length}
                  styles={{
                    content: {
                      color: snapshot.alerts.length > 0 ? '#cf1322' : undefined,
                    },
                  }}
                />
              </Col>
            </Row>
            {snapshot.alerts.length > 0 && (
              <Alert
                type="error"
                showIcon
                style={{ marginTop: 12 }}
                title={`快照 ${snapshot.snapshot_id} 触发 ${snapshot.alerts.length} 条告警`}
                description={
                  <ul style={{ margin: 0, paddingLeft: 18 }}>
                    {snapshot.alerts.map((alert) => (
                      <li key={alert.alert_id}>
                        <Tag color="red">{alert.severity}</Tag>
                        {alert.message}
                      </li>
                    ))}
                  </ul>
                }
              />
            )}
          </>
        )}

        {suiteResult && (
          <>
            <Row gutter={16} style={{ marginTop: 12 }}>
              <Col span={6}>
                <Statistic
                  title="通过率"
                  value={suiteResult.pass_rate * 100}
                  precision={0}
                  suffix="%"
                  styles={{
                    content: {
                      color: suiteResult.failed_tests > 0 ? '#cf1322' : undefined,
                    },
                  }}
                />
              </Col>
              <Col span={6}>
                <Statistic title="通过" value={suiteResult.passed_tests} />
              </Col>
              <Col span={6}>
                <Statistic title="失败" value={suiteResult.failed_tests} />
              </Col>
              <Col span={6}>
                <Statistic title="套件" value={suiteResult.name} />
              </Col>
            </Row>
            <Table
              size="small"
              style={{ marginTop: 12 }}
              rowKey="test_id"
              pagination={false}
              dataSource={suiteResult.results}
              columns={[
                { title: '测试', dataIndex: 'test_name', width: 120 },
                {
                  title: '结果',
                  dataIndex: 'passed',
                  width: 80,
                  render: (passed: boolean) =>
                    passed ? <Tag color="green">通过</Tag> : <Tag color="red">失败</Tag>,
                },
                { title: '说明', dataIndex: 'message' },
                {
                  title: '耗时 ms',
                  dataIndex: 'execution_time_ms',
                  width: 100,
                  render: (ms: number) => ms.toFixed(2),
                },
              ]}
            />
          </>
        )}

        <div style={{ marginTop: 8, fontSize: 12, opacity: 0.75 }}>
          「触发告警」为 0 只说明未触三个阈值（completeness 0.7 / diversity 0.4 / consistency
          0.7），不是「质量合格」；字段缺失、重复、长度见下方自动化测试。告警正文是服务端英文原文。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          空数组数据集回 metrics 空对象，指标显示「-」：0 与「没算」是两件事。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          自动化测试恒为五条（格式 / 字段 / 质量 / 多样性 / 重复检查），通过率 0–1 乘 100
          显示；suite 这一格页面**不送**（只认
          default）。说明列明细是服务端截断过的，列出的条数不等于总数。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          两支都不写盘、不挂鉴权，但都是 POST，这一族没有只读 GET；源文件受白名单管（不存在
          404、越界 403、含 .. 400、缺必填 422）。
        </div>
      </Card>

      <Card title="迁移与流式处理" style={{ marginTop: 16 }}>
        <Space wrap>
          <AutoComplete
            aria-label="源数据文件"
            placeholder="服务端数据文件路径（两支共用）"
            style={{ width: 300 }}
            value={wsIn}
            onChange={(value) => setWsIn(value)}
            options={dataFiles.map((path) => ({ value: path }))}
          />
        </Space>

        <Space wrap style={{ marginTop: 8 }}>
          <AutoComplete
            aria-label="迁移产物文件"
            placeholder="迁移产物文件名"
            style={{ width: 240 }}
            value={migOut}
            onChange={(value) => setMigOut(value)}
            options={dataFiles.map((path) => ({ value: path }))}
          />
          <Select
            aria-label="迁移规则"
            mode="multiple"
            style={{ minWidth: 320 }}
            placeholder="服务端默认（三条全用）"
            value={migRules}
            onChange={(value) => setMigRules(value)}
            options={MIGRATION_RULE_OPTIONS}
          />
          <Popconfirm
            title="迁移会改字段名，产物已存在则整份覆盖"
            description="instruction → question、output → answer；源与产物填同一个名字就是就地改写。"
            okText="照改"
            cancelText="取消"
            open={migrateConfirmOpen}
            onOpenChange={(next) => {
              // A317：打开确认框这一下先过判空 —— 信息不全时不该让用户读一段破坏性
              // 警告再点一次「照改」。
              if (next && !checkMigrateInput()) {
                setMigrateConfirmOpen(false)
                return
              }
              setMigrateConfirmOpen(next)
            }}
            onConfirm={handleMigrate}
          >
            <Button
              type="primary"
              danger
              aria-label="迁移数据集结构"
              loading={opsBusyActions.has('migrate')}
            >
              迁移结构
            </Button>
          </Popconfirm>
        </Space>

        {migration && (
          <>
            <Row gutter={16} style={{ marginTop: 12 }}>
              <Col span={6}>
                <Statistic title="读入条数" value={migration.total_items} />
              </Col>
              <Col span={6}>
                <Statistic title="迁移条数" value={migration.migrated_items} />
              </Col>
              <Col span={6}>
                <Statistic
                  title="失败条数"
                  value={migration.failed_items}
                  styles={{
                    content: {
                      color: migration.failed_items > 0 ? '#cf1322' : undefined,
                    },
                  }}
                />
              </Col>
              <Col span={6}>
                <Statistic title="迁移 id" value={migration.migration_id} />
              </Col>
            </Row>
            <div style={{ marginTop: 8, fontSize: 12, opacity: 0.75 }}>
              用到的规则：{migration.rules_applied.join(' / ') || '（服务端回了一张空清单）'}
              {' · 产物落在 '}
              {migration.target_path}
            </div>
          </>
        )}

        <Space wrap style={{ marginTop: 8 }}>
          <AutoComplete
            aria-label="流式产物文件"
            placeholder="流式产物文件名"
            style={{ width: 240 }}
            value={stOut}
            onChange={(value) => setStOut(value)}
            options={dataFiles.map((path) => ({ value: path }))}
          />
          <Select
            aria-label="流式操作"
            style={{ width: 220 }}
            value={stOp}
            onChange={(value) => setStOp(value)}
            options={STREAM_OPERATION_OPTIONS}
          />
          <Select
            aria-label="产物格式"
            style={{ width: 200 }}
            value={stFmt}
            onChange={(value) => setStFmt(value)}
            options={STREAM_FORMAT_OPTIONS}
          />
          <InputNumber
            aria-label="分块大小"
            min={1}
            placeholder="分块大小（默认 1000）"
            style={{ width: 180 }}
            value={stChunk}
            onChange={(value) => setStChunk(value)}
          />
          <Button
            type="primary"
            aria-label="流式处理"
            loading={opsBusyActions.has('stream')}
            onClick={handleStream}
          >
            流式处理
          </Button>
        </Space>

        {streamReport && (
          <Row gutter={16} style={{ marginTop: 12 }}>
            <Col span={8}>
              <Statistic title="读入条数" value={streamReport.total_input} />
            </Col>
            <Col span={8}>
              <Statistic title="写出条数" value={streamReport.total_output} />
            </Col>
            <Col span={8}>
              <Statistic
                title="被丢掉"
                value={streamReport.total_input - streamReport.total_output}
                styles={{
                  content: {
                    color:
                      streamReport.total_input - streamReport.total_output > 0
                        ? '#cf1322'
                        : undefined,
                  },
                }}
              />
            </Col>
          </Row>
        )}

        <div style={{ marginTop: 8, fontSize: 12, opacity: 0.75 }}>
          两支都写盘、挂鉴权：设 AUGMENTOR_API_KEY 时回 401「缺少或无效的 X-API-Key」，key
          存于「配置管理 → 写操作鉴权」；产物已存在时整份覆盖，没有 409、也没有「已存在」提示。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          「被丢掉」= 读入 − 写出：processed
          各档实测都等于读入条数（计「看过」而非「改动」）；四档取舍为 none 5 / quality 2 / dedup 3
          / clean 5，clean 一条不丢，改写内容（仅 instruction 全角转半角、剥首尾空白）。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          产物格式与扩展名不一致时以格式为准、扩展名不改；chunk_size 最小 1，0 与 -1 都是
          400「chunk_size 必须是不小于 1 的整数」。流式不调模型，同步返回报告。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          迁移会改字段名，且规则清单留空等于三条全用（不是「不迁移」）；flatten_conversations 对无
          conversations 字段的数据静默无操作。回执路径为服务端解析后的绝对路径。
        </div>
      </Card>
    </div>
  )
}
