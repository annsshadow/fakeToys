// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 数据文件列表的三态提示条（t235）
 *
 * 与 useFileOptions 配套：挂起时什么都不画（既不冒充空态、也不提前报错）；
 * 失败时画持久错误（带后端 detail 与重试）；真空列表画去处指引 + 刷新。
 * 成功且非空时也不画 —— 正常路径保持原样，不打扰已有界面。
 */
import { Alert, Button, Space } from 'antd'
import type { CSSProperties, ReactNode } from 'react'

export interface FileOptionsStatusProps {
  loading: boolean
  error: string | null
  empty: boolean
  onReload: () => void
  /** 空列表时的去处指引，按页面场景定制 */
  emptyText?: ReactNode
  style?: CSSProperties
}

export default function FileOptionsStatus({
  loading,
  error,
  empty,
  onReload,
  emptyText,
  style,
}: FileOptionsStatusProps) {
  if (loading) return null
  if (error) {
    return (
      <Alert
        type="error"
        showIcon
        style={{ marginBottom: 12, ...style }}
        title="加载文件列表失败"
        description={
          <Space wrap>
            <span>{error}</span>
            <Button size="small" onClick={onReload}>
              重试
            </Button>
          </Space>
        }
      />
    )
  }
  if (empty) {
    return (
      <Alert
        type="info"
        showIcon
        style={{ marginBottom: 12, ...style }}
        title={emptyText ?? '还没有数据集：先到「数据管理」上传，再回来这里选择'}
        description={
          <Button size="small" onClick={onReload}>
            刷新列表
          </Button>
        }
      />
    )
  }
  return null
}
