// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { useState } from 'react'
import { Card, Timeline, Tag, Empty, Button, message, Popconfirm } from 'antd'
import { apiErrorDetail, rollbackVersion } from '../services/api'
import type { VersionInfo } from '../types/api'

interface VersionTimelineProps {
  /** 版本列表 */
  versions: VersionInfo[]
  /** 回滚成功后的回调 */
  onRollback?: () => void
  /** 当前版本 ID */
  currentVersion?: string | null
}

/**
 * 版本时间线
 *
 * 按时间倒序展示版本快照，并支持一键回滚。
 */
export default function VersionTimeline({
  versions,
  onRollback,
  currentVersion,
}: VersionTimelineProps) {
  // 正在回滚的版本 id：驱动按钮的 loading 与禁用，防连点重复提交
  const [rollingBack, setRollingBack] = useState<string | null>(null)

  if (!versions?.length) {
    return (
      <Card title="版本历史">
        <Empty description="暂无版本记录" />
      </Card>
    )
  }

  const handleRollback = async (versionId: string) => {
    setRollingBack(versionId)
    try {
      await rollbackVersion(versionId)
      message.success(`已回滚到 ${versionId}`)
      onRollback?.()
    } catch (err) {
      message.error(apiErrorDetail(err, '回滚失败'))
    } finally {
      setRollingBack(null)
    }
  }

  return (
    <Card title="版本历史">
      <Timeline
        // antd v6：mode 的 left/right 已弃用，改 start/end（left ≡ start）；items 的
        // children 已弃用，改用 content。语义不变，只是属性改名。
        mode="start"
        items={versions.map((version) => ({
          color: version.version_id === currentVersion ? 'green' : 'blue',
          content: (
            <div>
              <div style={{ fontWeight: 500 }}>
                {version.label}
                {version.version_id === currentVersion && (
                  <Tag color="green" style={{ marginLeft: 8 }}>
                    当前
                  </Tag>
                )}
              </div>
              <div style={{ color: '#888', fontSize: 12 }}>
                {version.created_at} · {version.item_count} 条
              </div>
              {version.description && <div style={{ fontSize: 12 }}>{version.description}</div>}
              {version.version_id !== currentVersion && (
                <Popconfirm
                  title={`回滚到 ${version.version_id}？`}
                  description="回滚会用该版本覆盖当前数据，不可撤销。"
                  okText="回滚"
                  cancelText="取消"
                  onConfirm={() => handleRollback(version.version_id)}
                >
                  <Button
                    size="small"
                    type="link"
                    style={{ paddingLeft: 0 }}
                    loading={rollingBack === version.version_id}
                    disabled={rollingBack !== null && rollingBack !== version.version_id}
                  >
                    回滚到此版本
                  </Button>
                </Popconfirm>
              )}
            </div>
          ),
        }))}
      />
    </Card>
  )
}
