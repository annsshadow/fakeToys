// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { useState, useEffect, useRef } from 'react'
import {
  Card,
  Button,
  Space,
  Table,
  Modal,
  Input,
  message,
  Tag,
  Popconfirm,
  Collapse,
  Typography,
  type TableColumnsType,
} from 'antd'
import {
  PlusOutlined,
  RollbackOutlined,
  DeleteOutlined,
  DiffOutlined,
  HistoryOutlined,
  EyeOutlined,
  DatabaseOutlined,
} from '@ant-design/icons'
import {
  apiErrorDetail,
  getVersions,
  createVersion,
  deleteVersion,
  rollbackVersion,
  diffVersions,
  getVersion,
  getVersionData,
  getVersionHistory,
} from '../services/api'
import { useFileOptions } from '../hooks/useFileOptions'
import FileOptionsStatus from '../components/FileOptionsStatus'
import ResultError from '../components/ResultError'
import type {
  DataItem,
  VersionDetail,
  VersionDiffItem,
  VersionDiffResponse,
  VersionHistoryEntry,
  VersionInfo,
} from '../types/api'
import { historyRowKey } from '../lib/rowKey'
import { useUrlState } from '../hooks/useUrlState'

/** 逐条差异摘要：条目被后端截断时（count > 实际条数）补一行「仅显示前 N 条」。 */
function DiffItemList({ items, count }: { items?: VersionDiffItem[]; count: number }) {
  const shown = items ?? []
  if (shown.length === 0) {
    return <Typography.Text type="secondary">无条目摘要</Typography.Text>
  }
  return (
    <Space orientation="vertical" size={4} className="pct-aug-w100pct">
      {shown.map((item, index) => (
        <div key={index} data-testid="diff-item">
          <Typography.Text strong>{item.instruction || '（空 instruction）'}</Typography.Text>
          <div>
            <Typography.Text type="secondary">{item.output || '（空 output）'}</Typography.Text>
          </div>
        </div>
      ))}
      {count > shown.length && (
        <Typography.Text type="secondary">
          仅显示前 {shown.length} 条（共 {count} 条）
        </Typography.Text>
      )}
    </Space>
  )
}

/** t376：父版本血缘（null = 初始版本；undefined = 旧后端未提供，不谎称初始版本）。 */
function ParentVersion({
  parentVersion,
  testId,
}: {
  parentVersion?: string | null
  testId?: string
}) {
  if (parentVersion) {
    return (
      <Tag color="purple" data-testid={testId}>
        {parentVersion}
      </Tag>
    )
  }
  return (
    <Typography.Text type="secondary" data-testid={testId}>
      {parentVersion === null ? '初始版本（无父版本）' : '父版本未知'}
    </Typography.Text>
  )
}

