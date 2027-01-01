// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 取数 / 动作失败的统一错误面（t241）
 *
 * - 首载失败（B 模式清空后 / A 模式从未成功过）：错误 Alert + 后端 detail + 重试按钮；
 * - A 模式刷新失败（旧读数仍在展示）：传 staleAt，标题旁标「显示的是上次读数（时刻）」，
 *   让用户知道屏幕上的数字不是本次取数的结果。
 *
 * 只负责渲染；去重/清空/序号守卫由调用方的结果信封负责。
 */
import { Alert, Button, Space, Tag } from 'antd'
import type { CSSProperties, ReactNode } from 'react'

export interface ResultErrorProps {
  title: string
  /** 后端 detail 或 apiErrorDetail 的结果；与标题相同或为空时不重复渲染 */
  detail?: string | null
  /** 重试回调（重放同一动作 / 重新取数） */
  onRetry?: () => void
  /** A 模式：上次成功时刻（毫秒时间戳）；传了才标「显示的是上次读数」 */
  staleAt?: number | null
  retryText?: string
  style?: CSSProperties
  className?: string
  /** 标题旁的附加说明（例如哪些内容仍是旧值） */
  extra?: ReactNode
}

/** 仅展示到秒的本地时刻，不猜时区、不四舍五入 */
const formatReadingTime = (ts: number): string =>
  new Date(ts).toLocaleTimeString('zh-CN', { hour12: false })

export default function ResultError({
  title,
  detail,
  onRetry,
  staleAt,
  retryText = '重试',
  style,
  className,
  extra,
}: ResultErrorProps) {
  return (
    <Alert
      type="error"
      showIcon
      style={style}
      className={['pct-error-state', className].filter(Boolean).join(' ')}
      title={
        <Space size={8} wrap>
          <span>{title}</span>
          {staleAt ? (
            <Tag color="orange">显示的是上次读数（{formatReadingTime(staleAt)}）</Tag>
          ) : null}
          {extra}
        </Space>
      }
      description={
        <>
          {detail && detail !== title ? <div>{detail}</div> : null}
          {onRetry ? (
            <Button
              aria-label={retryText}
              className="pct-aug-mt1"
              onClick={() => {
                void onRetry()
              }}
            >
              {retryText}
            </Button>
          ) : null}
        </>
      }
    />
  )
}
