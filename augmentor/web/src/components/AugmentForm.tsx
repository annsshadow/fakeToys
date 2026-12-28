// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { useCallback, useEffect, useRef, useState } from 'react'
import { Card, Form, Select, Input, Button, Space, message, Alert } from 'antd'
import { apiErrorDetail, startAugmentation, getProgress } from '../services/api'
import { useFileOptions } from '../hooks/useFileOptions'
import FileOptionsStatus from './FileOptionsStatus'
import ResultError from './ResultError'
import type { AugmentProgress } from '../types/api'

interface AugmentFormProps {
  /** 增强任务提交成功后的回调 */
  onSubmitted?: () => void
  /**
   * 模型后端是否可用（来自 `/api/status` 的 model_available）。
   * 传 false 时禁用提交并给出配置引导；undefined 保持原有行为。
   */
  modelAvailable?: boolean
}

/** 表单字段，与各 `Form.Item` 的 `name` 一一对应 */
interface AugmentFormValues {
  inputFile: string
  outputFile: string
  useQuality: boolean
  useDedup: boolean
  useCheckpoint: boolean
  useAsync: boolean
}

const ENABLE_OPTIONS = [
  { label: '启用', value: true },
  { label: '禁用', value: false },
]

/**
 * 增强任务配置表单
 *
 * 把「选数据 → 设参数 → 启动」这条最高频路径封装为单一组件，
 * 供仪表盘等页面直接复用。
 */
