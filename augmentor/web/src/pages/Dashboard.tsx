// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { Alert, Button, Card, Col, Row, Space, Statistic, Tag } from 'antd'
import AugmentForm from '../components/AugmentForm'
import ResultError from '../components/ResultError'
import VersionTimeline from '../components/VersionTimeline'
import { useAsyncResource } from '../hooks/useAsyncResource'
import { getConfig, getModels, getServiceStatus, getVersions, healthCheck } from '../services/api'
import type { VersionInfo } from '../types/api'

/**
 * 把 `/api/status` 的 model_state 分类翻译成可执行的排查指引。
 *
 * 没有模型后端时后端仍接受增强任务（异步任务逐条记失败），所以这里必须
 * 把「为什么不可用、下一步去哪改」直接说清楚，而不是只报一个布尔值。
 */
function modelUnavailableHint(modelState: string | null): string {
  switch (modelState) {
    case 'unconfigured':
      return '默认模型未配置可用的后端（通常是缺少 API Key）。请在 config.yaml 的 models 段配置密钥，或设置对应环境变量（如 BAIDU_API_KEY / OPENAI_API_KEY），也可以启用本地 Ollama，然后重启服务。'
    case 'unreachable':
      return '模型后端不可达：请检查模型服务地址、网络连接或本地 Ollama 是否已启动，然后重启服务。'
    case 'timeout':
      return '模型后端请求超时：请检查模型服务是否过载或网络是否稳定，然后重启服务。'
    default:
      return '当前没有可用的模型后端：请到「配置管理」检查模型配置，保存后重启服务。'
  }
}

/**
 * 平台仪表盘
 *
 * 汇总健康状态、模型配置、版本历史与快速增强入口，
 * 对应需求 R20 中的「平台管理和监控」视图。
 *
 * 四个汇总源各自走结果信封（t241）：挂起时卡片是骨架、首载失败时卡内是错误面 + 重试，
 * 只有成功拿到数据才显示读数（数组真空才是 0 / 暂无）；刷新失败保留旧读数并明标
 * 「显示的是上次读数」。错误面就是唯一反馈面（不再叠加 toast）。
 */
