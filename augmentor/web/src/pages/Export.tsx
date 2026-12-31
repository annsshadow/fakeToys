// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { useCallback, useEffect, useRef, useState } from 'react'
import {
  Card,
  Button,
  Table,
  Tag,
  Space,
  Alert,
  message,
  Form,
  Select,
  Input,
  Listy,
  type TableColumnsType,
} from 'antd'
import DataList from '../components/DataList'
import ExportDialog from '../components/ExportDialog'
import {
  apiErrorDetail,
  bulkErrorDetail,
  getExportFormats,
  previewExport,
  batchExport,
} from '../services/api'
import type { ExportPreviewResponse } from '../types/api'
import { useFileOptions } from '../hooks/useFileOptions'
import FileOptionsStatus from '../components/FileOptionsStatus'

/** 预览服务只实现了这六种原生格式；其余格式仅供批量导出（t689） */
const PREVIEW_FORMATS = ['jsonl', 'llama_factory', 'alpaca', 'sharegpt', 'chatml', 'csv']

/** 批量导出表单的字段，与各 `Form.Item` 的 `name` 一一对应 */
interface BatchExportFormValues {
  files: string[]
  formats: string[]
  outputDir: string
}

/**
 * 导出中心
 *
 * 支持格式预览、单数据集导出与批量导出，
 * 对应需求 R8 / R9 / R10。
 */
