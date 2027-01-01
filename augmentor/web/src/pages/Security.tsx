// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { useCallback, useEffect, useRef, useState } from 'react'
import {
  Alert,
  Button,
  Card,
  Checkbox,
  Col,
  InputNumber,
  Row,
  Select,
  Space,
  Statistic,
  Table,
  Tabs,
  Tag,
} from 'antd'
import DataList from '../components/DataList'
import {
  apiErrorDetail,
  auditDataset,
  checkLeakage,
  getPiiPatterns,
  sanitizeData,
} from '../services/api'
import type {
  AuditResponse,
  LeakageResponse,
  PiiPatternsResponse,
  SanitizeResponse,
} from '../types/api'
import { useFileOptions } from '../hooks/useFileOptions'
import FileOptionsStatus from '../components/FileOptionsStatus'
import ResultError from '../components/ResultError'

/**
 * 数据安全中心
 *
 * 聚合隐私脱敏、训练/测试集泄漏检测与数据集就绪审计三项能力。
 *
 * 与「质量中心」的分界：质量中心回答「这批数据好不好」，这里回答
 * 「这批数据能不能用」——脱敏是合规前置，泄漏检测决定评测结果是否可信，
 * 就绪审计把这两类信号合成一个 go / no-go 判定。
 */
export default function Security() {
  // t235：文件列表统一走三态取数（loading/error/空态指引 + 刷新）
  // t325：整份结果也传给 DataList，避免同一列表请求两次、提示条出现两处。
  const fileOptionsState = useFileOptions()
  const {
    names: files,
    loading: filesLoading,
    error: filesError,
    reload: reloadFiles,
  } = fileOptionsState
  const [file, setFile] = useState('')
  const [trainFile, setTrainFile] = useState('')
  const [testFile, setTestFile] = useState('')
  const [referenceFile, setReferenceFile] = useState('')
  const [fuzzyThreshold, setFuzzyThreshold] = useState(0.8)
  const [includeExtra, setIncludeExtra] = useState(false)
  const [patterns, setPatterns] = useState<PiiPatternsResponse | null>(null)
  // t326：PII 模式清单同走三态。改前失败只弹 toast；现在错误留在页面上可重试，
  // 已取到的清单不会被失败清掉（与 t235 文件列表同口径）。
  const [patternsLoading, setPatternsLoading] = useState(true)
  const [patternsError, setPatternsError] = useState<string | null>(null)
  const [sanitized, setSanitized] = useState<SanitizeResponse | null>(null)
  const [leakage, setLeakage] = useState<LeakageResponse | null>(null)
  const [audit, setAudit] = useState<AuditResponse | null>(null)
  // 三只动作按钮各用各的令牌：一个在跑时其余按钮不跟着转圈。
  // 忙态按动作分别记账：单字符串会被先完成的那只无条件清空，把另一只的 loading
  // 一起摘掉（按钮提前可点 ⇒ 可重复提交）。ref 是并发下的权威，state 只为渲染。
  const busyRef = useRef<Set<string>>(new Set())
  const [busyActions, setBusyActions] = useState<ReadonlySet<string>>(new Set())
  const syncBusy = () => setBusyActions(new Set(busyRef.current))
  // t369：动作失败不再只弹 toast：错误持久可见（带重试），旧结果保留但标「上次读数」，
  // 免得用户把上一次的成功结果当成本次失败动作的新结果。
  const [actionErrors, setActionErrors] = useState<Record<string, string>>({})
  const [actionDoneAt, setActionDoneAt] = useState<Record<string, number>>({})
  // 文件代际：换数据集就把在飞请求全部作废，避免旧任务的成功/错误回填到新文件上。
  // （t610 / t604 同族：handleFileChange 只清 sanitized/audit，没作废已发出的请求。）
  const fileGenRef = useRef(0)

  /**
   * 换数据集时清掉上一份的结论
   *
   * 脱敏统计与就绪审计都是「对某一份数据集」的结论：不清的话，切换文件后屏幕上仍
   * 挂着上一份的命中数与就绪判断，读起来像是新文件的结果（Quality / DataManagement
   * 已按同一口径修过）。
   */
  const handleFileChange = (next: string) => {
    if (next === file) return
    fileGenRef.current += 1
    setFile(next)
    setSanitized(null)
    setAudit(null)
    // 上一份数据集的失败面与完成时间随结果一起作废；泄漏检测绑定训练/测试集，不随 file 清。
    setActionErrors((prev) => {
      if (!('sanitize' in prev) && !('audit' in prev)) return prev
      const nextErrors = { ...prev }
      delete nextErrors.sanitize
      delete nextErrors.audit
      return nextErrors
    })
    setActionDoneAt((prev) => {
      if (!('sanitize' in prev) && !('audit' in prev)) return prev
      const nextDone = { ...prev }
      delete nextDone.sanitize
      delete nextDone.audit
      return nextDone
    })
  }

  const loadPatterns = useCallback(() => {
    setPatternsLoading(true)
    setPatternsError(null)
    getPiiPatterns()
      .then(setPatterns)
      .catch((err) => setPatternsError(apiErrorDetail(err, '加载 PII 模式清单失败')))
      .finally(() => setPatternsLoading(false))
  }, [])

  useEffect(() => {
    loadPatterns()
  }, [loadPatterns])

  /**
   * 统一的任务包装：置 loading → 分发结果 / 报错
   *
   * 泛型让 `onDone` 与 `task` 的结果类型绑在一起，否则 `onDone` 只能是
   * `(data: any) => void`，而 `src/pages` 层禁止写 `any`。
   */
  const run = async <T,>(
    task: () => Promise<T>,
    onDone: (data: T) => void,
    failText: string,
    token: string,
  ) => {
    if (busyRef.current.has(token)) return
    const generation = fileGenRef.current
    busyRef.current.add(token)
    syncBusy()
    // 重跑同一动作时先撤掉上一轮的错误面；失败面只在本次失败后重新出现。
    setActionErrors((prev) => {
      if (!(token in prev)) return prev
      const next = { ...prev }
      delete next[token]
      return next
    })
    try {
      const result = await task()
      // 过期成功丢弃：不写结果、不写完成时间，更不能覆盖新文件的数据
      if (fileGenRef.current !== generation) return
      onDone(result)
      setActionDoneAt((prev) => ({ ...prev, [token]: Date.now() }))
    } catch (err) {
      // 过期错误同样丢弃：不写错误面、不弹提示，也不能清掉新文件的结果
      if (fileGenRef.current !== generation) return
      setActionErrors((prev) => ({ ...prev, [token]: apiErrorDetail(err, failText) }))
    } finally {
      // 只摘自己那一格：先完成的那只不许清掉仍在飞的动作。
      busyRef.current.delete(token)
      syncBusy()
    }
  }

  // t369：按钮与错误面重试共用同一份动作定义，两处不会漂移。
  const runSanitize = () =>
    run(() => sanitizeData(file, undefined, includeExtra), setSanitized, 'PII 脱敏失败', 'sanitize')
  const runAudit = () =>
    run(() => auditDataset(file, referenceFile || undefined), setAudit, '就绪审计失败', 'audit')
  const runLeakage = () =>
    run(
      () => checkLeakage(trainFile, testFile, fuzzyThreshold),
      setLeakage,
      '泄漏检测失败',
      'leakage',
    )

  const fileOptions = files.map((name) => ({ label: name, value: name }))

  const matchRows = Object.entries(sanitized?.report.matches || {}).map(([pattern, count]) => ({
    pattern,
    count,
  }))

  const sanitizedPreview = (sanitized?.items || []).slice(0, 5)

  const auditFindings = (audit?.findings || []).map((finding) => ({ finding }))

  return (
    <div>
      <DataList
        value={file}
        onChange={handleFileChange}
        previewSize={3}
        fileOptions={fileOptionsState}
      />
      {/* t235：文件列表的三态提示（三个 Select 共用这一份取数） */}
      <FileOptionsStatus
        loading={filesLoading}
        error={filesError}
        empty={files.length === 0}
        onReload={reloadFiles}
        emptyText="还没有数据集：先到「数据管理」上传，再回来做脱敏 / 泄漏检测 / 审计"
      />

      <Card className="pct-aug-mb4 pct-reveal pct-glow-border">
        <Space wrap>
          <span>泄漏模糊阈值</span>
          <InputNumber
            min={0}
            max={1}
            step={0.05}
            aria-label="泄漏模糊阈值"
            value={fuzzyThreshold}
            onChange={(value) => setFuzzyThreshold(Number(value ?? 0.8))}
          />
          <Checkbox
            checked={includeExtra}
            onChange={(event) => setIncludeExtra(event.target.checked)}
          >
            启用增强脱敏模式（误伤率更高）
          </Checkbox>
        </Space>
        <div className="pct-aug-mt3">
          <Space wrap>
            <Button
              type="primary"
              loading={busyActions.has('sanitize')}
              disabled={!file}
              onClick={() => void runSanitize()}
            >
              隐私脱敏
            </Button>
            <Button
              loading={busyActions.has('audit')}
              disabled={!file}
              onClick={() => void runAudit()}
            >
              就绪审计
            </Button>
          </Space>
          {!file && <div className="pct-aug-mt2">先在顶部选择数据集，脱敏 / 审计按钮才可用。</div>}
        </div>
      </Card>

      <Tabs
        items={[
          {
            key: 'privacy',
            label: '隐私脱敏',
            children: (
              <>
                <Card
                  title="可用的 PII 模式"
                  className="pct-aug-mb4 pct-reveal pct-glow-border"
                  extra={
                    <Space>
                      <Tag color="blue">
                        默认 {patterns?.default.length ?? 0} 项 · 增强 {patterns?.extra.length ?? 0}{' '}
                        项
                      </Tag>
                      <Button size="small" onClick={loadPatterns} disabled={patternsLoading}>
                        刷新
                      </Button>
                    </Space>
                  }
                >
                  {/* t326：清单取数失败/为空不再只有 toast，错误面带 detail 与重试，旧清单保留 */}
                  {patternsError ? (
                    <Alert
                      type="error"
                      showIcon
                      className="pct-aug-mb3"
                      title="PII 模式清单加载失败"
                      description={
                        <Space wrap>
                          {patternsError}
                          {patterns && <span>（下方标签仍为上次成功读数）</span>}
                          <Button size="small" onClick={loadPatterns}>
                            重试
                          </Button>
                        </Space>
                      }
                    />
                  ) : !patternsLoading && patterns === null ? (
                    <Alert
                      type="info"
                      showIcon
                      className="pct-aug-mb3"
                      title="后端未返回 PII 模式清单"
                      description={
                        <Button size="small" onClick={loadPatterns}>
                          重试
                        </Button>
                      }
                    />
                  ) : !patternsLoading &&
                    patterns &&
                    patterns.default.length + patterns.extra.length === 0 ? (
                    <Alert
                      type="info"
                      showIcon
                      className="pct-aug-mb3"
                      title="当前没有可用的 PII 模式"
                    />
                  ) : null}
                  <Space wrap>
                    {(patterns?.default || []).map((name) => (
                      <Tag key={name} color="geekblue">
                        {name}
                      </Tag>
                    ))}
                  </Space>
                  <div className="pct-aug-mt3">
                    <span className="pct-aug-mr2">增强模式：</span>
                    <Space wrap>
                      {(patterns?.extra || []).map((name) => (
                        <Tag key={name} color="orange">
                          {name}
                        </Tag>
                      ))}
                    </Space>
                  </div>
                </Card>

                {actionErrors.sanitize && (
                  <ResultError
                    title="PII 脱敏失败"
                    detail={actionErrors.sanitize}
                    onRetry={runSanitize}
                    staleAt={sanitized ? actionDoneAt.sanitize : null}
                    className="pct-aug-mb4"
                  />
                )}
                {sanitized ? (
                  <>
                    <Row gutter={16} className="pct-aug-mb4">
                      <Col span={8}>
                        <Card className="pct-reveal">
                          <Statistic title="样本总数" value={sanitized.report.total_items} />
                        </Card>
                      </Col>
                      <Col span={8}>
                        <Card className="pct-reveal">
                          <Statistic title="命中样本" value={sanitized.report.touched_items} />
                        </Card>
                      </Col>
                      <Col span={8}>
                        <Card className="pct-reveal">
                          <Statistic title="命中次数" value={sanitized.report.total_matches} />
                        </Card>
                      </Col>
                    </Row>
                    <Row gutter={16}>
                      <Col span={12}>
                        <Card className="pct-reveal" title="按模式统计">
                          <Table
                            className="pct-reveal"
                            size="small"
                            rowKey="pattern"
                            pagination={false}
                            columns={[
                              { title: '模式', dataIndex: 'pattern' },
                              { title: '命中次数', dataIndex: 'count', width: 100 },
                            ]}
                            dataSource={matchRows}
                          />
                        </Card>
                      </Col>
                      <Col span={12}>
                        <Card className="pct-reveal" title="脱敏结果预览（前 5 条）">
                          <Table
                            className="pct-reveal"
                            size="small"
                            // 脱敏预览是数据条目（instruction/output），无 id 且内容可重复 ⇒ 保留下标。
                            rowKey={(_, index) => String(index)}
                            pagination={false}
                            columns={[
                              { title: '问题', dataIndex: 'instruction', ellipsis: true },
                              { title: '回答', dataIndex: 'output', ellipsis: true },
                            ]}
                            dataSource={sanitizedPreview}
                          />
                        </Card>
                      </Col>
                    </Row>
                  </>
                ) : (
                  <Card className="pct-reveal">
                    选择数据集后点击「隐私脱敏」，查看命中明细与脱敏后的数据
                  </Card>
                )}
              </>
            ),
          },
          {
            key: 'leakage',
            label: '泄漏检测',
            children: (
              <>
                <Card className="pct-aug-mb4 pct-reveal">
                  <Space wrap>
                    <span>训练集</span>
                    <Select
                      className="pct-aug-w260"
                      value={trainFile || undefined}
                      onChange={setTrainFile}
                      placeholder="请选择训练集"
                      loading={filesLoading}
                      options={fileOptions}
                    />
                    <span>测试集</span>
                    <Select
                      className="pct-aug-w260"
                      value={testFile || undefined}
                      onChange={setTestFile}
                      placeholder="请选择测试集"
                      loading={filesLoading}
                      options={fileOptions}
                    />
                    <Button
                      type="primary"
                      loading={busyActions.has('leakage')}
                      disabled={!trainFile || !testFile}
                      onClick={() => void runLeakage()}
                    >
                      检测泄漏
                    </Button>
                  </Space>
                  {(!trainFile || !testFile) && (
                    <div className="pct-aug-mt2">
                      先选择训练集与测试集两个数据集，检测按钮才可用。
                    </div>
                  )}
                </Card>

                {actionErrors.leakage && (
                  <ResultError
                    title="泄漏检测失败"
                    detail={actionErrors.leakage}
                    onRetry={runLeakage}
                    staleAt={leakage ? actionDoneAt.leakage : null}
                    className="pct-aug-mb4"
                  />
                )}
                {leakage ? (
                  <>
                    <Alert
                      type={leakage.is_clean ? 'success' : 'warning'}
                      showIcon
                      className="pct-aug-mb4"
                      title={
                        leakage.is_clean
                          ? '未检出泄漏，训练集与测试集互不重叠'
                          : `检出 ${leakage.total_leaks} 处泄漏，评测结果可能被高估`
                      }
                    />
                    <Row gutter={16} className="pct-aug-mb4">
                      <Col span={4}>
                        <Card className="pct-reveal">
                          <Statistic title="训练集" value={leakage.train_size} />
                        </Card>
                      </Col>
                      <Col span={4}>
                        <Card className="pct-reveal">
                          <Statistic title="测试集" value={leakage.test_size} />
                        </Card>
                      </Col>
                      <Col span={4}>
                        <Card className="pct-reveal">
                          <Statistic title="完全重复" value={leakage.exact_leaks} />
                        </Card>
                      </Col>
                      <Col span={4}>
                        <Card className="pct-reveal">
                          <Statistic title="模糊重复" value={leakage.fuzzy_leaks} />
                        </Card>
                      </Col>
                      <Col span={4}>
                        <Card className="pct-reveal">
                          <Statistic title="泄漏总数" value={leakage.total_leaks} />
                        </Card>
                      </Col>
                      <Col span={4}>
                        <Card className="pct-reveal">
                          <Statistic
                            title="泄漏率"
                            value={(leakage.leak_rate * 100).toFixed(2)}
                            suffix="%"
                          />
                        </Card>
                      </Col>
                    </Row>
                    <Card
                      className="pct-reveal"
                      title={`泄漏样本（${leakage.leaked_examples.length} 条）`}
                    >
                      {/*
                        `leaked_examples` 的键随检测配置（fields / 命中类型）而变，
                        不在类型层建模，因此这里直接渲染 JSON —— 比发明一套
                        可能不存在的列名更诚实。
                      */}
                      <pre className="pct-aug-maxh320-ovauto-m0">
                        {JSON.stringify(leakage.leaked_examples, null, 2)}
                      </pre>
                    </Card>
                  </>
                ) : (
                  <Card className="pct-reveal">选择训练集与测试集后点击「检测泄漏」</Card>
                )}
              </>
            ),
          },
          {
            key: 'audit',
            label: '就绪审计',
            children: (
              <>
                <Card className="pct-aug-mb4 pct-reveal">
                  <Space wrap>
                    <span>参照集（可选）</span>
                    <Select
                      className="pct-aug-w260"
                      value={referenceFile || undefined}
                      onChange={setReferenceFile}
                      placeholder="不选则不对比参照集"
                      allowClear
                      loading={filesLoading}
                      options={fileOptions}
                    />
                    <span className="pct-aug-ctertiary">当前数据集：{file || '未选择'}</span>
                  </Space>
                </Card>

                {actionErrors.audit && (
                  <ResultError
                    title="就绪审计失败"
                    detail={actionErrors.audit}
                    onRetry={runAudit}
                    staleAt={audit ? actionDoneAt.audit : null}
                    className="pct-aug-mb4"
                  />
                )}
                {audit ? (
                  <>
                    <Alert
                      type={audit.ready ? 'success' : 'warning'}
                      showIcon
                      className="pct-aug-mb4"
                      title={audit.ready ? '数据集已就绪' : '数据集尚未就绪，请先处理下列问题'}
                    />
                    <Row gutter={16} className="pct-aug-mb4">
                      <Col span={4}>
                        <Card className="pct-reveal">
                          <Statistic title="样本总数" value={audit.total_items} />
                        </Card>
                      </Col>
                      <Col span={4}>
                        <Card className="pct-reveal">
                          <Statistic title="PII 命中" value={audit.pii_matches} />
                        </Card>
                      </Col>
                      <Col span={4}>
                        <Card className="pct-reveal">
                          <Statistic
                            title="重复率"
                            value={(audit.duplicate_rate * 100).toFixed(2)}
                            suffix="%"
                          />
                        </Card>
                      </Col>
                      <Col span={4}>
                        <Card className="pct-reveal">
                          <Statistic
                            title="空字段率"
                            value={(audit.empty_field_rate * 100).toFixed(2)}
                            suffix="%"
                          />
                        </Card>
                      </Col>
                      <Col span={4}>
                        <Card className="pct-reveal">
                          <Statistic title="泄漏数" value={audit.leak_count} />
                        </Card>
                      </Col>
                      <Col span={4}>
                        <Card className="pct-reveal">
                          <Statistic
                            title="泄漏率"
                            value={(audit.leak_rate * 100).toFixed(2)}
                            suffix="%"
                          />
                        </Card>
                      </Col>
                    </Row>
                    <Card className="pct-reveal" title={`审计发现（${auditFindings.length} 条）`}>
                      {auditFindings.length > 0 ? (
                        <Table
                          className="pct-reveal"
                          size="small"
                          rowKey="finding"
                          pagination={false}
                          columns={[{ title: '发现', dataIndex: 'finding' }]}
                          dataSource={auditFindings}
                        />
                      ) : (
                        <Alert type="success" showIcon title="未发现问题" />
                      )}
                    </Card>
                  </>
                ) : (
                  <Card className="pct-reveal">
                    点击「就绪审计」把脱敏、重复、空字段与泄漏信号合成一个判定
                  </Card>
                )}
              </>
            ),
          },
        ]}
      />
    </div>
  )
}
