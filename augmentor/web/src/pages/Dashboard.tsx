// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { Card, Col, Row, Space, Statistic, Tag, message } from 'antd'
import AugmentForm from '../components/AugmentForm'
import ResultError from '../components/ResultError'
import VersionTimeline from '../components/VersionTimeline'
import { useAsyncResource } from '../hooks/useAsyncResource'
import { getConfig, getModels, getVersions, healthCheck } from '../services/api'
import type { VersionInfo } from '../types/api'

/**
 * 平台仪表盘
 *
 * 汇总健康状态、模型配置、版本历史与快速增强入口，
 * 对应需求 R20 中的「平台管理和监控」视图。
 *
 * 四个汇总源各自走结果信封（t241）：挂起时卡片是骨架、首载失败时卡内是错误面 + 重试，
 * 只有成功拿到数据才显示读数（数组真空才是 0 / 暂无）；刷新失败保留旧读数并明标
 * 「显示的是上次读数」。toast 保留为补充提示，不是唯一反馈面。
 */
export default function Dashboard() {
  const health = useAsyncResource(healthCheck, {
    failText: '服务健康检查失败',
    onError: (detail) => message.error(detail),
  })
  const config = useAsyncResource(getConfig, {
    failText: '加载配置失败',
    onError: (detail) => message.error(detail),
  })
  const models = useAsyncResource(getModels, {
    failText: '加载模型列表失败',
    onError: (detail) => message.error(detail),
  })
  const versions = useAsyncResource(getVersions, {
    failText: '加载版本列表失败',
    onError: (detail) => message.error(detail),
  })

  const versionList: VersionInfo[] | null = versions.data ? versions.data.versions || [] : null
  // 列表按 created_at 倒序，回滚只改 current 指针、不改 created_at ⇒
  // current 会落在中间/末尾，首项只是「最新创建」。认后端 current 字段；
  // 字段缺失的过渡期才回退旧口径（首项），与 Versions.tsx 的取值口径对齐。
  const currentVersion = versionList
    ? versionList.some((v) => v.current !== undefined)
      ? versionList.find((v) => v.current)?.version_id ?? null
      : versionList.length
        ? versionList[0].version_id
        : null
    : null
  const modelNames = models.data?.models || []

  return (
    <div>
      <Row gutter={16} style={{ marginBottom: 16 }}>
        <Col span={6}>
          <Card loading={health.loading && !health.data}>
            {health.data ? (
              <>
                <Statistic
                  title="服务状态"
                  value={health.data.status === 'ok' ? '正常' : '异常'}
                  styles={{
                    content: {
                      color: health.data.status === 'ok' ? '#3f8600' : '#cf1322',
                    },
                  }}
                />
                <div style={{ color: '#888', fontSize: 12 }}>
                  版本 {health.data.version || '-'}
                </div>
                {health.error ? (
                  <ResultError
                    title="服务健康检查失败"
                    detail={health.error}
                    staleAt={health.lastOkAt}
                    onRetry={health.run}
                    style={{ marginTop: 8 }}
                  />
                ) : null}
              </>
            ) : health.error ? (
              <ResultError
                title="服务健康检查失败"
                detail={health.error}
                onRetry={health.run}
              />
            ) : null}
          </Card>
        </Col>
        <Col span={6}>
          <Card loading={config.loading && !config.data}>
            {config.data ? (
              <>
                <Statistic title="默认模型" value={config.data.default_model || '-'} />
                <div style={{ color: '#888', fontSize: 12 }}>
                  质量阈值 {config.data.quality?.threshold ?? '-'}
                </div>
                {config.error ? (
                  <ResultError
                    title="加载配置失败"
                    detail={config.error}
                    staleAt={config.lastOkAt}
                    onRetry={config.run}
                    style={{ marginTop: 8 }}
                  />
                ) : null}
              </>
            ) : config.error ? (
              <ResultError title="加载配置失败" detail={config.error} onRetry={config.run} />
            ) : null}
          </Card>
        </Col>
        <Col span={6}>
          <Card loading={models.loading && !models.data}>
            {models.data ? (
              <>
                <Statistic title="可用模型数" value={modelNames.length} />
                <div style={{ color: '#888', fontSize: 12 }}>
                  去重阈值 {config.data?.dedup?.threshold ?? '-'}
                </div>
                {models.error ? (
                  <ResultError
                    title="加载模型列表失败"
                    detail={models.error}
                    staleAt={models.lastOkAt}
                    onRetry={models.run}
                    style={{ marginTop: 8 }}
                  />
                ) : null}
              </>
            ) : models.error ? (
              <ResultError title="加载模型列表失败" detail={models.error} onRetry={models.run} />
            ) : null}
          </Card>
        </Col>
        <Col span={6}>
          <Card loading={versions.loading && !versions.data}>
            {versionList ? (
              <>
                <Statistic title="版本快照数" value={versionList.length} />
                <div style={{ color: '#888', fontSize: 12 }}>
                  并发线程 {config.data?.augmentation?.num_threads ?? '-'}
                </div>
                {versions.error ? (
                  <ResultError
                    title="加载版本列表失败"
                    detail={versions.error}
                    staleAt={versions.lastOkAt}
                    onRetry={versions.run}
                    style={{ marginTop: 8 }}
                  />
                ) : null}
              </>
            ) : versions.error ? (
              <ResultError
                title="加载版本列表失败"
                detail={versions.error}
                onRetry={versions.run}
              />
            ) : null}
          </Card>
        </Col>
      </Row>

      <Row gutter={16}>
        <Col span={14}>
          <AugmentForm />
          <Card
            title="可用模型"
            style={{ marginTop: 16 }}
            loading={models.loading && !models.data}
          >
            {models.data ? (
              modelNames.length ? (
                <Space wrap>
                  {modelNames.map((name: string) => (
                    <Tag key={name} color={name === models.data?.default ? 'green' : 'blue'}>
                      {name}
                    </Tag>
                  ))}
                </Space>
              ) : (
                <span style={{ color: '#888' }}>暂无可用模型</span>
              )
            ) : models.error ? (
              <ResultError title="加载模型列表失败" detail={models.error} onRetry={models.run} />
            ) : null}
          </Card>
        </Col>
        <Col span={10}>
          {versionList ? (
            <>
              {versions.error ? (
                <ResultError
                  title="加载版本列表失败"
                  detail={versions.error}
                  staleAt={versions.lastOkAt}
                  onRetry={versions.run}
                  style={{ marginBottom: 12 }}
                />
              ) : null}
              <VersionTimeline
                versions={versionList}
                currentVersion={currentVersion}
                onRollback={() => {
                  void versions.run()
                }}
              />
            </>
          ) : (
            <Card title="版本历史" loading={versions.loading}>
              {versions.error ? (
                <ResultError
                  title="加载版本列表失败"
                  detail={versions.error}
                  onRetry={versions.run}
                />
              ) : null}
            </Card>
          )}
        </Col>
      </Row>
    </div>
  )
}
