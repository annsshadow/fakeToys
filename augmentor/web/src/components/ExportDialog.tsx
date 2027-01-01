// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { useEffect, useRef, useState } from 'react'
import {
  Modal,
  Form,
  Select,
  Input,
  Button,
  Table,
  Alert,
  Space,
  message,
  Tag,
  type TableColumnsType,
} from 'antd'
import { apiErrorDetail, bulkErrorDetail, previewExport, batchExport } from '../services/api'
import type { ExportPreviewResponse } from '../types/api'
import ResultError from './ResultError'

interface ExportDialogProps {
  /** 待导出的数据集文件名 */
  inputFile?: string
  /** 是否打开 */
  open: boolean
  /** 关闭回调 */
  onClose: () => void
}

const FORMAT_OPTIONS = [
  { label: 'JSONL', value: 'jsonl' },
  { label: 'Llama-Factory', value: 'llama_factory' },
  { label: 'Alpaca', value: 'alpaca' },
  { label: 'ShareGPT', value: 'sharegpt' },
  { label: 'ChatML', value: 'chatml' },
  { label: 'CSV', value: 'csv' },
]

/**
 * 导出配置弹窗
 *
 * 支持「先预览后导出」，避免用户导出后才发现字段缺失。
 */
export default function ExportDialog({ inputFile, open, onClose }: ExportDialogProps) {
  const [form] = Form.useForm()
  const [preview, setPreview] = useState<ExportPreviewResponse | null>(null)
  // t462：预览失败持久错误面；同时清掉旧预览，避免换格式后失败仍留着上一格式的表。
  const [previewError, setPreviewError] = useState<string | null>(null)
  // 预览与导出各用一只 loading：共用时点「预览」会让「导出」也转圈，分不清谁在跑
  const [previewLoading, setPreviewLoading] = useState(false)
  const [exportLoading, setExportLoading] = useState(false)
  // 预览请求序号：换文件或关掉对话框之后，先发后到的旧预览必须作废，
  // 否则旧数据集的转换表会回填到新数据集名下（与 Export 页 previewSeq 同族）。
  const previewSeq = useRef(0)

  // 预览是对「这一份数据集」的结论：换文件或关掉对话框（组件常驻、只是 open 变 false）
  // 之后必须清掉并作废在飞请求，否则旧响应回填 / 下次打开带着上一份的转换表。
  useEffect(() => {
    previewSeq.current += 1
    setPreview(null)
    setPreviewError(null)
  }, [inputFile, open])

  const handlePreview = async () => {
    if (!inputFile) {
      message.warning('请先选择数据集')
      return
    }

    const values = await form.validateFields(['format'])
    const seq = ++previewSeq.current
    setPreviewLoading(true)
    setPreviewError(null)
    try {
      const result = await previewExport(inputFile, values.format)
      if (seq === previewSeq.current) {
        setPreview(result)
        setPreviewError(null)
      }
    } catch (err) {
      if (seq === previewSeq.current) {
        const detail = apiErrorDetail(err, '预览失败，请检查数据集与格式')
        setPreview(null)
        setPreviewError(detail)
      }
    } finally {
      if (seq === previewSeq.current) setPreviewLoading(false)
    }
  }

  const handleExport = async () => {
    if (!inputFile) {
      message.warning('请先选择数据集')
      return
    }

    // 校验失败时 antd 已把字段级错误画在 Form.Item 上；这里必须自己接住，
    // 否则是一次未处理的 rejection（输出目录为空时控制台报 unhandled promise）。
    let values: { format: string; outputDir: string }
    try {
      values = await form.validateFields(['format', 'outputDir'])
    } catch {
      return
    }
    setExportLoading(true)
    try {
      await batchExport({ dataset: inputFile }, values.outputDir, [values.format])
      message.success('导出完成')
      onClose()
    } catch (err) {
      message.error(bulkErrorDetail(err, '导出失败'))
    } finally {
      setExportLoading(false)
    }
  }

  const previewColumns: TableColumnsType<Record<string, unknown>> = preview?.converted_data?.length
    ? Object.keys(preview.converted_data[0]).map((key) => ({
        title: key,
        dataIndex: key,
        key,
        ellipsis: true,
        render: (value: unknown) =>
          typeof value === 'object' ? JSON.stringify(value) : String(value),
      }))
    : []

  return (
    <Modal
      open={open}
      title="导出数据集"
      onCancel={onClose}
      width={880}
      footer={
        <Space>
          <Button onClick={onClose}>取消</Button>
          <Button onClick={handlePreview} loading={previewLoading}>
            预览
          </Button>
          <Button type="primary" onClick={handleExport} loading={exportLoading}>
            导出
          </Button>
        </Space>
      }
    >
      <Form form={form} layout="vertical" initialValues={{ format: 'jsonl' }}>
        <Form.Item name="format" label="导出格式" rules={[{ required: true }]}>
          <Select options={FORMAT_OPTIONS} />
        </Form.Item>
        <Form.Item
          name="outputDir"
          label="输出目录"
          rules={[{ required: true, message: '请输入输出目录' }]}
        >
          <Input placeholder="例如 exports" />
        </Form.Item>
      </Form>

      {previewError && (
        <ResultError
          title="预览失败"
          detail={previewError}
          onRetry={handlePreview}
          className="pct-aug-mb4"
        />
      )}

      {/* 写成 `preview && …` 而不是 `preview?.warnings?.length > 0`：
          后者收窄不了 `preview`，里面的 `preview.warnings.map` 会报「可能为 null」。 */}
      {preview && preview.warnings.length > 0 && (
        <Alert
          type="warning"
          showIcon
          className="pct-aug-mb4"
          title="导出前请留意以下问题"
          description={
            <ul className="pct-aug-m0-pl18">
              {preview.warnings.map((warning, index) => (
                <li key={index}>{warning}</li>
              ))}
            </ul>
          }
        />
      )}

      {preview && (
        <>
          <Space className="pct-aug-mb2">
            <Tag color="blue">共 {preview.format_info?.total_items ?? 0} 条</Tag>
            <Tag color="green">预览 {preview.format_info?.preview_items ?? 0} 条</Tag>
          </Space>
          <Table
            className="pct-reveal"
            size="small"
            // 转换预览的行随目标格式而变（converted_data 是开放对象），没有可证明唯一的键 ⇒ 保留下标。
            rowKey={(_, index) => String(index)}
            columns={previewColumns}
            dataSource={preview.converted_data || []}
            pagination={false}
            scroll={{ x: 'max-content' }}
          />
        </>
      )}
    </Modal>
  )
}
