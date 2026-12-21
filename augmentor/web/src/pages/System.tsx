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
  DependencyGraphResponse,
  MigrationResponse,
  QualitySnapshotResponse,
  StreamReportResponse,
  TestSuiteResponse,
} from '../types/api'
import type { StatusResponse, VectorStatusResponse } from '../types/api'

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
  const [datasets, setDatasets] = useState<DatasetRegistryEntry[] | null>(null)
  const [datasetsLoading, setDatasetsLoading] = useState(false)
  const [graph, setGraph] = useState<DependencyGraphResponse | null>(null)
  const [graphLoading, setGraphLoading] = useState(false)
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
  // 清空响应缓存那颗按钮的请求中状态（与统计刷新分开：刷新走 refresh 的 loading）
  const [cacheClearing, setCacheClearing] = useState(false)

  const refresh = async () => {
    setLoading(true)
    try {
      setStatus(await getServiceStatus())
    } catch (err) {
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
    try {
      setDeps(await systemDependencies())
    } catch (err) {
      // 不清 deps：留着上一次那份读数，失败由这句 toast 承担（首载失败时渲染面退回综合状态里那一份）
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
    } catch (err) {
      message.error(apiErrorDetail(err, '获取向量库状态失败'))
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
    } catch (err) {
      message.error(apiErrorDetail(err, '获取备份列表失败'))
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
    busyRef.current.add(row.backup_id)
    syncBusy()
    try {
      const result = await restoreBackup(row.backup_id, restoreTarget)
      message.success(`已恢复 ${result.item_count} 条 ⇒ ${result.output_path}`)
    } catch (err) {
      message.error(apiErrorDetail(err, '恢复备份失败'))
    } finally {
      busyRef.current.delete(row.backup_id)
      syncBusy()
    }
  }

  const handleDelete = async (row: BackupInfo) => {
    busyRef.current.add(row.backup_id)
    syncBusy()
    try {
      await deleteBackup(row.backup_id)
      message.success(`已删除备份 ${row.backup_id}`)
      await refreshBackups()
    } catch (err) {
      message.error(apiErrorDetail(err, '删除备份失败'))
    } finally {
      busyRef.current.delete(row.backup_id)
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

  // 血缘那一面自取、自报错：注册表目录不存在时这两支只读端点会把它**建出来**（实测），
  // 所以取不到只说明白名单或路径判据挡住了，不该连带把上面几张卡一起判死
  const refreshLineage = async () => {
    setDatasetsLoading(true)
    setGraphLoading(true)
    try {
      setDatasets((await listDependencyDatasets()).datasets)
    } catch (err) {
      setDatasets(null)
      message.error(apiErrorDetail(err, '获取已登记数据集失败'))
    } finally {
      setDatasetsLoading(false)
    }
    try {
      setGraph(await getDependencyGraph())
    } catch (err) {
      setGraph(null)
      message.error(apiErrorDetail(err, '获取数据集依赖图失败'))
    } finally {
      setGraphLoading(false)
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
        <Row gutter={16}>
          <Col span={6}>
            <Statistic
              title="运行状态"
              value={status?.status === 'ok' ? '正常' : '未知'}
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
          「无后端」是 <code>null</code>，不是 0：管道拉不动或没有模型后端时这几键回{' '}
          <code>null</code>， 与「后端在、重试过 0 次」是两句话，所以这里不把 <code>null</code> 折成
          0。它们只住在
          <code>/api/status</code>——<code>/api/health</code>{' '}
          刻意不含（容器探针依赖那一条，明令不加可能失败的字段）。 累计生成耗时只算真实 API
          调用的墙上时间，不含缓存命中与退避等待。
        </div>
      </Card>

      {diag && (
        <Card
          title="依赖诊断"
          style={{ marginBottom: 16 }}
          extra={
            <Button onClick={refreshDeps} loading={depsLoading} aria-label="刷新依赖诊断">
              刷新
            </Button>
          }
        >
          {!status && (
            <Alert
              type="info"
              showIcon
              style={{ marginBottom: 16 }}
              title="综合状态没取到，这份依赖诊断来自不碰管道的那条端点"
              description="服务状态要真构造管道，所以它比依赖诊断更容易失败（模型没配、依赖缺失都能让它拉不动）。下面这些读数不依赖它。"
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
        </Card>
      )}

      <Card
        title="向量库状态"
        style={{ marginTop: 16 }}
        extra={
          <Button onClick={refreshVector} loading={vectorLoading}>
            刷新
          </Button>
        }
      >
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
        ) : (
          <Alert
            type="warning"
            showIcon
            title="向量库状态未取到"
            description="上面那张服务状态不受影响：两面各自独立取。"
          />
        )}
      </Card>

      <Card
        title="数据备份"
        style={{ marginTop: 16 }}
        extra={
          <Button onClick={refreshBackups} loading={backupsLoading}>
            刷新
          </Button>
        }
      >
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
            填好目标文件名后点某一行的「恢复」；目标已存在会被整份覆盖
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
            description="按索引里的时间戳从新到旧排，多出来的那些会连文件一起删掉"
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
            rowKey={(row) => `${row.backup_id}#${row.timestamp}`}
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
                        loading={busyActions.has(row.backup_id)}
                      >
                        恢复
                      </Button>
                    </Popconfirm>
                    <Popconfirm
                      title={`删除备份 ${row.backup_id}？`}
                      description="同 id 的索引记录会一起消失，且那份文件从磁盘删掉"
                      onConfirm={() => handleDelete(row)}
                    >
                      <Button size="small" danger aria-label={`删除备份 ${row.backup_id}`}>
                        删除
                      </Button>
                    </Popconfirm>
                  </Space>
                ),
              },
            ]}
          />
        ) : (
          <Alert
            type="warning"
            showIcon
            style={{ marginTop: 12 }}
            title="备份列表未取到"
            description="上面两张卡不受影响：三面各自独立取。"
          />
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
          源文件与恢复目标都受**同一份白名单**管：白名单外的绝对路径是 403「路径超出允许的数据
          目录范围」，带 .. 的是 400「路径包含非法组件」，恢复目标为空串是 400「文件路径 不能为
          空」（三档实测）。本页六处候选下拉共用一只 fetcher，取自 /api/data/list 的 all_files=true
          那一档，口径与白名单同宽（A304 已于 L251 收口）；同一只端点的默认档 仍只列
          train_data*.json，其余页面的清单没有变宽，这一格也仍是可输入下拉。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          备份 id 就是创建时填的名称，留空才由服务端取 backup_&lt;时间戳&gt;。同一个名称创建两次
          会**覆盖同一份文件**，索引里那一行也跟着更新成新内容（列表条数与磁盘份数一致，A298 已于
          L250 收口）；删除按 id 过滤 ⇒ 同 id 的行——含旧索引里遗留的多行——一次全清。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          checksum 是备份文件的 sha256。它现在**会拦**：恢复前对不上就回 409，且一个字节都不写
          ——库是在覆盖输出文件**之前**抛的，所以坏备份不会再把自己灌进你的目标路径（A299 已收）。
          上面那只「校验完整性」就是把这一格逐份读一遍算哈希，不必等恢复才发现。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          「校验完整性」按目录里**索引登记的每一行**逐只哈希，这是本路由最慢的读操作，所以做成
          点一次查一次、不随列表自动刷；结果留在下面那张小表里。「文件在不在」那一格判的是
          「存在**且非空**」，零字节文件也算丢。结果以备份 id 为键 ⇒ 旧索引里若还躺着同名多行，
          这里只出一行；自 L250 起同名备份本身也只留一行，两面因此对得上（A298 的另一面已收）。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          恢复的回执里落点键叫 output_path，而同族其余五只写盘端点叫 output_file（split 叫
          output_dir）；这一格是 SDK 的返回键原样上线，不是笔误。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          backup_dir 这一格页面不送，落点由服务端决定：白名单首个根目录下的 .backups（出厂
          data/.backups）。CLI 的 --backup-dir 默认值已改成 data/.backups，
          **与备份这一族端点同一份**（A301 已收）⇒ CLI 建的备份这张卡上看得到；SDK 的库级默认 仍是
          .backups（相对工作目录，那一层没有白名单概念 ⇒ 与这里不是同一处）。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          服务端设了 AUGMENTOR_API_KEY 时，这一族的写操作会回 401「缺少或无效的
          X-API-Key」——到「配置管理 → 写操作鉴权」存一份 key，页面就会随每个请求把它送出去 （A302
          已收）。「清理旧备份」与「校验完整性」现已有 HTTP 入口（A300 已收）：前者是
          写操作，跟着这一族一起挂鉴权；后者只读，不鉴权。「保留份数」下面那只数字框送的是
          **保留几条**而不是删除几条，0 与负数在服务端是 400，所以页面把下限钉在 1；这一格数的是
          **索引里的行数**（自 L250 起这个数与磁盘份数一致）。CLI 自 L244 起也是六档 （补上 verify
          与 cleanup，后者带 --max-backups，前者查到损坏时退出码 1；A329 已收）。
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
            type="warning"
            showIcon
            style={{ marginTop: 12 }}
            title="已登记数据集未取到"
            description="上面几张卡不受影响：每一面各自独立取。"
          />
        )}

        <Row gutter={16} style={{ marginTop: 12 }}>
          <Col span={6}>
            <Statistic title="图中节点" value={graph ? graph.nodes.length : '-'} />
          </Col>
          <Col span={6}>
            <Statistic title="图中边" value={graph ? graph.edges.length : '-'} />
          </Col>
          <Col span={12}>
            <Statistic
              title="校验问题"
              value={graph ? graph.issues.length : '-'}
              styles={{
                content: {
                  color: graph && graph.issues.length > 0 ? '#cf1322' : undefined,
                },
              }}
            />
          </Col>
        </Row>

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
          「图中边」这一格自 L338/A309 起不再是恒 0：HTTP 补了 POST .../edges 建边入口， SDK 的
          add_dependency 现在从产品面也调得到（下面两只按钮就是入口）。登记过的数据集 同样可以注销
          —— DELETE 注销端点会顺手清掉与它相连的边（remove_dataset）， 不必再手改注册表里的
          datasets.json。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          「校验问题」报三类：悬空端点（missing_source / missing_target）与**依赖成环**
          （cycle，A310 / L311 加的）——改前成环时这一格是 0，于是 0 不能读成「依赖关系
          没问题」；现在环也报出来了，0 才真的读得成「没问题」。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          登记 id 是 md5(名称) 的前 8 位 ⇒ **同名再登记回 409「已登记」**（A306 / L332 收口）： 原有
          created_at、描述与标签一字不动，索引与磁盘仍只 1 条。 源文件受白名单管：不存在是
          404「文件不存在」，白名单外是 403，带 .. 是 400， 顶层不是 JSON 数组是
          400「数据文件的顶层必须是 JSON 数组」（四档实测）。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          描述与标签这两格在 L232 之前是**回显即丢**：POST 的响应里有，随后 GET 与磁盘上都是
          空（端点在落盘之后才改内存对象）。本轮已改成随登记一起写下去（A305）。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          registry_path 这一格页面不送，落点由服务端决定：白名单首个根目录下的
          .dependency_registry（出厂 data/.dependency_registry）。CLI 的 --registry-path 默认值
          已改成 data/.dependency_registry，**与登记这一族端点同一份**（A308 已收）⇒ CLI 登记的
          数据集这张卡上看得到；SDK 的库级默认仍是 .dependency_registry（相对工作目录，那一层
          没有白名单概念 ⇒ 与这里不是同一处）。这两支只读端点曾经会把不存在的注册表目录建出来
          （A307），L249 起构造不再碰磁盘，刷页面不留东西了。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          登记这一支挂鉴权门禁（两条 GET 不挂）：服务端设了 AUGMENTOR_API_KEY 时它会回 401
          「缺少或无效的 X-API-Key」，那份 key 在「配置管理 → 写操作鉴权」那张卡里存，存了就会
          随每个请求送出去（A302 / A312 已收）。缺必填格时它回 422，其余坏参数是 400/403/404 ——
          状态码各归各位，错误体统一是一句中文（A311 / L325：422 那一轨 也翻成了中文，不再是 FastAPI
          的英文结构体）。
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
          「触发告警」为 0 只说明这一份没触三个阈值（实测 completeness 0.7 / diversity 0.4 /
          consistency 0.7），**不是「质量合格」**：这一支只比这三个数，字段缺失、重复、长度
          一概不查——那些要看下面「运行自动化测试」的五条。告警正文是**服务端英文原文** （形如
          completeness below threshold: 0.50 &lt; 0.70），没有中文那一份。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          三个指标格不是恒在：数据集是空数组时服务端回 metrics 为**空对象**（实测），这三格
          显示「-」而不是 0——0 与「没算」是两件事，页面不把它们混成一个读数。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          自动化测试恒为五条（格式检查 / 字段检查 / 质量检查 / 多样性检查 / 重复检查）， 通过率是
          0–1 的小数、这里乘了 100 显示。suite 这一格页面**不送**：服务端只认
          default，拼错与空串都是 400「未知的测试套件」，省略才走默认，所以给一个只有一项的
          下拉只是噪音。说明那一列的明细是服务端**截断过的**（实测最多列 5 条，形如 「发现 12
          个缺失字段: [...]」），列出来的条数不等于总数。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          这两支都不写盘、也**不挂鉴权门禁**（第六张卡那两支挂），但都是 POST 而不是 GET——
          这一族没有只读 GET。源文件受白名单管：不存在 404「文件不存在」、白名单外 403、 带 .. 是
          400「路径包含非法组件」、缺必填是 422（中文一句，A311 / L325，四档实测）。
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
          这两支都**写盘**、都挂鉴权门禁：服务端设了 AUGMENTOR_API_KEY 时会回 401「缺少或无效的
          X-API-Key」，那份 key 在「配置管理 → 写操作鉴权」那张卡里存（A302 / A312 已收）。
          产物已存在时**整份覆盖**，没有 409、也没有「已存在」提示（实测同名再写一次字节相同）。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          「被丢掉」是本页自己算的（读入 − 写出）：回执里的 processed **各档实测都等于读入条数**
          （四档全是 5），它数的是「逐条看过」而不是「改动过」⇒ 不能拿它当取舍读数。同一份 5
          条夹具上四档的实测取舍是 none 5 / quality 2 / dedup 3 / clean 5 —— clean
          那档**一条不丢，改写内容**：它只动 instruction（全角标点换半角、剥首尾空白），output 里的
          HTML 标签与空白原样留着。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          产物格式与文件扩展名**不一致时以格式为准、扩展名不改**（实测 format=json 写进 .jsonl
          文件名里，内容是一整个 JSON 数组）。chunk_size 最小 1：0 与 -1 都是 400 「chunk_size
          必须是不小于 1 的整数」。这一支**不调模型**（与「数据增强」那支的区别），
          所以同步返回报告而不是丢进后台任务。
        </div>
        <div style={{ marginTop: 4, fontSize: 12, opacity: 0.75 }}>
          迁移是**破坏性结构变化**：字段被改名，且规则清单**留空等于三条全用**（实测 rules 为
          空数组与省略等价），不是「不迁移」——所以那一格没有「不迁移」这一档。 flatten_conversations
          对没有 conversations 字段的数据**静默无操作**，回执里迁移条数 仍等于读入条数、errors
          为空，看不出这条规则其实没干成事。回执里的源与产物路径都是 服务端 resolve
          后的**绝对路径**。
        </div>
      </Card>
    </div>
  )
}
