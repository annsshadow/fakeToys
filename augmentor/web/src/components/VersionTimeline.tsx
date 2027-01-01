// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { useRef, useState } from 'react'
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
  // 正在回滚的行键集合：ref 权威 + state 渲染派生。
  // 以「行:动作」为键记账，交叉回滚时先回的一只只删自己那格，不清掉另一行的 loading。
  const busyRef = useRef<Set<string>>(new Set())
  const [busyActions, setBusyActions] = useState<ReadonlySet<string>>(new Set())
  const syncBusy = () => setBusyActions(new Set(busyRef.current))
  const rollbackKey = (versionId: string) => `${versionId}:rollback`

  if (!versions?.length) {
    return (
      <Card className="pct-reveal" title="版本历史">
        <Empty description="暂无版本记录" />
      </Card>
    )
  }

  const handleRollback = async (versionId: string) => {
    const key = rollbackKey(versionId)
    if (busyRef.current.has(key)) return
    busyRef.current.add(key)
    syncBusy()
    try {
      await rollbackVersion(versionId)
      message.success(`已回滚到 ${versionId}`)
      onRollback?.()
    } catch (err) {
      message.error(apiErrorDetail(err, '回滚失败'))
    } finally {
      busyRef.current.delete(key)
      syncBusy()
    }
  }

  return (
    <Card className="pct-reveal" title="版本历史">
      <Timeline
        // antd v6：mode 的 left/right 已弃用，改 start/end（left ≡ start）；items 的
        // children 已弃用，改用 content。语义不变，只是属性改名。
        mode="start"
        items={versions.map((version) => ({
          color: version.version_id === currentVersion ? 'green' : 'blue',
          content: (
            <div>
              <div className="pct-aug-fw500">
                {version.label}
                {version.version_id === currentVersion && (
                  <Tag color="green" className="pct-aug-ml8">
                    当前
                  </Tag>
                )}
              </div>
              <div className="pct-aug-ctertiary-fsxs">
                {version.created_at} · {version.item_count} 条
              </div>
              {version.description && <div className="pct-aug-fsxs">{version.description}</div>}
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
                    className="pct-aug-pl0"
                    loading={busyActions.has(rollbackKey(version.version_id))}
                    disabled={
                      busyActions.size > 0 && !busyActions.has(rollbackKey(version.version_id))
                    }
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
