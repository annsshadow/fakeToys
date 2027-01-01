// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { useState, useEffect } from 'react'
import {
  Alert,
  Button,
  Card,
  Col,
  Form,
  Input,
  InputNumber,
  Row,
  Select,
  Space,
  Statistic,
  Switch,
  Tag,
  message,
} from 'antd'
import { SaveOutlined } from '@ant-design/icons'
import {
  apiErrorDetail,
  autoConfigRecommend,
  getApiKey,
  getConfig,
  getModels,
  setApiKey,
  updateConfig,
  validateConfigFile,
} from '../services/api'
import type {
  AppConfig,
  AutoConfigResponse,
  ConfigValidationResponse,
  UpdateConfigResponse,
} from '../types/api'
import { useFileOptions } from '../hooks/useFileOptions'
import FileOptionsStatus from '../components/FileOptionsStatus'
import ResultError from '../components/ResultError'

/**
 * 本页**做了输入控件**的三节
 *
 * 剩下那些节走只读回显卡。这份名单刻意写成「有表单的」而不是「只读的」：后端往
 * `ConfigResponse` 里加一节，那一节会自动落进回显卡而不是静默消失——反过来写就得
 * 记得回来补名单，而那正是「后端在回、前端读不到」这一族缺陷的形状。
 */
const FORM_SECTIONS = ['augmentation', 'quality', 'dedup']

