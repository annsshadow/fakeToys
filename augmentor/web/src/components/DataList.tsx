// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { useEffect, useRef, useState } from 'react'
import { Card, Select, Table, Input, Space, Tag, Button } from 'antd'
import { apiErrorDetail, loadData } from '../services/api'
import { useFileOptions } from '../hooks/useFileOptions'
import type { UseFileOptionsResult } from '../hooks/useFileOptions'
import FileOptionsStatus from './FileOptionsStatus'
import ResultError from './ResultError'
import type { DataItem } from '../types/api'

interface DataListProps {
  /** 当前选中的数据集文件名 */
  value?: string
  /** 选择变化回调 */
  onChange?: (filename: string) => void
  /** 预览条数 */
  previewSize?: number
  /** 是否显示预览表格 */
  showPreview?: boolean
  /**
   * 外部已取好的文件列表（t325）。
   *
   * 页面自己已经用 `useFileOptions` 取过数时传进来：组件不再重复请求，
   * 也不再画第二只三态提示条（页面在卡片外已经画了一份）。
   */
  fileOptions?: UseFileOptionsResult
}

/**
 * 数据集选择与预览组件
 *
 * 统一各页面选择数据集的交互，避免每个页面重复实现分页与搜索逻辑。
 */
export default function DataList({
  value,
  onChange,
  previewSize = 5,
  showPreview = true,
  fileOptions,
}: DataListProps) {
  // t325：文件列表三态走共享 hook；外部传入 fileOptions 时复用页面那一份取数
  const ownOptions = useFileOptions({ autoLoad: !fileOptions })
  const {
    names: files,
    loading: filesLoading,
    error: filesError,
    reload: reloadFiles,
  } = fileOptions ?? ownOptions
  const [items, setItems] = useState<DataItem[]>([])
  const [total, setTotal] = useState(0)
  const [search, setSearch] = useState('')
  const [loading, setLoading] = useState(false)
  // t413：预览失败的持久错误面（替代转瞬 toast）；重试只推进 reloadKey，
  // 取数仍由下面那只 effect 拥有（与断点列表的刷新按钮同一思路）。
  const [previewError, setPreviewError] = useState<string | null>(null)
  const [reloadKey, setReloadKey] = useState(0)
  // 预览请求序号：快速切换文件时，先发后到的旧响应不能覆盖新预览
  const previewSeq = useRef(0)

  useEffect(() => {
    if (!value || !showPreview) {
      setItems([])
      setTotal(0)
      setPreviewError(null)
      return
    }

    const seq = ++previewSeq.current
    // t413：一开始就清旧行/旧条数并收起旧错误 —— 失败时绝不把上一个文件的预览
    // 挂在新文件名下；加载过场里也不拿旧行充数（Table 自带的 loading 盖住空表）。
    setItems([])
    setTotal(0)
    setPreviewError(null)
    setLoading(true)
    loadData(value, 1, previewSize, search)
      .then((result) => {
        if (seq !== previewSeq.current) return
        setItems(result.items || [])
        setTotal(result.total || 0)
      })
      .catch((err) => {
        if (seq !== previewSeq.current) return
        // 持久错误行代替 toast：失败之后用户仍能看到原因，并就地重试。
        setPreviewError(apiErrorDetail(err, '加载数据预览失败'))
      })
      .finally(() => {
        if (seq === previewSeq.current) setLoading(false)
      })
  }, [value, search, previewSize, showPreview, reloadKey])

  const columns = [
    {
      title: '问题',
      dataIndex: 'instruction',
      key: 'instruction',
      ellipsis: true,
    },
    {
      title: '回答',
      dataIndex: 'output',
      key: 'output',
      ellipsis: true,
    },
  ]

  return (
    <Card
      title="数据集"
      extra={<Tag color="blue">共 {total} 条</Tag>}
      className="pct-aug-mb4 pct-reveal pct-glow-border"
    >
      {!fileOptions && (
        <FileOptionsStatus
          loading={filesLoading}
          error={filesError}
          empty={files.length === 0}
          onReload={reloadFiles}
        />
      )}
      <Space className="pct-aug-mb4" wrap>
        <Select
          aria-label="选择数据集"
          className="pct-aug-w320"
          value={value || undefined}
          onChange={onChange}
          placeholder="请选择数据集"
          loading={filesLoading}
          options={files.map((name) => ({ label: name, value: name }))}
        />
        <Button size="small" aria-label="刷新数据集列表" onClick={reloadFiles}>
          刷新
        </Button>
        {showPreview && (
          <Input.Search
            aria-label="搜索问题或回答"
            className="pct-aug-w240"
            placeholder="搜索问题或回答"
            allowClear
            onSearch={setSearch}
          />
        )}
      </Space>

      {showPreview && previewError && (
        <ResultError
          title="加载数据预览失败"
          detail={previewError}
          onRetry={() => setReloadKey((key) => key + 1)}
          className="pct-aug-mb4"
        />
      )}

      {showPreview && (
        <Table
          className="pct-reveal"
          size="small"
          // 文件预览条目是数据记录（DataItem 无 id，内容可重复）⇒ 保留下标。
          rowKey={(_, index) => String(index)}
          loading={loading}
          columns={columns}
          dataSource={items}
          pagination={false}
        />
      )}
    </Card>
  )
}
