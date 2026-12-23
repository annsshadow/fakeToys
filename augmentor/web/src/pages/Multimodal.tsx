// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { useCallback, useEffect, useState } from 'react'
import {
  Card,
  Form,
  Input,
  Button,
  Space,
  Table,
  Tag,
  Alert,
  Row,
  Col,
  Statistic,
  message,
  type TableColumnsType,
} from 'antd'
import {
  apiErrorDetail,
  getMultimodalFormats,
  processMultimodal,
  scanMultimodal,
} from '../services/api'
import type {
  MultimodalFormatsResponse,
  MultimodalRecord,
  MultimodalScanResponse,
} from '../types/api'
import ResultError from '../components/ResultError'

/** 单条处理表单的字段 */
interface ProcessFormValues {
  text?: string
  image?: string
  audio?: string
}

/** 目录扫描表单的字段 */
interface ScanFormValues {
  directory: string
}

/**
 * 多模态数据处理
 *
 * 支持单条融合与目录扫描，对应需求 R19。
 */
export default function Multimodal() {
  const [formats, setFormats] = useState<MultimodalFormatsResponse | null>(null)
  // t599：格式清单加载失败要有页面内重试入口。只 message.error 一下的话，formats
  // 保持 null，顶部 Alert 永久停在「正在加载支持的格式…」，用户只能整页刷新。
  const [formatsLoadError, setFormatsLoadError] = useState('')
  const [singleResult, setSingleResult] = useState<MultimodalRecord | null>(null)
  const [scanResult, setScanResult] = useState<MultimodalScanResponse | null>(null)
  const [processLoading, setProcessLoading] = useState(false)
  const [scanLoading, setScanLoading] = useState(false)
  const [form] = Form.useForm()
  const [scanForm] = Form.useForm()
  // t241 M1（B 模式）：处理/扫描结果都绑定输入表单，失败时必须清空旧结果，
  // 只留这一格自己的错误面；重试走 form.submit()，读的是当前表单值。
  const [processError, setProcessError] = useState<{ title: string; detail: string } | null>(null)
  const [scanError, setScanError] = useState<{ title: string; detail: string } | null>(null)

  const loadFormats = useCallback(() => {
    setFormatsLoadError('')
    getMultimodalFormats()
      .then((result) => setFormats(result))
      .catch((err) => setFormatsLoadError(apiErrorDetail(err, '加载多模态格式失败')))
  }, [])

  useEffect(() => {
    loadFormats()
  }, [loadFormats])

  const handleProcess = async (values: ProcessFormValues) => {
    setProcessLoading(true)
    try {
      setSingleResult(await processMultimodal(values.text, values.image, values.audio))
      setProcessError(null)
    } catch (err) {
      const detail = apiErrorDetail(err, '多模态处理失败')
      message.error(detail)
      setSingleResult(null)
      setProcessError({ title: '多模态处理失败', detail })
    } finally {
      setProcessLoading(false)
    }
  }

  const handleScan = async (values: ScanFormValues) => {
    setScanLoading(true)
    try {
      setScanResult(await scanMultimodal(values.directory))
      setScanError(null)
    } catch (err) {
      const detail = apiErrorDetail(err, '目录扫描失败，请确认目录存在')
      message.error(detail)
      setScanResult(null)
      setScanError({ title: '目录扫描失败', detail })
    } finally {
      setScanLoading(false)
    }
  }

  const recordColumns: TableColumnsType<MultimodalRecord> = [
    { title: '文本', dataIndex: 'text', key: 'text', ellipsis: true },
    {
      title: '模态',
      dataIndex: 'modalities',
      key: 'modalities',
      render: (modalities: string[]) => (
        <>
          {(modalities || []).map((item) => (
            <Tag key={item} color="blue">
              {item}
            </Tag>
          ))}
        </>
      ),
    },
    {
      title: '状态',
      dataIndex: 'valid',
      key: 'valid',
      render: (valid: boolean) => (
        <Tag color={valid ? 'green' : 'red'}>{valid ? '有效' : '无效'}</Tag>
      ),
    },
    {
      title: '错误',
      dataIndex: 'errors',
      key: 'errors',
      render: (errors: string[]) => (errors || []).join('; '),
    },
  ]

  return (
    <div>
      <Alert
        type={formatsLoadError ? 'error' : 'info'}
        showIcon
        style={{ marginBottom: 16 }}
        title="多模态数据处理"
        action={
          formatsLoadError ? (
            <Button size="small" onClick={loadFormats}>
              重试
            </Button>
          ) : undefined
        }
        description={
          formatsLoadError
            ? formatsLoadError
            : formats
              ? `支持图像格式：${formats.image_extensions.join('、')}；支持音频格式：${formats.audio_extensions.join('、')}`
              : '正在加载支持的格式…'
        }
      />

      <Row gutter={16}>
        <Col span={12}>
          <Card title="单条处理">
            <Form form={form} layout="vertical" onFinish={handleProcess}>
              <Form.Item
                name="text"
                label="文本说明"
                rules={[
                  {
                    validator: () => {
                      const { text, image, audio } = form.getFieldsValue()
                      return text || image || audio
                        ? Promise.resolve()
                        : Promise.reject(new Error('文本、图像、音频至少填一项'))
                    },
                  },
                ]}
              >
                <Input.TextArea rows={3} placeholder="可选，作为该记录的文本描述" />
              </Form.Item>
              <Form.Item name="image" label="图像路径">
                <Input placeholder="例如 data/images/sample.png" />
              </Form.Item>
              <Form.Item name="audio" label="音频路径">
                <Input placeholder="例如 data/audio/sample.wav" />
              </Form.Item>
            <Button type="primary" htmlType="submit" loading={processLoading}>
              处理
            </Button>
            </Form>

            {processError && (
              <ResultError
                style={{ marginTop: 12 }}
                title={processError.title}
                detail={processError.detail}
                onRetry={() => form.submit()}
              />
            )}

            {singleResult && (
              <div style={{ marginTop: 16 }}>
                <Space wrap>
                  {(singleResult.modalities || []).map((item) => (
                    <Tag key={item} color="blue">
                      {item}
                    </Tag>
                  ))}
                  <Tag color={singleResult.valid ? 'green' : 'red'}>
                    {singleResult.valid ? '有效' : '无效'}
                  </Tag>
                </Space>
                {singleResult.image && (
                  <Card size="small" title="图像信息" style={{ marginTop: 12 }}>
                    <Statistic
                      title="尺寸"
                      value={`${singleResult.image.width} × ${singleResult.image.height}`}
                    />
                    <div style={{ color: '#888', fontSize: 12 }}>
                      格式 {singleResult.image.format} · {singleResult.image.size_bytes} 字节
                    </div>
                  </Card>
                )}
                {singleResult.audio && (
                  <Card size="small" title="音频信息" style={{ marginTop: 12 }}>
                    <Statistic
                      title="时长"
                      value={singleResult.audio.duration?.toFixed?.(2) ?? 0}
                      suffix="秒"
                    />
                    <div style={{ color: '#888', fontSize: 12 }}>
                      采样率 {singleResult.audio.sample_rate} Hz · {singleResult.audio.channels}{' '}
                      声道
                    </div>
                  </Card>
                )}
              </div>
            )}
          </Card>
        </Col>

        <Col span={12}>
          <Card title="目录扫描">
            <Form form={scanForm} layout="vertical" onFinish={handleScan}>
              <Form.Item
                name="directory"
                label="目录路径"
                rules={[{ required: true, message: '请输入目录路径' }]}
              >
                <Input placeholder="例如 data/multimodal" />
              </Form.Item>
              <Button type="primary" htmlType="submit" loading={scanLoading}>
                扫描目录
              </Button>
            </Form>

            {scanError && (
              <ResultError
                style={{ marginTop: 12 }}
                title={scanError.title}
                detail={scanError.detail}
                onRetry={() => scanForm.submit()}
              />
            )}

            {scanResult && (
              <>
                <Row gutter={16} style={{ marginTop: 16 }}>
                  <Col span={8}>
                    <Statistic title="记录数" value={scanResult.total_records} />
                  </Col>
                  <Col span={8}>
                    <Statistic title="有效" value={scanResult.valid_records} />
                  </Col>
                  <Col span={8}>
                    <Statistic title="错误" value={scanResult.error_count} />
                  </Col>
                </Row>
                {/* A401：同名同模态互相覆盖、子目录整只跳过这两件事改前在回执里
                    各占 0 条 ⇒ 「扫了 4 只、只处理 3 只」不可见。现在逐条点名。 */}
                {(scanResult.warning_count || 0) > 0 && (
                  <Alert
                    style={{ marginTop: 16 }}
                    type="warning"
                    showIcon
                    title={`扫描有 ${scanResult.warning_count} 条告警`}
                    description={
                      <ul style={{ margin: 0, paddingInlineStart: 16 }}>
                        {(scanResult.warnings || []).map((w, i) => (
                          <li key={i}>{w}</li>
                        ))}
                      </ul>
                    }
                  />
                )}
                {/* A402：逐条记录那一维有上限（回执只给前 N 条）⇒ 被截过时要点名，
                    否则「表里只有 20 行」会被读成「目录里只有 20 只文件」。 */}
                {scanResult.records_truncated && (
                  <Alert
                    style={{ marginTop: 16 }}
                    type="info"
                    showIcon
                    title={`逐条记录被截断：共 ${scanResult.total_records} 条，表里只列了前 ${(scanResult.records || []).length} 条`}
                  />
                )}
                <Table
                  size="small"
                  style={{ marginTop: 16 }}
                  // 扫描回执的逐条记录没有 id（text/image/audio 都可能重复）⇒ 保留下标。
                  rowKey={(_, index) => String(index)}
                  columns={recordColumns}
                  dataSource={scanResult.records || []}
                  pagination={{ pageSize: 5 }}
                />
              </>
            )}
          </Card>
        </Col>
      </Row>
    </div>
  )
}