export default function Export() {
  const [file, setFile] = useState('')
  const [formats, setFormats] = useState<string[]>([])
  // t326：格式清单的取数走三态（加载中/失败/空态）。改前失败只弹一条 toast：
  // 页面无痕、不可重试；已取到的清单也不会被失败清掉（与 t235 文件列表同口径）。
  const [formatsLoading, setFormatsLoading] = useState(true)
  const [formatsError, setFormatsError] = useState<string | null>(null)
  const [previewFormat, setPreviewFormat] = useState('jsonl')
  const [preview, setPreview] = useState<ExportPreviewResponse | null>(null)
  const [dialogOpen, setDialogOpen] = useState(false)
  // 两只动作各有各的忙态：此前共用一只 loading，预览在飞时批量导出按钮也跟着转圈，
  // 任一只先回来就把另一只的 loading 清掉（按钮提前可点 ⇒ 可重复提交）。
  const [busy, setBusy] = useState<'preview' | 'batch' | null>(null)
  // 预览的请求序号：换文件/换格式之后，先发后到的旧响应必须作废（否则旧表挂在新选择下）。
  const previewSeq = useRef(0)
  // 批量导出的候选数据集：此前下拉恒只有「当前选中文件」一项，多选形同虚设。
  // t235：三态统一走 useFileOptions（loading/error/空态指引 + 刷新）。
  // t325：整份结果也传给 DataList，避免同一列表请求两次、提示条出现两处。
  const fileOptions = useFileOptions()
  const {
    names: allFiles,
    loading: filesLoading,
    error: filesError,
    reload: reloadFiles,
  } = fileOptions
  const [batchForm] = Form.useForm()
  const [batchResult, setBatchResult] = useState<Record<string, Record<string, string>> | null>(
    null,
  )

  const loadFormats = useCallback(() => {
    setFormatsLoading(true)
    setFormatsError(null)
    getExportFormats()
      .then((result) => setFormats(result.formats || []))
      .catch((err) => setFormatsError(apiErrorDetail(err, '加载导出格式失败')))
      .finally(() => setFormatsLoading(false))
  }, [])

  useEffect(() => {
    loadFormats()
  }, [loadFormats])

  const handlePreview = async () => {
    if (!file) {
      message.warning('请先选择数据集')
      return
    }
    if (busy) {
      message.warning('上一个操作还没完成，请稍候')
      return
    }
    const seq = ++previewSeq.current
    setBusy('preview')
    try {
      const result = await previewExport(file, previewFormat)
      if (seq === previewSeq.current) setPreview(result)
    } catch (err) {
      if (seq === previewSeq.current) message.error(apiErrorDetail(err, '预览失败'))
    } finally {
      if (seq === previewSeq.current) setBusy(null)
    }
  }

  // 预览是对「某一份文件 + 某一个目标格式」的结论：换任一边都必须清掉，
  // 否则表格与计数会挂在新选择下，读起来像是新文件/新格式的读数。
  // 同时作废在飞的那次预览（序号 +1），并只清「预览」自己的忙态（批量导出照常）。
  const invalidatePreview = () => {
    previewSeq.current += 1
    setBusy((current) => (current === 'preview' ? null : current))
  }

  const handleFileChange = (next: string) => {
    if (next !== file) {
      invalidatePreview()
      setPreview(null)
    }
    setFile(next)
  }

  const handleFormatChange = (next: string) => {
    if (next !== previewFormat) {
      invalidatePreview()
      setPreview(null)
    }
    setPreviewFormat(next)
  }

  const handleBatch = async (values: BatchExportFormValues) => {
    if (busy) {
      message.warning('上一个操作还没完成，请稍候')
      return
    }
    setBusy('batch')
    try {
      const datasets = values.files.reduce((acc: Record<string, string>, name: string) => {
        // 键用完整文件名：去扩展名会让 a.json / a.jsonl 这类同名文件静默互相覆盖
        acc[name] = name
        return acc
      }, {})
      const result = await batchExport(datasets, values.outputDir, values.formats)
      setBatchResult(result.results)
      message.success('批量导出完成')
    } catch (err) {
      // 失败时清掉上一次成功留下的结果列表：否则失败后仍显示旧「导出结果」，
      // 看起来像本次也成功了（与 stale preview 同族）。
      setBatchResult(null)
      message.error(bulkErrorDetail(err, '批量导出失败'))
    } finally {
      setBusy(null)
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
    <div>
      <DataList
        value={file}
        onChange={handleFileChange}
        previewSize={3}
        fileOptions={fileOptions}
      />

      <Card title="格式预览" style={{ marginBottom: 16 }}>
        {/* t326：清单取数失败/为空不再只有 toast，错误面带 detail 与重试，旧清单保留 */}
        {formatsError ? (
          <Alert
            type="error"
            showIcon
            style={{ marginBottom: 16 }}
            title="导出格式清单加载失败"
            description={
              <Space wrap>
                {formatsError}
                {formats.length > 0 && <span>（下方选项仍为上次成功读数）</span>}
                <Button size="small" onClick={loadFormats}>
                  重试
                </Button>
              </Space>
            }
          />
        ) : !formatsLoading && formats.length === 0 ? (
          <Alert
            type="info"
            showIcon
            style={{ marginBottom: 16 }}
            title="后端未返回可用的导出格式：预览与批量导出暂时没有可选项"
            description={
              <Button size="small" onClick={loadFormats}>
                重试
              </Button>
            }
          />
        ) : null}
        <Space wrap style={{ marginBottom: 16 }}>
          <Select
            style={{ width: 220 }}
            aria-label="预览格式"
            value={previewFormat}
            onChange={handleFormatChange}
            options={formats
              .filter((fmt) => PREVIEW_FORMATS.includes(fmt))
              .map((fmt) => ({ label: fmt, value: fmt }))}
          />
          <Button size="small" onClick={loadFormats} disabled={formatsLoading}>
            刷新格式
          </Button>
          <Button
            type="primary"
            loading={busy === 'preview'}
            // antd6 的 loading 按钮 DOM 上 disabled=false 且无忙碌语义，屏幕阅读器
            // 会误判按钮可操作（t579）。显式补 aria-busy/aria-disabled。
            aria-busy={busy === 'preview'}
            aria-disabled={busy !== null}
            disabled={busy === 'batch'}
            onClick={handlePreview}
          >
            预览转换结果
          </Button>
          <Button onClick={() => setDialogOpen(true)} disabled={!file}>
            导出数据集
          </Button>
        </Space>

        {/* 写成 `preview && …` 而不是 `preview?.warnings?.length > 0`：
            后者收窄不了 `preview`，里面的 `preview.warnings.map` 会报「可能为 null」。 */}
        {preview && preview.warnings.length > 0 && (
          <Alert
            type="warning"
            showIcon
            style={{ marginBottom: 16 }}
            title="导出前请留意以下问题"
            description={
              <ul style={{ margin: 0, paddingLeft: 18 }}>
                {preview.warnings.map((warning, index) => (
                  <li key={index}>{warning}</li>
                ))}
              </ul>
            }
          />
        )}

        {preview && (
          <>
            <Space style={{ marginBottom: 8 }}>
              <Tag color="blue">共 {preview.format_info?.total_items ?? 0} 条</Tag>
              <Tag color="green">预览 {preview.format_info?.preview_items ?? 0} 条</Tag>
            </Space>
            <Table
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
      </Card>

      <Card title="批量导出">
        <FileOptionsStatus
          loading={filesLoading}
          error={filesError}
          empty={allFiles.length === 0}
          onReload={reloadFiles}
          emptyText="还没有可导出的数据集：先到「数据管理」上传"
        />
        <Form form={batchForm} layout="inline" onFinish={handleBatch}>
          <Form.Item name="files" rules={[{ required: true, message: '请选择数据集' }]}>
            <Select
              mode="multiple"
              style={{ minWidth: 320 }}
              placeholder="选择多个数据集"
              loading={filesLoading}
              options={(file && !allFiles.includes(file) ? [file, ...allFiles] : allFiles).map(
                (name) => ({ label: name, value: name }),
              )}
            />
          </Form.Item>
          <Form.Item name="formats" rules={[{ required: true, message: '请选择格式' }]}>
            <Select
              mode="multiple"
              style={{ minWidth: 260 }}
              placeholder="选择导出格式"
              options={formats.map((fmt) => ({ label: fmt, value: fmt }))}
            />
          </Form.Item>
          <Form.Item name="outputDir" rules={[{ required: true, message: '请输入输出目录' }]}>
            <Input placeholder="输出目录" />
          </Form.Item>
          <Form.Item>
            <Button
              type="primary"
              htmlType="submit"
              loading={busy === 'batch'}
              aria-busy={busy === 'batch'}
              aria-disabled={busy !== null}
              disabled={busy === 'preview'}
            >
              批量导出
            </Button>
          </Form.Item>
        </Form>

        {/* t534：List → Listy（antd v6 弃用 List）。Listy 是虚拟列表 API，
            这几份回执都很小，virtual={false} 保持「全部渲染」的既有语义。 */}
        {batchResult && (
          <div style={{ marginTop: 16 }}>
            <strong>导出结果</strong>
            <div style={{ marginTop: 8, border: '1px solid var(--border)', borderRadius: 8 }}>
              <Listy
                virtual={false}
                items={Object.entries(batchResult)}
                rowKey={(entry) => entry[0]}
                itemRender={([name, files]: [string, Record<string, string>]) => (
                  <div
                    style={{ padding: '8px 16px', borderBottom: '1px solid var(--border-soft)' }}
                  >
                    <Space wrap>
                      <Tag color="blue">{name}</Tag>
                      {Object.entries(files).map(([fmt, path]) => (
                        <Tag key={fmt} color="green">
                          {fmt}: {String(path)}
                        </Tag>
                      ))}
                    </Space>
                  </div>
                )}
              />
            </div>
          </div>
        )}
      </Card>

      <ExportDialog inputFile={file} open={dialogOpen} onClose={() => setDialogOpen(false)} />
    </div>
  )
}