export default function Versions() {
  // t121：版本详情镜像到 URL（?version=<id>）：可分享、刷新保持、后退即关弹窗。
  // 路由外（单测）url.active=false，所有读写都是 no-op。
  const url = useUrlState()
  const [versions, setVersions] = useState<VersionInfo[]>([])
  // t235：文件列表统一走三态取数（loading/error/空态指引 + 刷新）
  const {
    names: files,
    loading: filesLoading,
    error: filesError,
    reload: reloadFiles,
  } = useFileOptions()
  const [selectedFile, setSelectedFile] = useState('')
  const [createModalVisible, setCreateModalVisible] = useState(false)
  const [diffModalVisible, setDiffModalVisible] = useState(false)
  const [newVersionLabel, setNewVersionLabel] = useState('')
  const [newVersionDesc, setNewVersionDesc] = useState('')
  const [diffVersion1, setDiffVersion1] = useState('')
  const [diffVersion2, setDiffVersion2] = useState('')
  const [diffResult, setDiffResult] = useState<VersionDiffResponse | null>(null)
  const [detailModalVisible, setDetailModalVisible] = useState(false)
  const [detail, setDetail] = useState<VersionDetail | null>(null)
  const [detailItems, setDetailItems] = useState<DataItem[]>([])
  const [historyModalVisible, setHistoryModalVisible] = useState(false)
  const [history, setHistory] = useState<VersionHistoryEntry[]>([])
  // 当前版本：版本列表接口不带这个字段，但 create/rollback 都会改写 current 并各记
  // 一条历史，历史又是按时间倒序给的 ⇒ 第一条 create/rollback 就是当前版本。
  // 取不到（窗口里没有、或请求失败）就保持 null：宁可不禁用，让后端 400 的明确
  // 文案兜底，也不猜错把别的版本禁掉。
  const [currentVersionId, setCurrentVersionId] = useState<string | null>(null)
  // 加载/执行态：表格、行内动作与两个 Modal 各自独立，避免一个请求把所有按钮都转圈
  const [tableLoading, setTableLoading] = useState(false)
  // t462：列表拉失败的持久错误面与旧读数标记，避免只 toast、旧表冒充新读数。
  const [listError, setListError] = useState<string | null>(null)
  const [listLastOkAt, setListLastOkAt] = useState<number | null>(null)
  // 行内四只动作（详情/数据/回滚/删除）按「版本 + 动作」分别记账：单字符串 busy 会被
  // 先完成的那只无条件清空，把另一只的 loading 一起摘掉（按钮提前可点 ⇒ 可重复提交）。
  // ref 是并发下的权威（同步读改写），state 只为触发渲染。
  const busyRef = useRef<Set<string>>(new Set())
  const [busyActions, setBusyActions] = useState<ReadonlySet<string>>(new Set())
  const syncBusy = () => setBusyActions(new Set(busyRef.current))
  const rowActionKey = (versionId: string, action: string) => `${versionId}:${action}`
  const isRowActionBusy = (versionId: string, action: string) =>
    busyActions.has(rowActionKey(versionId, action))
  const rowHasBusy = (versionId: string) =>
    Array.from(busyActions).some((key) => key.startsWith(`${versionId}:`))

  /**
   * 行内动作的统一包装
   *
   * 只占自己那一格：先完成的那只不许清掉仍在飞的动作（finally 只 delete 自己的 key）。
   * 同一动作在飞时重复点击直接忽略——并发窗口里按钮的 loading 未必拦得住，
   * 例如 Popconfirm 的「确定」不是行内按钮。
   */
  const runRowAction = async (versionId: string, action: string, task: () => Promise<void>) => {
    const key = rowActionKey(versionId, action)
    if (busyRef.current.has(key)) return
    busyRef.current.add(key)
    syncBusy()
    try {
      await task()
    } finally {
      busyRef.current.delete(key)
      syncBusy()
    }
  }
  const [creating, setCreating] = useState(false)
  const [diffing, setDiffing] = useState(false)
  const [historyLoading, setHistoryLoading] = useState(false)
  // 对比请求序号：换选择 / 关弹窗 / 重新发起都会推进它，迟到的旧响应不得把结果挂回来
  const diffSeq = useRef(0)
  // 详情/数据共用同一份 detail 状态：序号作废旧响应（t522，理由见 handleShowDetail）。
  const detailSeq = useRef(0)
  // 列表请求序号：回滚 / 删除 / 创建成功都各触发一次刷新，两次重叠时
  // 先发出的旧请求后返回，不得把新列表盖回旧数据（与 DataList / Export 同一口径）。
  const listSeq = useRef(0)

  useEffect(() => {
    loadVersions()
  }, [])

  // 换比较对象就等于换了一对版本：上一对的计数与逐条摘要必须清掉，
  // 否则新选择下还挂着旧结果（与 Quality / DataManagement / Security 同一口径）；
  // 同时在途的那次对比也作废（停掉 loading），迟到的响应不得挂回新选择下。
  // 放在 effect 里而不是 select 的 onChange 上：R582 契约钉死了那两行内联写法。
  useEffect(() => {
    diffSeq.current += 1
    setDiffResult(null)
    setDiffing(false)
  }, [diffVersion1, diffVersion2])

  const loadVersions = async () => {
    const seq = ++listSeq.current
    setTableLoading(true)
    try {
      const result = await getVersions()
      if (seq !== listSeq.current) return
      setVersions(result.versions)
      setListError(null)
      setListLastOkAt(Date.now())
      // 后端为每个版本回 `current: bool` 时以它为准（唯一权威）；字段缺失的过渡期
      // 旧后端才回退到历史推导。用 `!== undefined` 判「字段在不在」，而不是找
      // current === true 的行：字段在但全为 false 表示确实没有当前版本，不该再猜。
      if (result.versions.some((v) => v.current !== undefined)) {
        setCurrentVersionId(result.versions.find((v) => v.current)?.version_id ?? null)
      } else {
        // 过渡期兜底：旧后端不带 current 字段时，从操作历史推导（历史按时间
        // 倒序，create/rollback 是唯一改写 current 的两处 ⇒ 取首条）。
        try {
          const history = await getVersionHistory(20)
          if (seq !== listSeq.current) return
          const latest = history.history.find(
            (entry) => entry.action === 'create' || entry.action === 'rollback',
          )
          setCurrentVersionId(latest ? latest.version_id : null)
        } catch {
          // 辅助信息，失败不打扰用户：删除时后端仍会给出「不能删除当前版本」
          if (seq === listSeq.current) setCurrentVersionId(null)
        }
      }
    } catch (err) {
      if (seq === listSeq.current) setListError(apiErrorDetail(err, '加载版本列表失败'))
    } finally {
      if (seq === listSeq.current) setTableLoading(false)
    }
  }

  const handleCreate = async () => {
    if (!selectedFile) {
      message.warning('请选择文件')
      return
    }

    setCreating(true)
    try {
      await createVersion(selectedFile, newVersionLabel, newVersionDesc)
      message.success('创建版本成功')
      setCreateModalVisible(false)
      setNewVersionLabel('')
      setNewVersionDesc('')
      loadVersions()
    } catch (err) {
      message.error(apiErrorDetail(err, '创建版本失败'))
    } finally {
      setCreating(false)
    }
  }

  const handleRollback = (versionId: string) =>
    runRowAction(versionId, 'rollback', async () => {
      try {
        await rollbackVersion(versionId)
        message.success('回滚成功')
        loadVersions()
      } catch (err) {
        message.error(apiErrorDetail(err, '回滚失败'))
      }
    })

  const handleDelete = (versionId: string) =>
    runRowAction(versionId, 'delete', async () => {
      try {
        await deleteVersion(versionId)
        message.success('删除成功')
        loadVersions()
      } catch (err) {
        message.error(apiErrorDetail(err, '删除失败'))
      }
    })

  const handleDiff = async () => {
    if (!diffVersion1 || !diffVersion2) {
      message.warning('请选择两个版本')
      return
    }

    const seq = ++diffSeq.current
    setDiffing(true)
    try {
      const result = await diffVersions(diffVersion1, diffVersion2)
      if (seq === diffSeq.current) setDiffResult(result)
    } catch (err) {
      if (seq === diffSeq.current) message.error(apiErrorDetail(err, '对比失败'))
    } finally {
      if (seq === diffSeq.current) setDiffing(false)
    }
  }

  // 详情与数据分两个按钮、两个端点：`GET /api/versions/{id}` 只回元数据，
  // `GET /api/versions/{id}/data` 要整份加载版本文件——点开一行不该默认付后者的代价。
  //
  // t121：详情弹窗打开时把 ?version=<id> push 进 URL（state 标记来自本页操作），
  // 这样刷新/分享能直达该版本详情、浏览器后退会去掉参数从而关闭弹窗。
  const markDetailUrl = (versionId: string) => {
    if (!url.active) return
    // 已经是详情视图（换了一行）就 replace：一组详情只占一条历史，关闭时一次后退
    // 就能回到列表，而不是退回上一只详情弹窗。
    const alreadyOpen = url.get('version') !== null
    url.set({ version: versionId }, { replace: alreadyOpen, state: { detailFromList: true } })
  }

  const handleShowDetail = (versionId: string) =>
    runRowAction(versionId, 'detail', async () => {
      // 详情与数据两路写同一份 detail/detailItems，且同一行两只按钮不互斥
      // （disabled 只挡别的行）⇒ 必须按请求序号作废旧响应（t522）。
      const seq = ++detailSeq.current
      try {
        const result = await getVersion(versionId)
        if (seq !== detailSeq.current) return
        setDetail(result)
        setDetailItems([])
        setDetailModalVisible(true)
        markDetailUrl(versionId)
      } catch (err) {
        if (seq === detailSeq.current) message.error(apiErrorDetail(err, '加载版本详情失败'))
      }
    })

  const handleShowData = (versionId: string) =>
    runRowAction(versionId, 'data', async () => {
      const seq = ++detailSeq.current
      try {
        const result = await getVersionData(versionId)
        if (seq !== detailSeq.current) return
        setDetailItems(result.items)
        if (!detail || detail.version_id !== versionId) {
          const info = await getVersion(versionId)
          if (seq !== detailSeq.current) return
          setDetail(info)
        }
        setDetailModalVisible(true)
        markDetailUrl(versionId)
      } catch (err) {
        if (seq === detailSeq.current) message.error(apiErrorDetail(err, '加载版本数据失败'))
      }
    })

  // 关闭弹窗：如果是本页自己 push 的那条历史，就退回去消费掉它（不留重复条目）；
  // 直达深链没有可退的本页条目，改用 replace 抹掉参数（t121）。
  const closeDetailModal = () => {
    detailSeq.current += 1
    setDetailModalVisible(false)
    // 清掉内容：下次打开别的版本不会先闪一眼旧详情/旧条目。
    setDetail(null)
    setDetailItems([])
    if (!url.active || !url.get('version')) return
    const state = url.state as { detailFromList?: boolean } | null
    if (state?.detailFromList) {
      url.back()
    } else {
      url.set({ version: null }, { replace: true })
    }
  }

  // URL → state：深链直达 ?version=v-1、后退/前进/手改地址栏时按参数重取详情或关闭。
  // 依赖只放 url：state 里的 detail/detailModalVisible 在渲染闭包里读最新值即可，
  // 放进依赖反而会在刚 setDetail 时就重跑（t121）。
  useEffect(() => {
    if (!url.active) return
    const wanted = url.get('version')
    if (!wanted) {
      if (detailModalVisible) {
        detailSeq.current += 1
        setDetailModalVisible(false)
      }
      return
    }
    if (detailModalVisible && detail?.version_id === wanted) return
    // 只在 URL 指向的版本与当前展示不一致时取数（不写 URL，避免循环）。
    detailSeq.current += 1
    const seq = detailSeq.current
    void (async () => {
      try {
        const info = await getVersion(wanted)
        if (seq !== detailSeq.current) return
        setDetail(info)
        setDetailItems([])
        setDetailModalVisible(true)
      } catch (err) {
        if (seq === detailSeq.current) {
          message.error(apiErrorDetail(err, '加载版本详情失败'))
          // 地址栏里的版本取不到（拼错/已删除）：去掉参数，避免刷新后反复失败。
          url.set({ version: null }, { replace: true })
        }
      }
    })()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [url])

  const handleShowHistory = async () => {
    setHistoryLoading(true)
    try {
      const result = await getVersionHistory(50)
      setHistory(result.history)
      setHistoryModalVisible(true)
    } catch (err) {
      message.error(apiErrorDetail(err, '加载操作历史失败'))
    } finally {
      setHistoryLoading(false)
    }
  }

  const columns: TableColumnsType<VersionInfo> = [
    {
      title: '版本 ID',
      dataIndex: 'version_id',
      key: 'version_id',
      render: (text: string) => <Tag>{text}</Tag>,
    },
    {
      title: '父版本',
      key: 'parent_version',
      render: (_, record) => (
        <ParentVersion parentVersion={record.parent_version} testId="parent-version" />
      ),
    },
    {
      title: '标签',
      dataIndex: 'label',
      key: 'label',
      render: (text: string, record) => (
        <Space size={4}>
          {text}
          {record.version_id === currentVersionId && <Tag color="blue">当前版本</Tag>}
        </Space>
      ),
    },
    {
      title: '描述',
      dataIndex: 'description',
      key: 'description',
      ellipsis: true,
    },
    {
      title: '数据条数',
      dataIndex: 'item_count',
      key: 'item_count',
    },
    {
      title: '创建时间',
      dataIndex: 'created_at',
      key: 'created_at',
    },
    {
      title: '操作',
      key: 'action',
      render: (_, record) => (
        <Space>
          <Button
            type="link"
            size="small"
            icon={<EyeOutlined />}
            loading={isRowActionBusy(record.version_id, 'detail')}
            disabled={busyActions.size > 0 && !rowHasBusy(record.version_id)}
            onClick={() => handleShowDetail(record.version_id)}
          >
            详情
          </Button>
          <Button
            type="link"
            size="small"
            icon={<DatabaseOutlined />}
            loading={isRowActionBusy(record.version_id, 'data')}
            disabled={busyActions.size > 0 && !rowHasBusy(record.version_id)}
            onClick={() => handleShowData(record.version_id)}
          >
            数据
          </Button>
          <Popconfirm
            title="确定回滚到此版本？"
            onConfirm={() => handleRollback(record.version_id)}
          >
            <Button
              type="link"
              size="small"
              icon={<RollbackOutlined />}
              loading={isRowActionBusy(record.version_id, 'rollback')}
              disabled={busyActions.size > 0 && !rowHasBusy(record.version_id)}
            >
              回滚
            </Button>
          </Popconfirm>
          {record.version_id === currentVersionId ? (
            <Button
              type="link"
              size="small"
              danger
              icon={<DeleteOutlined />}
              disabled
              title="当前版本不能删除"
            >
              删除
            </Button>
          ) : (
            <Popconfirm title="确定删除此版本？" onConfirm={() => handleDelete(record.version_id)}>
              <Button
                type="link"
                size="small"
                danger
                icon={<DeleteOutlined />}
                loading={isRowActionBusy(record.version_id, 'delete')}
                disabled={busyActions.size > 0 && !rowHasBusy(record.version_id)}
              >
                删除
              </Button>
            </Popconfirm>
          )}
        </Space>
      ),
    },
  ]

  const diffSections = diffResult
    ? [
        {
          key: 'added',
          label: '新增条目',
          count: diffResult.added_count,
          items: diffResult.added_items,
        },
        {
          key: 'removed',
          label: '移除条目',
          count: diffResult.removed_count,
          items: diffResult.removed_items,
        },
        {
          key: 'modified',
          label: '修改条目',
          count: diffResult.modified_count,
          items: diffResult.modified_items,
        },
      ].filter((section) => section.count > 0)
    : []

  return (
    <div>
      <div className="pct-aug-mb4-dflex-jcspacebetween">
        <Space>
          <Button
            type="primary"
            icon={<PlusOutlined />}
            onClick={() => setCreateModalVisible(true)}
          >
            创建版本
          </Button>
          <Button icon={<DiffOutlined />} onClick={() => setDiffModalVisible(true)}>
            版本对比
          </Button>
          <Button icon={<HistoryOutlined />} loading={historyLoading} onClick={handleShowHistory}>
            操作历史
          </Button>
        </Space>
      </div>

      <Table
        className="pct-reveal"
        columns={columns}
        dataSource={versions}
        rowKey="version_id"
        loading={tableLoading}
      />

      {listError && (
        <ResultError
          title="加载版本列表失败"
          detail={listError}
          onRetry={loadVersions}
          staleAt={listLastOkAt}
        />
      )}

      <Modal
        title="创建版本"
        open={createModalVisible}
        onOk={handleCreate}
        // 同对比弹窗：confirmLoading 会让取消按钮与关闭图标在请求期间失灵。
        okButtonProps={{ loading: creating }}
        onCancel={() => setCreateModalVisible(false)}
      >
        <Space orientation="vertical" className="pct-aug-w100pct">
          <div>
            <label>选择文件：</label>
            <FileOptionsStatus
              loading={filesLoading}
              error={filesError}
              empty={files.length === 0}
              onReload={reloadFiles}
              emptyText="还没有数据集：先到「数据管理」上传，再回来建版本"
            />
            <select
              aria-label="选择输入文件"
              value={selectedFile}
              onChange={(e) => setSelectedFile(e.target.value)}
              disabled={filesLoading}
              className="pct-aug-w100pct-p4px8px-br4"
            >
              <option value="">请选择文件</option>
              {files.map((file) => (
                <option key={file} value={file}>
                  {file}
                </option>
              ))}
            </select>
          </div>
          <div>
            <label htmlFor="version-label">版本标签：</label>
            <Input
              id="version-label"
              value={newVersionLabel}
              onChange={(e) => setNewVersionLabel(e.target.value)}
              placeholder="例如: v1.0"
            />
          </div>
          <div>
            <label htmlFor="version-desc">版本描述：</label>
            <Input.TextArea
              id="version-desc"
              rows={3}
              value={newVersionDesc}
              onChange={(e) => setNewVersionDesc(e.target.value)}
              placeholder="描述这个版本的内容"
            />
          </div>
        </Space>
      </Modal>

      <Modal
        title="版本对比"
        open={diffModalVisible}
        onOk={handleDiff}
        // 不能用 confirmLoading：antd 的 Modal.handleCancel 在 confirmLoading 为真时直接
        // return，取消按钮和右上角关闭图标都会失灵，对比慢时用户被关在弹窗里出不去。
        // 改成只让「确定」按钮转圈，取消始终可用。
        okButtonProps={{ loading: diffing }}
        onCancel={() => {
          // 关弹窗也等于放弃这一次对比：推进序号作废在途请求，
          // 否则迟到的响应会把结果留在状态里，下次打开弹窗就顶着上一次的结果。
          diffSeq.current += 1
          setDiffing(false)
          setDiffModalVisible(false)
          setDiffResult(null)
        }}
        width={600}
      >
        <Space orientation="vertical" className="pct-aug-w100pct">
          <div>
            <label>版本 1：</label>
            <select
              aria-label="版本 1"
              value={diffVersion1}
              onChange={(e) => setDiffVersion1(e.target.value)}
              className="pct-aug-w100pct-p4px8px-br4"
            >
              <option value="">请选择版本</option>
              {versions.map((v) => (
                <option key={v.version_id} value={v.version_id}>
                  {v.label} ({v.version_id})
                </option>
              ))}
            </select>
          </div>
          <div>
            <label>版本 2：</label>
            <select
              aria-label="版本 2"
              value={diffVersion2}
              onChange={(e) => setDiffVersion2(e.target.value)}
              className="pct-aug-w100pct-p4px8px-br4"
            >
              <option value="">请选择版本</option>
              {versions.map((v) => (
                <option key={v.version_id} value={v.version_id}>
                  {v.label} ({v.version_id})
                </option>
              ))}
            </select>
          </div>
          {diffResult && (
            <Card className="pct-reveal pct-glow-border" size="small" title="对比结果">
              <Space orientation="vertical">
                <div>
                  新增: <Tag color="green">{diffResult.added_count}</Tag>
                </div>
                <div>
                  移除: <Tag color="red">{diffResult.removed_count}</Tag>
                </div>
                <div>
                  修改: <Tag color="orange">{diffResult.modified_count}</Tag>
                </div>
              </Space>
              {diffSections.length > 0 && (
                <Collapse
                  size="small"
                  className="pct-aug-mt2"
                  defaultActiveKey={diffSections.map((section) => section.key)}
                  items={diffSections.map((section) => ({
                    key: section.key,
                    label: `${section.label}（${section.count}）`,
                    children: <DiffItemList items={section.items} count={section.count} />,
                  }))}
                />
              )}
            </Card>
          )}
        </Space>
      </Modal>

      <Modal
        title={`版本详情：${detail?.version_id ?? ''}`}
        open={detailModalVisible}
        onOk={closeDetailModal}
        onCancel={closeDetailModal}
        width={720}
        okText="关闭"
        cancelButtonProps={{ style: { display: 'none' } }}
      >
        {detail && (
          <Space orientation="vertical" className="pct-aug-w100pct">
            <div>标签：{detail.label}</div>
            <div>描述：{detail.description}</div>
            <div>创建时间：{detail.created_at}</div>
            <div data-testid="detail-parent-version">
              父版本：
              <ParentVersion parentVersion={detail.parent_version} />
            </div>
            <div>
              数据条数：<Tag>{detail.item_count}</Tag>
            </div>
            <div>
              元数据：
              <pre data-testid="version-metadata" className="pct-aug-maxh160-ovauto">
                {JSON.stringify(detail.metadata, null, 2)}
              </pre>
            </div>
            {detailItems.length > 0 && (
              <Table
                className="pct-reveal"
                size="small"
                // 版本快照里的条目是任意数据记录（DataItem 只有 instruction/input/output，
                // 没有 id），重复内容是合法数据；没有可证明唯一的业务键，保留下标
                // （antd v6 对此有弃用警告，但编一个会撞的复合键更糟）。
                rowKey={(_, index) => String(index)}
                pagination={{ pageSize: 5 }}
                columns={[
                  {
                    title: 'instruction',
                    dataIndex: 'instruction',
                    key: 'instruction',
                    ellipsis: true,
                  },
                  { title: 'output', dataIndex: 'output', key: 'output', ellipsis: true },
                ]}
                dataSource={detailItems}
              />
            )}
          </Space>
        )}
      </Modal>

      <Modal
        title="操作历史"
        open={historyModalVisible}
        onOk={() => setHistoryModalVisible(false)}
        onCancel={() => setHistoryModalVisible(false)}
        width={720}
        okText="关闭"
        cancelButtonProps={{ style: { display: 'none' } }}
      >
        <Table
          className="pct-reveal"
          size="small"
          rowKey={historyRowKey}
          pagination={{ pageSize: 10 }}
          columns={[
            { title: '操作', dataIndex: 'action', key: 'action' },
            { title: '版本 ID', dataIndex: 'version_id', key: 'version_id' },
            { title: '时间', dataIndex: 'timestamp', key: 'timestamp' },
            {
              title: '详情',
              key: 'detail',
              render: (_, record: VersionHistoryEntry) => JSON.stringify(record.detail),
            },
          ]}
          dataSource={history}
        />
      </Modal>
    </div>
  )
}