export default function Dashboard() {
  const health = useAsyncResource(healthCheck, {
    failText: '服务健康检查失败',
  })
  const config = useAsyncResource(getConfig, {
    failText: '加载配置失败',
  })
  const models = useAsyncResource(getModels, {
    failText: '加载模型列表失败',
  })
  const versions = useAsyncResource(getVersions, {
    failText: '加载版本列表失败',
  })
  const serviceStatus = useAsyncResource(getServiceStatus, {
    failText: '加载服务状态失败',
  })
  const versionList: VersionInfo[] | null = versions.data ? versions.data.versions || [] : null
  // 列表按 created_at 倒序，回滚只改 current 指针、不改 created_at ⇒
  // current 会落在中间/末尾，首项只是「最新创建」。认后端 current 字段；
  // 字段缺失的过渡期才回退旧口径（首项），与 Versions.tsx 的取值口径对齐。
  const currentVersion = versionList
    ? versionList.some((v) => v.current !== undefined)
      ? (versionList.find((v) => v.current)?.version_id ?? null)
      : versionList.length
        ? versionList[0].version_id
        : null
    : null
  const modelNames = models.data?.models || []
  const modelAvailable = serviceStatus.data?.model_available
  const modelState = serviceStatus.data?.model_state ?? null
  const modelDefault =
    serviceStatus.data?.model_default || config.data?.default_model || models.data?.default || '-'

  return (
    <div>
      {serviceStatus.error ? (
        <ResultError
          title="加载服务状态失败"
          detail={serviceStatus.error}
          staleAt={serviceStatus.lastOkAt}
          onRetry={serviceStatus.run}
          className="pct-aug-mb4"
        />
      ) : null}
      {modelAvailable === false ? (
        <Alert
          type="warning"
          showIcon
          className="pct-aug-mb4"
          title={`模型后端不可用：默认模型 ${modelDefault} 当前无法调用`}
          description={modelUnavailableHint(modelState)}
          action={
            <Button size="small" href={`${import.meta.env.BASE_URL}settings`}>
              前往配置管理
            </Button>
          }
        />
      ) : null}
      <Row gutter={16} className="pct-aug-mb4">
        <Col span={6}>
          <Card
            loading={health.loading && !health.data}
            className="pct-spotlight pct-reveal pct-glow-border"
          >
            {health.data ? (
              <>
                <Statistic
                  title="服务状态"
                  value={health.data.status === 'ok' ? '正常' : '异常'}
                  styles={{
                    content: {
                      color:
                        health.data.status === 'ok' ? 'var(--pct-success)' : 'var(--pct-danger)',
                    },
                  }}
                />
                <div className="pct-aug-ctertiary-fsxs">版本 {health.data.version || '-'}</div>
                {health.error ? (
                  <ResultError
                    title="服务健康检查失败"
                    detail={health.error}
                    staleAt={health.lastOkAt}
                    onRetry={health.run}
                    className="pct-aug-mt2"
                  />
                ) : null}
              </>
            ) : health.error ? (
              <ResultError title="服务健康检查失败" detail={health.error} onRetry={health.run} />
            ) : null}
          </Card>
        </Col>
        <Col span={6}>
          <Card
            loading={config.loading && !config.data}
            className="pct-spotlight pct-reveal pct-glow-border"
          >
            {config.data ? (
              <>
                <Statistic title="默认模型" value={config.data.default_model || '-'} />
                <div className="pct-aug-ctertiary-fsxs">
                  质量阈值 {config.data.quality?.threshold ?? '-'}
                </div>
                {config.error ? (
                  <ResultError
                    title="加载配置失败"
                    detail={config.error}
                    staleAt={config.lastOkAt}
                    onRetry={config.run}
                    className="pct-aug-mt2"
                  />
                ) : null}
              </>
            ) : config.error ? (
              <ResultError title="加载配置失败" detail={config.error} onRetry={config.run} />
            ) : null}
          </Card>
        </Col>
        <Col span={6}>
          <Card
            loading={models.loading && !models.data}
            className="pct-spotlight pct-reveal pct-glow-border"
          >
            {models.data ? (
              <>
                <Statistic title="已配置模型数" value={modelNames.length} />
                <div className="pct-aug-ctertiary-fsxs">
                  去重阈值 {config.data?.dedup?.threshold ?? '-'}
                </div>
                {models.error ? (
                  <ResultError
                    title="加载模型列表失败"
                    detail={models.error}
                    staleAt={models.lastOkAt}
                    onRetry={models.run}
                    className="pct-aug-mt2"
                  />
                ) : null}
              </>
            ) : models.error ? (
              <ResultError title="加载模型列表失败" detail={models.error} onRetry={models.run} />
            ) : null}
          </Card>
        </Col>
        <Col span={6}>
          <Card
            loading={versions.loading && !versions.data}
            className="pct-spotlight pct-reveal pct-glow-border"
          >
            {versionList ? (
              <>
                <Statistic title="版本快照数" value={versionList.length} />
                <div className="pct-aug-ctertiary-fsxs">
                  并发线程 {config.data?.augmentation?.num_threads ?? '-'}
                </div>
                {versions.error ? (
                  <ResultError
                    title="加载版本列表失败"
                    detail={versions.error}
                    staleAt={versions.lastOkAt}
                    onRetry={versions.run}
                    className="pct-aug-mt2"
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
          <AugmentForm modelAvailable={modelAvailable} />
          <Card
            title="已配置模型"
            className="pct-aug-mt4 pct-reveal"
            loading={models.loading && !models.data}
            extra={
              <Button size="small" aria-label="刷新模型列表" onClick={() => void models.run()}>
                刷新
              </Button>
            }
          >
            {models.data ? (
              <>
                {/* t315：与统计卡同一套 A 模式口径 —— 刷新失败保留旧标签、标明是上次读数、可重试 */}
                {models.error ? (
                  <ResultError
                    title="加载模型列表失败"
                    detail={models.error}
                    staleAt={models.lastOkAt}
                    onRetry={models.run}
                    className="pct-aug-mb3"
                  />
                ) : null}
                {modelNames.length ? (
                  <Space wrap>
                    {modelNames.map((name: string) => (
                      <Tag key={name} color={name === models.data?.default ? 'green' : 'blue'}>
                        {name}
                      </Tag>
                    ))}
                  </Space>
                ) : (
                  <span className="pct-aug-ctertiary">暂无已配置模型</span>
                )}
              </>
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
                  className="pct-aug-mb3"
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
            <Card className="pct-reveal" title="版本历史" loading={versions.loading}>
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