export default function Settings() {
  const [config, setConfig] = useState<AppConfig | null>(null)
  const [models, setModels] = useState<string[]>([])
  const [defaultModel, setDefaultModel] = useState('')
  const [loading, setLoading] = useState(false)
  // t235：文件列表统一走三态取数（loading/error/空态指引 + 刷新）。
  // failText 沿用旧提示的整句：这里只影响推荐卡，说清「暂无法按数据推荐配置」。
  const {
    names: files,
    loading: filesLoading,
    error: filesError,
    reload: reloadFiles,
  } = useFileOptions({ failText: '文件列表加载失败，暂无法按数据推荐配置' })
  const [recommendFile, setRecommendFile] = useState('')
  const [recommendation, setRecommendation] = useState<AutoConfigResponse | null>(null)
  const [recommending, setRecommending] = useState(false)
  /**
   * 配置校验那一格：路径与结果分开记，`null` 表示「还没校验过」
   *
   * 结果不能用 `is_valid` 一个布尔收——「没查过」与「查过、合法」在页面上是两句话，
   * 而这一支**校验不通过也回 HTTP 200**，所以失败根本进不了 `catch`，只能读 body。
   */
  const [cfgPath, setCfgPath] = useState('')
  const [cfgBusy, setCfgBusy] = useState(false)
  const [cfgResult, setCfgResult] = useState<ConfigValidationResponse | null>(null)
  /**
   * 写操作鉴权那一格：输入值与「当前标签页内存里有没有 key」分开记
   *
   * `getApiKey()` 读的是模块内存态：刷新 / 换标签页后为空，输入框如实反映「还没填」。
   * `apiKeyStored` 单独一格是因为输入框是密码型、看不见内容，而「存着的那份不对」
   * 与「根本没存」在 401 的提示里是两句话（见 `apiErrorDetail` 的 401 那一支）。
   */
  const [apiKeyInput, setApiKeyInput] = useState(getApiKey)
  const [apiKeyStored, setApiKeyStored] = useState(() => Boolean(getApiKey()))
  /**
   * 上一次保存的回执原样留一份
   *
   * 不能只弹一句 toast 就丢掉：`success` 两边都是 `true`（它只表示「请求被正常处理」），
   * 落没落盘要读 `ignored_keys` 与后端那句 `message` 的主干，而这两格都是用户要能回头核对的。
   */
  const [saveResult, setSaveResult] = useState<UpdateConfigResponse | null>(null)
  /**
   * 配置首载那一格（t350）
   *
   * 失败时不能只弹一句 toast：`config` 留在 null，而表单控件是常驻的、`patch` 对
   * null 直接丢弃改动，用户会在一张「看起来能编辑」的表单上白改，点保存还会把
   * 一串 undefined 送上去，换来后端「本次请求未写入任何配置项」的第三档回执。
   * 所以失败要留一个持久错误面（带重试），并把控件与保存一起停用。
   */
  const [configError, setConfigError] = useState<string | null>(null)
  // t414：模型列表取数的持久错误面（null = 没有错误）
  const [modelsError, setModelsError] = useState<string | null>(null)
  const [configLoading, setConfigLoading] = useState(false)

  /**
   * 局部更新配置
   *
   * 两点不能省：
   * - 用**函数式更新**而不是展开闭包里的 `config`：同一屏上连着改几个字段时，
   *   后一次不会把前一次覆盖掉。
   * - `config` 还没加载完（或加载失败）时原样返回。原来直接写
   *   `setConfig({ ...config, quality: { ...config.quality, ... } })`，
   *   `config` 为 null 时会在用户第一次交互时抛 `Cannot read properties of null`。
   */
  const patch = (fn: (prev: AppConfig) => AppConfig) =>
    setConfig((prev) => (prev ? fn(prev) : prev))

  useEffect(() => {
    loadConfig()
    loadModels()
  }, [])

  const loadConfig = async () => {
    setConfigLoading(true)
    try {
      const result = await getConfig()
      setConfig(result)
      setConfigError(null)
    } catch (err) {
      const detail = apiErrorDetail(err, '加载配置失败')
      setConfigError(detail)
      message.error(apiErrorDetail(err, '加载配置失败'))
    } finally {
      setConfigLoading(false)
    }
  }

  const loadModels = async () => {
    try {
      const result = await getModels()
      setModels(result.models)
      setDefaultModel(result.default)
      setModelsError(null)
    } catch (err) {
      // t414：持久错误面代替转瞬 toast —— 下拉空着不再与「后端没有模型」不可区分，
      // 错误行上的「重试」就地重放这一支。
      setModelsError(apiErrorDetail(err, '加载模型列表失败'))
    }
  }

  const handleRecommend = async () => {
    // 没选文件就不发：`input_file` 是必填，空串到服务端只会换来一句「文件不存在」，
    // 而那句话并不说明真正的原因是我们没给用户选文件。
    if (!recommendFile) {
      message.warning('请先选择要观测的数据集')
      return
    }
    setRecommending(true)
    try {
      setRecommendation(await autoConfigRecommend(recommendFile))
    } catch (err) {
      message.error(apiErrorDetail(err, '推荐配置失败'))
    } finally {
      setRecommending(false)
    }
  }

  /**
   * 校验一份配置：**失败不走 catch**
   *
   * 这一支校验不通过也回 HTTP 200，判决只在 body 的 `is_valid` 上 ⇒ 这里不能像其余动作
   * 那样「没报错就是成了」。路径留空是**一个合法档位**（校验服务自己那份），所以不像
   * `handleRecommend` 那样先拦空值。
   */
  const handleValidateConfig = async () => {
    setCfgBusy(true)
    try {
      const result = await validateConfigFile({ path: cfgPath })
      setCfgResult(result)
      if (result.is_valid) {
        message.success('这份配置合法')
      } else {
        message.warning(
          `这份配置不合法：${result.summary.errors ?? result.errors.length} 个错误、` +
            `${result.summary.warnings ?? result.warnings.length} 个警告`,
        )
      }
    } catch (err) {
      setCfgResult(null)
      message.error(apiErrorDetail(err, '校验配置失败'))
    } finally {
      setCfgBusy(false)
    }
  }

  /**
   * 把推荐值填进**表单**，不直接保存
   *
   * 故意分两步：`auto-config` 说的是「按这份数据的观测该用哪档」，写盘要过
   * `POST /api/config`。中间留着「我看了建议、我决定不改」那一步，用户也可以只认
   * 其中一个阈值再保存。`recommended_sample_size` 不在这里落地——本表单没有对应字段，
   * 它只作为读数显示。
   */
  const applyRecommendation = () => {
    if (!recommendation) return
    patch((c) => ({
      ...c,
      quality: { ...c.quality, threshold: recommendation.quality_threshold },
      dedup: { ...c.dedup, threshold: recommendation.dedup_threshold },
    }))
    message.success('两个阈值已填进表单，确认无误后再点「保存配置」')
  }

  const handleSave = async () => {
    // 首载失败时 config 为 null：按钮已停用，这一支兜住「停用被误删/改」的回归，
    // 不再把空负载发给后端。
    if (!config) {
      message.warning('配置还没加载成功：先重试加载，再保存')
      return
    }
    setLoading(true)
    try {
      const result = await updateConfig({
        // 模型列表加载失败时 defaultModel 是空串：照发会把默认模型清空并落盘
        ...(defaultModel ? { default_model: defaultModel } : {}),
        augmentation: config.augmentation,
        quality: config.quality,
        dedup: config.dedup,
        export: config.export,
        vector: config.vector,
        rag: config.rag,
        multimodal: config.multimodal,
      })
      setSaveResult(result)
      // A323：toast 直接读后端那句 `message` —— 页面原先自己拼了第三处措辞，
      // 于是后端把 `ignored_keys` 拼进 message 的那一档（部分配置被忽略）在 toast 里
      // 必然丢失。后端三档措辞：①「配置已保存，部分配置需要重启服务生效」
      // ②同上但尾部带「（已忽略未写入的配置项：…；是否想写…？）」
      // ③「本次请求未写入任何配置项，config.yaml 保持不变」（本页不可达：恒送
      // `default_model`，那一档要空请求体才出得来）。
      // `success` 两边都是 true（它只表示「请求被正常处理」），所以 toast 用
      // `message.success` 装后端原话，不在这里自造第四处措辞。
      message.success(result.message)
    } catch (err) {
      message.error(apiErrorDetail(err, '保存配置失败'))
    } finally {
      setLoading(false)
    }
  }

  /**
   * 存 / 清 写操作鉴权用的那份 key
   *
   * 两个动作都不发请求：`setApiKey` 只写当前标签页内存，真正被校验是在**下一个**写操作
   * 请求上（拦截器把这份 key 挂到请求头，服务端 `verify_api_key` 拿它与环境变量
   * `AUGMENTOR_API_KEY` 做定长比较）。所以这里刻意**不**报「校验通过」——本层没有
   * 能力证明这份 key 是对的，说「已存进这台浏览器」才是真话；填错了要等第一次写操作
   * 才 401，那句错误会指回这张卡。
   */
  const saveApiKey = () => {
    const trimmed = apiKeyInput.trim()
    // 存 trim 后的值：判定「已存」用的也是它，否则首尾空格会让两者不一致
    setApiKey(trimmed)
    setApiKeyStored(Boolean(trimmed))
    // 空输入走的是 `removeItem`，这时候说「已存进」就是假话
    message.success(
      trimmed
        ? '已存进当前标签页内存，后续每个请求都会带上它；刷新后需重新填'
        : '输入是空的：等于清除，后续请求不再送鉴权头',
    )
  }

  const clearApiKey = () => {
    setApiKey('')
    setApiKeyInput('')
    setApiKeyStored(false)
    message.success('已清除：后续请求不再送鉴权头')
  }

  const readonlySections = config
    ? (Object.keys(config) as (keyof AppConfig)[])
        .filter((k) => k !== 'default_model' && !FORM_SECTIONS.includes(k))
        .map((k) => [k, config[k] as Record<string, unknown>] as const)
    : []

  return (
    <div>
      {configError && (
        <Alert
          type="error"
          showIcon
          className="pct-aug-mb4"
          title="配置加载失败：下面的表单暂时停用，避免改动落空"
          description={configError}
          action={
            <Button size="small" onClick={loadConfig} loading={configLoading}>
              重试加载
            </Button>
          }
        />
      )}
      <Card title="模型配置" className="pct-aug-mb4 pct-reveal pct-glow-border">
        <Form layout="vertical">
          <Form.Item label="默认模型">
            <Select
              value={defaultModel}
              onChange={setDefaultModel}
              className="pct-aug-w300"
              disabled={!config}
            >
              {models.map((model) => (
                <Select.Option key={model} value={model}>
                  {model}
                </Select.Option>
              ))}
            </Select>
          </Form.Item>
          {modelsError && (
            <ResultError title="加载模型列表失败" detail={modelsError} onRetry={loadModels} />
          )}
        </Form>
      </Card>

      <Card title="增强配置" className="pct-aug-mb4 pct-reveal">
        <Form layout="vertical">
          <Space size="large">
            <Form.Item label="每条种子生成的变体数量">
              <InputNumber
                value={config?.augmentation?.variants_per_seed}
                disabled={!config}
                min={1}
                max={20}
                onChange={(value) =>
                  patch((c) => ({
                    ...c,
                    augmentation: {
                      ...c.augmentation,
                      variants_per_seed: value ?? c.augmentation.variants_per_seed,
                    },
                  }))
                }
              />
            </Form.Item>
            <Form.Item label="并发线程数">
              <InputNumber
                value={config?.augmentation?.num_threads}
                disabled={!config}
                min={1}
                max={100}
                onChange={(value) =>
                  patch((c) => ({
                    ...c,
                    augmentation: {
                      ...c.augmentation,
                      num_threads: value ?? c.augmentation.num_threads,
                    },
                  }))
                }
              />
            </Form.Item>
          </Space>
        </Form>
      </Card>

      <Card title="质量检查" className="pct-aug-mb4 pct-reveal">
        <Form layout="vertical">
          <Space size="large">
            <Form.Item label="启用质量检查">
              <Switch
                checked={config?.quality?.enabled}
                disabled={!config}
                onChange={(checked) =>
                  patch((c) => ({ ...c, quality: { ...c.quality, enabled: checked } }))
                }
              />
            </Form.Item>
            <Form.Item label="质量阈值">
              <InputNumber
                value={config?.quality?.threshold}
                disabled={!config}
                min={0}
                max={1}
                step={0.1}
                onChange={(value) =>
                  patch((c) => ({
                    ...c,
                    quality: { ...c.quality, threshold: value ?? c.quality.threshold },
                  }))
                }
              />
            </Form.Item>
          </Space>
        </Form>
      </Card>

      <Card title="智能去重" className="pct-aug-mb4 pct-reveal">
        <Form layout="vertical">
          <Space size="large">
            <Form.Item label="启用去重">
              <Switch
                checked={config?.dedup?.enabled}
                disabled={!config}
                onChange={(checked) =>
                  patch((c) => ({ ...c, dedup: { ...c.dedup, enabled: checked } }))
                }
              />
            </Form.Item>
            <Form.Item label="相似度阈值">
              <InputNumber
                value={config?.dedup?.threshold}
                disabled={!config}
                min={0}
                max={1}
                step={0.1}
                onChange={(value) =>
                  patch((c) => ({
                    ...c,
                    dedup: { ...c.dedup, threshold: value ?? c.dedup.threshold },
                  }))
                }
              />
            </Form.Item>
          </Space>
        </Form>
      </Card>

      <Card title="其余节的生效值（本页只读）" className="pct-aug-mb4 pct-reveal">
        <Alert
          type="info"
          showIcon
          className="pct-aug-mb3"
          title="这些键本页只能看、不能改"
          description={
            'export / vector / rag / multimodal 四节在 POST /api/config 的写入清单里，但本页没给它们做输入控件；保存只回送 GET 原值，改动请编辑 config.yaml 并重启。versioning / visualization 两节根本不在写入清单里，发送会落进 ignored_keys。后端往响应里加一节会自动出现在这里。'
          }
        />
        {readonlySections.length === 0 ? (
          <div className="pct-aug-fsxs-op075">还没取到配置（加载失败时这张卡是空的）。</div>
        ) : (
          readonlySections.map(([section, values]) => (
            <div key={section} className="pct-aug-mb2">
              <Tag>{section}</Tag>
              {Object.entries(values).map(([key, value]) => (
                <Tag key={key} color="blue">
                  {key}: {Array.isArray(value) ? value.join(' / ') : String(value)}
                </Tag>
              ))}
            </div>
          ))
        )}
      </Card>

      <Card title="按数据推荐配置" className="pct-aug-mb4 pct-reveal">
        <FileOptionsStatus
          loading={filesLoading}
          error={filesError}
          empty={files.length === 0}
          onReload={reloadFiles}
          emptyText="还没有数据集：先到「数据管理」上传，再回来按数据推荐配置"
        />
        <Space wrap className="pct-aug-mb3">
          <Select
            className="pct-aug-w300"
            value={recommendFile}
            onChange={setRecommendFile}
            placeholder="选择用来观测的数据集"
            loading={filesLoading}
            options={files.map((f) => ({ value: f, label: f }))}
          />
          <Button loading={recommending} onClick={handleRecommend}>
            取推荐值
          </Button>
        </Space>
        {recommendation ? (
          <>
            <Row gutter={16}>
              <Col span={8}>
                <Card className="pct-reveal">
                  <Statistic title="质量阈值" value={recommendation.quality_threshold} />
                </Card>
              </Col>
              <Col span={8}>
                <Card className="pct-reveal">
                  <Statistic title="去重阈值" value={recommendation.dedup_threshold} />
                </Card>
              </Col>
              <Col span={8}>
                <Card className="pct-reveal">
                  <Statistic title="建议抽样条数" value={recommendation.recommended_sample_size} />
                </Card>
              </Col>
            </Row>
            <Space wrap className="pct-aug-mt3">
              {/* `source_stats` 是观测值原样带回，实测 `quality_pass_rate` 可以为 null
                  （那份夹具没有可判质量的字段）。null 要显式写成「无观测」，
                  留空或写成 0 都会把「没测出来」报成「测出来是零」。 */}
              {Object.entries(recommendation.source_stats).map(([key, value]) => (
                <Tag key={key} color="blue">
                  {key}: {value === null ? '无观测' : String(value)}
                </Tag>
              ))}
            </Space>
            {recommendation.reasoning.length > 0 && (
              <ul>
                {recommendation.reasoning.map((line, i) => (
                  <li key={i}>{line}</li>
                ))}
              </ul>
            )}
            <Button onClick={applyRecommendation} disabled={!config}>
              填进上面的表单（不直接保存）
            </Button>
          </>
        ) : (
          <Alert
            type="info"
            showIcon
            title="还没有推荐值"
            description="这一步只读数据、不写配置；取到建议后仍要点「保存配置」才落盘。"
          />
        )}
      </Card>

      <Card title="配置文件校验" className="pct-aug-mb4 pct-reveal">
        <Space wrap className="pct-aug-mb3">
          <Input
            aria-label="配置文件路径"
            className="pct-aug-w420"
            placeholder="留空 = 校验服务自己正在用的那份（AUGMENTOR_CONFIG_PATH）"
            value={cfgPath}
            onChange={(e) => setCfgPath(e.target.value)}
          />
          <Button loading={cfgBusy} onClick={handleValidateConfig}>
            校验配置
          </Button>
        </Space>
        {cfgResult ? (
          <>
            <Alert
              type={cfgResult.is_valid ? 'success' : 'error'}
              showIcon
              title={
                cfgResult.is_valid
                  ? '这份配置合法（判决是 body 里的 is_valid）'
                  : '这份配置不合法——下面逐条列出'
              }
              description={
                cfgResult.is_valid
                  ? '判决来自 body 里的 is_valid，不是 HTTP 状态码：这一支校验不通过也回 200。' +
                    '合法也不等于没有问题清单——出厂那份实测 is_valid 为 true，却带着 5 条' +
                    '「环境变量未设置: …_API_KEY」的警告，它们照样列在下面。'
                  : undefined
              }
            />
            <Row gutter={16} className="pct-aug-mt3">
              <Col span={8}>
                <Statistic
                  title="错误"
                  value={cfgResult.summary.errors ?? cfgResult.errors.length}
                  styles={{
                    content: {
                      color: cfgResult.errors.length > 0 ? 'var(--pct-danger)' : undefined,
                    },
                  }}
                />
              </Col>
              <Col span={8}>
                <Statistic
                  title="警告"
                  value={cfgResult.summary.warnings ?? cfgResult.warnings.length}
                  styles={{
                    content: {
                      color: cfgResult.warnings.length > 0 ? 'var(--pct-warning)' : undefined,
                    },
                  }}
                />
              </Col>
              <Col span={8}>
                <Statistic title="提示" value={cfgResult.summary.info ?? cfgResult.info.length} />
              </Col>
            </Row>
            {[...cfgResult.errors, ...cfgResult.warnings, ...cfgResult.info].length > 0 && (
              <ul className="pct-aug-mt3-pl18">
                {[...cfgResult.errors, ...cfgResult.warnings, ...cfgResult.info].map(
                  (issue, index) => (
                    <li key={`${issue.path}:${index}`}>
                      <Tag color={issue.severity === 'error' ? 'red' : 'orange'}>
                        {issue.severity}
                      </Tag>
                      <code>{issue.path}</code>：{issue.message}
                    </li>
                  ),
                )}
              </ul>
            )}
          </>
        ) : (
          <Alert
            type="info"
            showIcon
            title="还没有校验结果"
            description="这一步只读配置、不写配置；它校验的是服务端磁盘上那份文件，与本页表单里未保存的改动无关。"
          />
        )}
        <div className="pct-aug-mt2-fsxs-op075">
          路径留空时校验的是服务自己正在用的那份（AUGMENTOR_CONFIG_PATH，缺省 config.yaml）；
          那份不存在时同样回 200，判决是「不合法」加一句「文件不存在: …」，不是 404。
          显式填路径时走数据白名单：白名单外 403、不存在 404、空串 400「文件路径 不能为空」
          （三档实测）——所以本层把空串丢成「不送这一格」，走服务自己那份。判决通道与本页其余动作不同：校验不通过也回
          200，红绿只看 body 里的 is_valid。
        </div>
        <div className="pct-aug-mt1-fsxs-op075">
          每条问题带一个行号格，但实测**恒为空**（合法、非法、YAML 解析错三档都是 null），
          所以这里不按行号排序、也不提供「跳到出错行」。YAML 本身解析不了时，那一格的路径 显示为
          yaml。
        </div>
      </Card>

      <Card title="写操作鉴权" className="pct-aug-mb4 pct-reveal">
        <Form layout="vertical">
          <Form.Item label="API Key">
            <Space.Compact className="pct-aug-w520">
              <Input.Password
                aria-label="写操作鉴权 API Key"
                value={apiKeyInput}
                onChange={(e) => setApiKeyInput(e.target.value)}
                placeholder="服务端设了 AUGMENTOR_API_KEY 时才需要填"
              />
              <Button type="primary" onClick={saveApiKey}>
                存进这台浏览器
              </Button>
              <Button onClick={clearApiKey}>清除</Button>
            </Space.Compact>
          </Form.Item>
        </Form>
        <Tag color={apiKeyStored ? 'green' : 'default'}>
          {apiKeyStored ? '这台浏览器已存了一份' : '这台浏览器没有存 key'}
        </Tag>
        <div className="pct-aug-mt2-fsxs-op075">
          什么时候要填：只有服务端设了环境变量 <code>AUGMENTOR_API_KEY</code> 才校验。没设时
          留空即可，填了也不会被拒——服务端那一格看见环境变量为空就直接放过。
        </div>
        <div className="pct-aug-mt1-fsxs-op075">
          契约面 83 条操作里有 32 条挂着这道门禁，其中 32 条是页面上已
          接线的动作（配置、上传导出、增强、版本、数据集与备份读写、血缘登记/建边/注销/删边、翻译、可视化落盘与报告）。
          key 不对或没填一律回 401，错误提示会指回这张卡。
        </div>
        <div className="pct-aug-mt1-fsxs-op075">
          唯一一只挂着门禁的**读**操作是「读增强报告」：回落盘路径与失败预览，任务 id
          可由文件名推出， 不挂门禁会泄漏；开了鉴权后读它也要带
          key，通道对所有请求生效，配了照样读得到。
        </div>
        <div className="pct-aug-mt1-fsxs-op075">
          存哪儿：当前标签页的<strong>内存</strong>，不再明文写入 localStorage。刷新、换浏览器、
          换机器都要重填；它不是保密措施，也不替代 HTTPS。它更不是登录——
          服务端只做一次定长比较，没有用户身份、没有过期、没有权限分级。
        </div>
      </Card>

      <Card className="pct-reveal" title="配置说明">
        <p>
          配置文件位于: <code>config.yaml</code>
        </p>
        <p>修改配置后需要重启服务才能生效。</p>
        <p>环境变量配置：</p>
        <ul>
          <li>
            <code>BAIDU_API_KEY</code> - 百度 API Key
          </li>
          <li>
            <code>BAIDU_SECRET_KEY</code> - 百度 Secret Key
          </li>
          <li>
            <code>OPENAI_API_KEY</code> - OpenAI API Key
          </li>
          <li>
            <code>AUGMENTOR_API_KEY</code> - 写操作鉴权（服务端那一半；填进上面那张卡才生效）
          </li>
        </ul>
      </Card>

      <Card title="上次保存的回执" className="pct-aug-mb4 pct-reveal">
        {saveResult ? (
          <>
            <Alert
              type={(saveResult.ignored_keys ?? []).length === 0 ? 'success' : 'warning'}
              showIcon
              title={saveResult.message}
              description={
                'success 两边都是 true（它只表示「请求被正常处理」），落没落盘要看这句的主干与下面的 ignored_keys。'
              }
            />
            <div className="pct-aug-mt2">
              <Tag color={(saveResult.ignored_keys ?? []).length === 0 ? 'green' : 'orange'}>
                ignored_keys: {(saveResult.ignored_keys ?? []).length} 个
              </Tag>
              {(saveResult.ignored_keys ?? []).map((key) => (
                <Tag key={key} color="orange">
                  <code>{key}</code>
                </Tag>
              ))}
            </div>
            <div className="pct-aug-mt1-fsxs-op075">
              形状两种：<code>section.key</code> 是节内未知子键（被 <code>hasattr</code>{' '}
              丢回去的那些），
              <code>section</code> 是整节不在写入清单里或节名拼错——按有没有那个点就能分开看。
            </div>
          </>
        ) : (
          <Alert
            type="info"
            showIcon
            title="还没保存过"
            description="保存后显示 message 与 ignored_keys。"
          />
        )}
      </Card>

      <div className="pct-aug-mt4-taright">
        <Button
          type="primary"
          icon={<SaveOutlined />}
          onClick={handleSave}
          loading={loading}
          disabled={!config}
        >
          保存配置
        </Button>
      </div>
    </div>
  )
}