export default function AugmentForm({ onSubmitted, modelAvailable }: AugmentFormProps) {
  const [form] = Form.useForm()
  // t325：文件列表三态走共享 hook（失败保留旧列表 + 持久错误 + 重试，空态指引 + 刷新）
  const {
    names: files,
    loading: filesLoading,
    error: filesError,
    reload: reloadFiles,
  } = useFileOptions()
  const [submitting, setSubmitting] = useState(false)
  const [progress, setProgress] = useState<AugmentProgress | null>(null)

  // 轮询开关：终态或「没有任务在跑」时收表。改前是空依赖的 setInterval，
  // 任务结束之后照打不误（与 Augmentation 页 L277 修过的是同一类）。
  const [polling, setPolling] = useState(true)
  // 刚提交的任务可能还没建断点，这时后端会回 no_checkpoint，不能据此收表。
  const runningRef = useRef(false)
  // 同一段轮询故障只提示一次：每 5 秒刷一条会把页面淹掉；成功一拍后重新允许提示。
  const pollErrorShownRef = useRef(false)
  // t426/t467：除了去重 toast，再记持久错误态与最后一次成功读数时刻，
  // 让「当前进度 X%」旁明示这是旧读数，并提供即时重试；下一拍成功即清掉。
  const [pollError, setPollError] = useState<string | null>(null)
  const [progressAt, setProgressAt] = useState<number | null>(null)

  const pollProgress = useCallback(async () => {
    try {
      const result = await getProgress()
      pollErrorShownRef.current = false
      setPollError(null)
      setProgressAt(Date.now())
      setProgress(result)
      if ('task_id' in result) {
        if (result.progress >= 1) {
          runningRef.current = false
          setPolling(false)
        }
      } else if (!runningRef.current) {
        setPolling(false)
      }
    } catch (err) {
      const detail = apiErrorDetail(err, '获取增强进度失败')
      setPollError(detail)
      // 失败不能永久静默：进度面板会停在上一次读数，用户会以为任务还在跑。
      if (pollErrorShownRef.current) return
      pollErrorShownRef.current = true
      message.error(apiErrorDetail(err, '获取增强进度失败'))
    }
  }, [])

  useEffect(() => {
    if (!polling) return
    const timer = setInterval(() => {
      void pollProgress()
    }, 5000)
    return () => clearInterval(timer)
  }, [polling, pollProgress])

  const handleSubmit = async (values: AugmentFormValues) => {
    if (modelAvailable === false) {
      message.warning('当前没有可用的模型后端，无法启动增强任务')
      return
    }
    setSubmitting(true)
    runningRef.current = true
    try {
      await startAugmentation(
        values.inputFile,
        values.outputFile,
        values.useQuality,
        values.useDedup,
        values.useCheckpoint,
        values.useAsync,
      )
      message.success('增强任务已提交，可在进度面板查看状态')
      // 上一轮到终态收过表，这里重新起表，否则第二次提交不再刷新进度。
      setPolling(true)
      onSubmitted?.()
    } catch (err) {
      runningRef.current = false
      message.error(apiErrorDetail(err, '增强任务启动失败'))
    } finally {
      setSubmitting(false)
    }
  }

  return (
    <Card title="快速增强">
      <FileOptionsStatus
        loading={filesLoading}
        error={filesError}
        empty={files.length === 0}
        onReload={reloadFiles}
      />
      {modelAvailable === false ? (
        <Alert
          type="warning"
          showIcon
          style={{ marginBottom: 16 }}
          title="当前没有可用的模型后端"
          description="增强任务依赖模型调用，现在启动会逐条失败。请先在 config.yaml 的 models 段配置 API Key，或设置对应环境变量、启用本地 Ollama 后重启服务。"
          action={
            <Button size="small" href={`${import.meta.env.BASE_URL}settings`}>
              前往配置管理
            </Button>
          }
        />
      ) : null}
      <Space style={{ marginBottom: 8 }}>
        <Button size="small" onClick={() => void reloadFiles()}>
          刷新文件列表
        </Button>
      </Space>
      <Form
        form={form}
        layout="vertical"
        initialValues={{
          useQuality: true,
          useDedup: true,
          useCheckpoint: true,
          useAsync: false,
        }}
        onFinish={handleSubmit}
      >
        <Form.Item
          name="inputFile"
          label="输入数据集"
          rules={[{ required: true, message: '请选择输入数据集' }]}
        >
          <Select
            placeholder="请选择种子数据文件"
            loading={filesLoading}
            options={files.map((name) => ({ label: name, value: name }))}
          />
        </Form.Item>

        <Form.Item
          name="outputFile"
          label="输出文件名"
          rules={[{ required: true, message: '请输入输出文件名' }]}
        >
          <Input placeholder="例如 train_data_augmented.json" />
        </Form.Item>

        <Space wrap size="large">
          <Form.Item name="useQuality" label="质量检查" style={{ marginBottom: 0 }}>
            <Select style={{ width: 110 }} options={ENABLE_OPTIONS} />
          </Form.Item>
          <Form.Item name="useDedup" label="智能去重" style={{ marginBottom: 0 }}>
            <Select style={{ width: 110 }} options={ENABLE_OPTIONS} />
          </Form.Item>
          <Form.Item name="useCheckpoint" label="断点续传" style={{ marginBottom: 0 }}>
            <Select style={{ width: 110 }} options={ENABLE_OPTIONS} />
          </Form.Item>
          <Form.Item name="useAsync" label="异步引擎" style={{ marginBottom: 0 }}>
            <Select style={{ width: 110 }} options={ENABLE_OPTIONS} />
          </Form.Item>
        </Space>

        <Form.Item style={{ marginTop: 16, marginBottom: 0 }}>
          <Button
            type="primary"
            htmlType="submit"
            loading={submitting}
            disabled={modelAvailable === false}
          >
            启动增强任务
          </Button>
        </Form.Item>
      </Form>

      {/* 无进行中任务时后端只返回 `{ status: 'no_checkpoint' }`，靠 `task_id` 判别 */}
      {pollError && (
        <ResultError
          title="进度轮询失败"
          detail={pollError}
          onRetry={() => {
            void pollProgress()
          }}
          staleAt={progressAt}
          style={{ marginTop: 16 }}
        />
      )}
      {progress &&
        'task_id' in progress &&
        // 终态不再写「当前进度」：那句话在任务结束后会一直挂着，让人以为还在跑。
        // 读数（条数、失败数）保留，只把语气换成明确的「上次任务已完成」。
        (progress.progress >= 1 ? (
          <Alert
            style={{ marginTop: 16 }}
            type={progress.failed_items > 0 ? 'warning' : 'success'}
            showIcon
            title={
              progress.failed_items > 0
                ? `上次任务已结束，其中 ${progress.failed_items} 条失败`
                : '上次任务已完成'
            }
            description={`已处理 ${progress.processed_items ?? 0} / ${progress.total_items ?? 0} 条`}
          />
        ) : (
          <Alert
            style={{ marginTop: 16 }}
            type="info"
            showIcon
            title={`当前进度 ${progress.progress_percent || '0%'}`}
            description={`已处理 ${progress.processed_items ?? 0} / ${progress.total_items ?? 0} 条，预计剩余 ${progress.remaining_time || '未知'}`}
          />
        ))}
    </Card>
  )
}
