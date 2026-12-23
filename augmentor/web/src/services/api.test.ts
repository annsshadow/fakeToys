// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * `services/api.ts` 的契约测试
 *
 * 这一层全是 HTTP 调用，没有分支逻辑，所以测试的价值不在"覆盖行"，
 * 而在**锁定与后端的约定**：URL、HTTP 方法、查询参数名、请求体字段名、默认值。
 * 任何一条被改动都应该让这里变红——因为后端是按这些名字解析的。
 *
 * 断言方式：mock 掉 `axios.create` 返回的实例，检查 `get/post/put/delete`
 * 收到的实参，而不是只断言"被调用过"。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => {
  const instance = {
    get: vi.fn(),
    post: vi.fn(),
    put: vi.fn(),
    delete: vi.fn(),
    // `api.ts` 在模块加载时就往实例上挂请求拦截器（写操作鉴权，L233）。替身没有这一格
    // 的话，import 那一刻就 TypeError —— 而这类失败会被读成「测试环境坏了」。
    interceptors: {
      request: { use: vi.fn() },
      response: { use: vi.fn() },
    },
  }
  return { instance, create: vi.fn(() => instance) }
})

vi.mock('axios', () => ({
  default: { create: mocks.create },
}))

import { respondWithOk as installOkResponses } from '../test/valid-response'

import * as api from './api'

const { instance } = mocks
// `api.ts` 在模块加载时就调用了 axios.create，那一刻的实参在任何
// clearAllMocks 之前先取下来，否则会被清掉。
const createArgs = mocks.create.mock.calls[0]
// 同理：拦截器也是模块加载时注册的。**mock 的调用历史在每个测试开跑前会被清掉**
// （实测：`mocks.create.mock.calls.length` 在测试里读是 0，而 `createArgs` 是模块加载
// 那一刻取的、照常对得上），所以「注册过几次」这一格也只能在模块作用域取下来。
type Interceptor = (config: { headers: { set: (name: string, value: string) => void } }) => unknown
const interceptorRegistrations = mocks.instance.interceptors.request.use.mock.calls.length
const requestInterceptor = mocks.instance.interceptors.request.use.mock.calls[0][0] as Interceptor

/** 让下一次请求返回给定的 data */
function respondWith(data: unknown) {
  instance.get.mockResolvedValue({ data })
  instance.post.mockResolvedValue({ data })
  instance.put.mockResolvedValue({ data })
  instance.delete.mockResolvedValue({ data })
  return data
}

/**
 * 同一个 verb 连续多次调用、每次要不同响应时用
 *
 * Z 批次给主链路函数接上 zod 校验后，「`respondWith({})` 一把梭」不再成立：
 * 校验会按各端点的真实契约逐键判型。这里按调用顺序排队响应。
 */
function respondWithSequence(...datas: unknown[]) {
  for (const data of datas) {
    instance.get.mockResolvedValueOnce({ data })
    instance.post.mockResolvedValueOnce({ data })
    instance.put.mockResolvedValueOnce({ data })
    instance.delete.mockResolvedValueOnce({ data })
  }
}

/**
 * 让本轮请求收到「按 URL 现算的合法响应」（Z-FULL 收尾）
 *
 * 只给**不读返回值**的用例用：`respondWith({})` 那批 fixture 只负责让 `await` 落地，
 * 接了 zod 之后它们集体成了坏响应。合法形状从 schema 现算（见 `test/valid-response.ts`），
 * 不在测试里手抄第二份会过期的假后端。
 */
function respondWithOk() {
  installOkResponses(instance)
}

beforeEach(() => {
  instance.get.mockReset()
  instance.post.mockReset()
  instance.put.mockReset()
  instance.delete.mockReset()
})

describe('axios 实例契约', () => {
  it('baseURL 为 /api、超时 30 秒', () => {
    expect(createArgs).toEqual([{ baseURL: '/api', timeout: 30000 }])
  })
})

/**
 * 写操作鉴权那一格（L233，收 A302 / A312）
 *
 * 判据不是「拦截器注册过」（那只会证明我调了 axios 的 API），而是**行为**：存了 key
 * 才挂头、没存就一个头都不加、空输入等于清除。后端那一半（24 条操作挂
 * `verify_api_key`、401 的 detail 逐字是「缺少或无效的 X-API-Key」、头名大小写无关）
 * 由 `tests/unit/test_api_key_channel_l233.py` 在真链路上量，两边各钉一半。
 */
describe('写操作鉴权（L233）', () => {
  beforeEach(() => {
    api.setApiKey('')
  })

  it('模块加载时挂了一个请求拦截器', () => {
    expect(interceptorRegistrations).toBe(1)
    expect(typeof requestInterceptor).toBe('function')
  })

  it('存了 key 就把它挂到 X-API-Key 上', () => {
    api.setApiKey('s3cret')
    const headers = { set: vi.fn() }

    requestInterceptor({ headers })

    expect(headers.set).toHaveBeenCalledWith('X-API-Key', 's3cret')
  })

  it('没存 key 就一个头都不加（服务端没开鉴权时零配置照旧可用）', () => {
    const headers = { set: vi.fn() }

    requestInterceptor({ headers })

    expect(headers.set).not.toHaveBeenCalled()
  })

  it('setApiKey 去掉首尾空白；空串等于清除；key 只放内存，不写 localStorage', () => {
    api.setApiKey('  s3cret  ')
    expect(localStorage.getItem(api.API_KEY_STORAGE_KEY)).toBeNull()
    expect(api.getApiKey()).toBe('s3cret')

    api.setApiKey('   ')
    expect(localStorage.getItem(api.API_KEY_STORAGE_KEY)).toBeNull()
    expect(api.getApiKey()).toBe('')
  })

  it('401 的提示指到那张卡，并把两种成因一起说清', () => {
    const err = { response: { status: 401, data: { detail: '缺少或无效的 X-API-Key' } } }

    expect(api.apiErrorDetail(err, '删除失败')).toBe(
      '缺少或无效的 X-API-Key——当前标签页里没有存 key，或存的那一份与服务端不一致：' +
        '到「配置管理 → 写操作鉴权」填服务端 AUGMENTOR_API_KEY 的那一份',
    )
  })

  it('401 但后端没给 detail 时，那句指路仍然在（fallback 打头）', () => {
    expect(api.apiErrorDetail({ response: { status: 401, data: {} } }, '删除失败')).toBe(
      '删除失败——当前标签页里没有存 key，或存的那一份与服务端不一致：' +
        '到「配置管理 → 写操作鉴权」填服务端 AUGMENTOR_API_KEY 的那一份',
    )
  })

  it('非 401 的档位一个字都不加（403 仍然是后端那句判决原文）', () => {
    const err = { response: { status: 403, data: { detail: '路径超出允许的数据目录范围' } } }

    expect(api.apiErrorDetail(err, '失败')).toBe('路径超出允许的数据目录范围')
  })
})

describe('数据管理', () => {
  it('getDataFiles 请求 /data/list 并解包 data', async () => {
    const payload = { files: [{ name: 'a.json', path: 'data/a.json', size: 12 }] }
    respondWith(payload)

    // 校验通过后返回的是**原始** response.data（不是 zod 的 parse 克隆），身份不变
    await expect(api.getDataFiles()).resolves.toBe(payload)
    // 选择器与数据管理页同宽：默认档只列 train_data*.json，上传的文件会看不见。
    // 上传落点就是白名单根目录、文件名由用户决定，所以分析/增强/安全/版本/设置/
    // 导出所有选择器都必须看得到它们，否则「上传成功」之后流程根本起不来。
    expect(instance.get).toHaveBeenCalledWith('/data/list?all_files=true')
  })

  // A304 / L251：宽档只有备份源那一格在用，所以钉的是「query 挂在路径串上、没有 params 对象」
  it('getBackupSourceCandidates 走 all_files=true 档，且不再传 params', async () => {
    const payload = { files: [{ name: 'p.json', path: 'data/p.json', size: 3 }] }
    respondWith(payload)

    await expect(api.getBackupSourceCandidates()).resolves.toBe(payload)
    expect(instance.get).toHaveBeenCalledWith('/data/list?all_files=true')
    expect(instance.get.mock.calls[0]).toHaveLength(1)
  })

  it('loadData 把 pageSize 映射为 page_size，并带上 search', async () => {
    respondWith({ total: 0, page: 2, page_size: 50, items: [], indices: [] })

    await api.loadData('a.json', 2, 50, '关键词')

    expect(instance.get).toHaveBeenCalledWith('/data/load/a.json', {
      params: { page: 2, page_size: 50, search: '关键词' },
    })
  })

  it('updateDataItem 用 PUT 传请求体、用查询参数传 index', async () => {
    const item = { instruction: 'q', output: 'a' }
    respondWithOk()

    await api.updateDataItem('a.json', 7, item)

    expect(instance.put).toHaveBeenCalledWith('/data/update/a.json', item, {
      params: { index: 7 },
    })
  })

  it('deleteDataItem 用 DELETE 并带 index 查询参数', async () => {
    respondWithOk()

    await api.deleteDataItem('a.json', 3)

    expect(instance.delete).toHaveBeenCalledWith('/data/delete/a.json', {
      params: { index: 3 },
    })
  })

  it('uploadData 以 multipart 提交，字段名必须是 file', async () => {
    respondWith({ success: true, path: 'data/a.json', count: 1 })
    const file = new File(['{}'], 'a.json', { type: 'application/json' })

    await api.uploadData(file)

    const [url, body] = instance.post.mock.calls[0]
    expect(url).toBe('/data/upload')
    expect(body).toBeInstanceOf(FormData)
    // 后端按字段名 'file' 取值，改名字就会 422
    expect((body as FormData).get('file')).toBe(file)
    // 不声明格式时传空串：后端 `Form("")` 的默认值就是空串，两种写法同一条代码路径
    expect((body as FormData).get('input_format')).toBe('')
  })

  it('uploadData 把显式声明的源格式放进 input_format', async () => {
    // 这一格钉的是「UI 能选到的那档真的发得出去」：后端「显式声明 > 扩展名」，
    // 而 `<input type=file>` 只能给裸文件名，无扩展名/扩展名与内容不符的进料
    // 全靠这个字段救（A132 ③ 的产品面）。字段名拼错 = 后端默默按扩展名走 = 静默失效。
    respondWith({ success: true, path: 'data/mystery.json', count: 2 })
    const file = new File(['a,b\n1,2'], 'mystery.dat', { type: 'application/octet-stream' })

    await api.uploadData(file, 'csv')

    const body = instance.post.mock.calls[0][1] as FormData
    expect(body.get('input_format')).toBe('csv')
  })

  it('exportData 透传 input_file / output_dir / formats', async () => {
    respondWithOk()

    await api.exportData('in.json', 'out', ['jsonl', 'csv'])

    expect(instance.post).toHaveBeenCalledWith(
      '/data/export',
      {
        input_file: 'in.json',
        output_dir: 'out',
        formats: ['jsonl', 'csv'],
      },
      { timeout: api.BULK_REQUEST_TIMEOUT_MS },
    )
  })
})

describe('数据增强', () => {
  it('startAugmentation 把 camelCase 参数映射为 snake_case 请求体', async () => {
    // A408：回执多带一格 `task_id`（这次运行的任务身份，客户端自己算不出来）
    respondWith({ success: true, message: '任务已启动', task_id: 'abc123' })

    await api.startAugmentation('in.json', 'out.json', true, false, true)

    expect(instance.post).toHaveBeenCalledWith('/augment/start', {
      input_file: 'in.json',
      output_file: 'out.json',
      use_quality: true,
      use_dedup: false,
      use_checkpoint: true,
    })
  })

  it('getProgress 点名任务时把 task_id 送进查询串（A408）', async () => {
    respondWith({ status: 'no_checkpoint' })

    await api.getProgress('task-abc123')

    expect(instance.get).toHaveBeenCalledWith('/augment/progress', {
      params: { task_id: 'task-abc123' },
    })
  })

  it('getProgress / getCheckpoints 分别请求各自端点', async () => {
    // 两形态互斥（`checkpoint.get_progress`）：空态只有 status 一键
    respondWithSequence({ status: 'no_checkpoint' }, { checkpoints: [] })

    await api.getProgress()
    await api.getCheckpoints()

    expect(instance.get).toHaveBeenNthCalledWith(1, '/augment/progress')
    expect(instance.get).toHaveBeenNthCalledWith(2, '/augment/checkpoints')
  })
})

describe('数据分析', () => {
  it('analyzeData / visualizeData 把文件名拼进路径', async () => {
    // 后端三个分析字段都是 Dict[str, Any]，内层不做严格断言
    // visualize 已改为 POST（t108）⇒ 两个 verb 各自排队，不能共用 respondWithSequence 的槽位
    instance.get.mockResolvedValueOnce({ data: { coverage_analysis: {}, statistics: {}, dedup_report: {} } })
    instance.post.mockResolvedValueOnce({ data: { charts: {} } })

    await api.analyzeData('a.json')
    await api.visualizeData('b.json')

    expect(instance.get).toHaveBeenNthCalledWith(1, '/analyze/a.json')
    expect(instance.post).toHaveBeenNthCalledWith(1, '/visualize/b.json')
  })
})

describe('版本管理', () => {
  it('getVersions 请求 /versions', async () => {
    respondWith({ versions: [] })
    await api.getVersions()
    expect(instance.get).toHaveBeenCalledWith('/versions')
  })

  it('createVersion 用 params 传 filename、用请求体传 label/description', async () => {
    respondWith({ success: true, version_id: 'v1' })

    await api.createVersion('a.json', '标签', '说明')

    // L277：`filename` 不再手拼进路径串。拼串时一个含 `&` / `=` / `#` 或空格的文件名会把
    // query 拆碎（`a&b.json` 实测变成 `filename=a` 外加一个野键 `b.json`），所以编码交给 axios。
    expect(instance.post).toHaveBeenCalledWith(
      '/versions/create',
      { label: '标签', description: '说明' },
      { params: { filename: 'a.json' } },
    )
  })

  it('createVersion 把带 & 与 # 的文件名原样交给 params，不做任何字符串拼接', async () => {
    respondWith({ success: true, version_id: 'v1' })

    await api.createVersion('a&b#c.json', '标签', '说明')

    const [url, , config] = instance.post.mock.calls[0]
    expect(url).toBe('/versions/create')
    expect(config.params).toEqual({ filename: 'a&b#c.json' })
    expect(url).not.toContain('filename=')
  })

  it('getVersion / getVersionData 命中正确的子路径', async () => {
    // 两只都接了 zod（Z-FULL）：响应按 URL 各自现算，本用例只断言路径
    respondWithOk()

    await api.getVersion('v1')
    await api.getVersionData('v1')

    expect(instance.get).toHaveBeenNthCalledWith(1, '/versions/v1')
    expect(instance.get).toHaveBeenNthCalledWith(2, '/versions/v1/data')
  })

  it('diffVersions 传两个版本号', async () => {
    respondWithOk()

    await api.diffVersions('v1', 'v2')

    expect(instance.post).toHaveBeenCalledWith('/versions/diff', {
      version1: 'v1',
      version2: 'v2',
    })
  })

  it('rollbackVersion 用 POST 到 rollback 子路径', async () => {
    respondWith({ success: true })

    await api.rollbackVersion('v1')

    expect(instance.post).toHaveBeenCalledWith('/versions/v1/rollback')
  })

  it('rollbackVersion 对 success:false 抛出可读业务错误，而不是假装成功', async () => {
    // 后端契约（tests/integration/test_api.py::test_rollback_nonexistent_returns_false）：
    // 回滚不存在的版本是 HTTP 200 + {success:false}。服务层必须把它变成 rejection，
    // 否则两个调用页都会在 await 落地后提示「回滚成功」。
    respondWith({ success: false })

    await expect(api.rollbackVersion('v_ghost')).rejects.toThrow('回滚失败：版本不存在或已被删除')
  })

  it('rollbackVersion 的业务错误带 detail，apiErrorDetail 原样交给页面展示', async () => {
    respondWith({ success: false })

    const err = await api.rollbackVersion('v_ghost').catch((e: unknown) => e)

    expect(api.apiErrorDetail(err, '回滚失败')).toBe('回滚失败：版本不存在或已被删除')
  })

  it('deleteVersion 用 DELETE', async () => {
    respondWithOk()

    await api.deleteVersion('v1')

    expect(instance.delete).toHaveBeenCalledWith('/versions/v1')
  })

  it('getVersionHistory 默认 limit=20，可覆盖', async () => {
    respondWithOk()

    await api.getVersionHistory()
    await api.getVersionHistory(5)

    expect(instance.get).toHaveBeenNthCalledWith(1, '/versions/history', { params: { limit: 20 } })
    expect(instance.get).toHaveBeenNthCalledWith(2, '/versions/history', { params: { limit: 5 } })
  })
})

describe('质量评估', () => {
  it('evaluateQuality 默认阈值 0.6', async () => {
    respondWith({
      total_samples: 0,
      passed_samples: 0,
      filtered_samples: 0,
      pass_rate: 0,
      avg_score: 0,
      threshold: 0.6,
      semantic_evaluated: false,
      effective_weights: [],
    })

    await api.evaluateQuality('a.json')

    expect(instance.post).toHaveBeenCalledWith('/quality/evaluate', {
      input_file: 'a.json',
      threshold: 0.6,
    })
  })

  it('dedupData 默认阈值 0.9（比质量阈值更严）', async () => {
    respondWith({
      original_count: 0,
      deduplicated_count: 0,
      removed_count: 0,
      duplicate_groups: 0,
      kept_indices: [],
    })

    await api.dedupData('a.json')

    expect(instance.post).toHaveBeenCalledWith('/quality/dedup', {
      input_file: 'a.json',
      threshold: 0.9,
    })
  })

  it('qualityReport / runBenchmark 默认阈值 0.6，可覆盖', async () => {
    respondWithOk()

    await api.qualityReport('a.json')
    await api.runBenchmark('a.json', 0.75)

    expect(instance.post).toHaveBeenNthCalledWith(1, '/quality/report', {
      input_file: 'a.json',
      threshold: 0.6,
    })
    expect(instance.post).toHaveBeenNthCalledWith(2, '/quality/benchmark', {
      input_file: 'a.json',
      threshold: 0.75,
    })
  })

  it('cleanData / annotateData 只传 input_file', async () => {
    respondWithOk()

    await api.cleanData('a.json')
    await api.annotateData('a.json')

    expect(instance.post).toHaveBeenNthCalledWith(1, '/quality/clean', { input_file: 'a.json' })
    expect(instance.post).toHaveBeenNthCalledWith(2, '/quality/annotate', { input_file: 'a.json' })
  })
})

describe('导出', () => {
  it('getExportFormats 请求 /export/formats', async () => {
    respondWithOk()
    await api.getExportFormats()
    expect(instance.get).toHaveBeenCalledWith('/export/formats')
  })

  it('previewExport 默认 size=5', async () => {
    respondWithOk()

    await api.previewExport('a.json', 'alpaca')

    expect(instance.post).toHaveBeenCalledWith('/export/preview', {
      input_file: 'a.json',
      format: 'alpaca',
      size: 5,
    })
  })

  it('batchExport 透传 datasets / output_dir / formats', async () => {
    respondWithOk()

    await api.batchExport({ d1: 'a.json' }, 'out', ['jsonl'])

    expect(instance.post).toHaveBeenCalledWith(
      '/export/batch',
      {
        datasets: { d1: 'a.json' },
        output_dir: 'out',
        formats: ['jsonl'],
      },
      { timeout: api.BULK_REQUEST_TIMEOUT_MS },
    )
  })
})

describe('多模态', () => {
  it('getMultimodalFormats 请求 /multimodal/formats', async () => {
    respondWithOk()
    await api.getMultimodalFormats()
    expect(instance.get).toHaveBeenCalledWith('/multimodal/formats')
  })

  it('processMultimodal 同时传 text/image/audio 三个字段', async () => {
    respondWithOk()

    await api.processMultimodal('文本', 'img.png', 'a.wav')

    expect(instance.post).toHaveBeenCalledWith('/multimodal/process', {
      text: '文本',
      image: 'img.png',
      audio: 'a.wav',
    })
  })

  it('scanMultimodal 传 directory', async () => {
    respondWithOk()

    await api.scanMultimodal('/data/dir')

    expect(instance.post).toHaveBeenCalledWith('/multimodal/scan', { directory: '/data/dir' })
  })
})

describe('配置与健康检查', () => {
  it('getConfig / getModels / healthCheck 各自命中端点', async () => {
    respondWithOk()

    await api.getConfig()
    await api.getModels()
    await api.healthCheck()

    expect(instance.get).toHaveBeenNthCalledWith(1, '/config')
    expect(instance.get).toHaveBeenNthCalledWith(2, '/models')
    expect(instance.get).toHaveBeenNthCalledWith(3, '/health')
  })

  it('updateConfig 用 POST 提交整份配置', async () => {
    respondWithOk()
    const config = { quality: { threshold: 0.7 } }

    await api.updateConfig(config)

    expect(instance.post).toHaveBeenCalledWith('/config', config)
  })
})

describe('服务状态与演示数据', () => {
  it('getServiceStatus 请求 /status（不是 /health）', async () => {
    respondWithOk()

    await api.getServiceStatus()

    expect(instance.get.mock.calls[0][0]).toBe('/status') // L333/A381
    expect(instance.get.mock.calls[0][1]).toHaveProperty('validateStatus')
  })

  it('getDemoData 请求 /demo/data 并把裸数组原样返回', async () => {
    // 端点返回的是裸数组，不是 { data: [...] } 包装；解包写错这里会立刻变红
    const payload = [{ instruction: 'q', input: '', output: 'a' }]
    respondWith(payload)

    await expect(api.getDemoData()).resolves.toBe(payload)
    expect(instance.get).toHaveBeenCalledWith('/demo/data')
  })
})

describe('隐私脱敏', () => {
  it('getPiiPatterns 请求 /privacy/patterns', async () => {
    respondWithOk()

    await api.getPiiPatterns()

    expect(instance.get).toHaveBeenCalledWith('/privacy/patterns')
  })

  it('sanitizeData 默认不传 fields、include_extra 为 false', async () => {
    respondWithOk()

    await api.sanitizeData('a.json')

    expect(instance.post).toHaveBeenCalledWith('/privacy/sanitize', {
      input_file: 'a.json',
      fields: undefined,
      include_extra: false,
    })
  })

  it('sanitizeData 可指定 fields 并打开增强模式', async () => {
    respondWithOk()

    await api.sanitizeData('a.json', ['instruction'], true)

    expect(instance.post).toHaveBeenCalledWith('/privacy/sanitize', {
      input_file: 'a.json',
      fields: ['instruction'],
      include_extra: true,
    })
  })
})

describe('泄漏检测与就绪审计', () => {
  it('checkLeakage 传 train_file / test_file，模糊阈值默认 0.8', async () => {
    respondWithOk()

    await api.checkLeakage('train.json', 'test.json')

    expect(instance.post).toHaveBeenCalledWith('/leakage/check', {
      train_file: 'train.json',
      test_file: 'test.json',
      fuzzy_threshold: 0.8,
    })
  })

  it('checkLeakage 的模糊阈值可覆盖', async () => {
    respondWithOk()

    await api.checkLeakage('train.json', 'test.json', 0.5)

    expect(instance.post).toHaveBeenCalledWith('/leakage/check', {
      train_file: 'train.json',
      test_file: 'test.json',
      fuzzy_threshold: 0.5,
    })
  })

  it('auditDataset 不传参照集时 reference_file 为 undefined', async () => {
    respondWithOk()

    await api.auditDataset('a.json')

    expect(instance.post).toHaveBeenCalledWith('/audit', {
      input_file: 'a.json',
      reference_file: undefined,
    })
  })

  it('auditDataset 可带参照集', async () => {
    respondWithOk()

    await api.auditDataset('a.json', 'ref.json')

    expect(instance.post).toHaveBeenCalledWith('/audit', {
      input_file: 'a.json',
      reference_file: 'ref.json',
    })
  })
})

describe('离群点与画像', () => {
  it('detectOutliers 默认 method=zscore、threshold=3、field=length', async () => {
    respondWithOk()

    await api.detectOutliers('a.json')

    expect(instance.post).toHaveBeenCalledWith('/quality/outliers', {
      input_file: 'a.json',
      method: 'zscore',
      threshold: 3,
      field: 'length',
    })
  })

  it('detectOutliers 的三个参数都可覆盖', async () => {
    respondWithOk()

    await api.detectOutliers('a.json', 'iqr', 1.5, 'output')

    expect(instance.post).toHaveBeenCalledWith('/quality/outliers', {
      input_file: 'a.json',
      method: 'iqr',
      threshold: 1.5,
      field: 'output',
    })
  })

  it('profileDataset 只传 input_file（save 交给后端默认值 false）', async () => {
    respondWithOk()

    await api.profileDataset('a.json')

    expect(instance.post).toHaveBeenCalledWith('/quality/profiling', {
      input_file: 'a.json',
    })
  })
})

/**
 * `apiErrorDetail`：把后端的判决文案取回给用户
 *
 * 这一层是唯一有分支的服务层函数，所以它的用例不是「覆盖行」而是**形状对账**：
 * FastAPI 的失败体有两种 detail（4xx 字符串、422 数组），而「取不到就走 fallback」
 * 那一支必须也在内 —— 页面里所有 `catch` 现在都过这个函数，它编出一个
 * `undefined` 或 `[object Object]` 会比原来那句固定文案更糟。
 */
describe('apiErrorDetail', () => {
  /** 造一份 axios 风格的错误：只填 `response.data`，其余一概不需要 */
  const httpError = (data: unknown) => ({ response: { data } })

  it('4xx 的字符串 detail 原样返回，一个字都不改', () => {
    const detail = '上传内容整份是一份合法 JSON，但按 csv 解析：名字或 input_format 与内容不符'

    expect(api.apiErrorDetail(httpError({ detail }), '上传失败')).toBe(detail)
  })

  it('422 的 loc/msg 数组取每条 msg 并接起来', () => {
    const err = httpError({
      detail: [
        { type: 'missing', loc: ['body', 'file'], msg: 'Field required' },
        { type: 'extra', loc: ['body', 'oops'], msg: 'Extra inputs' },
      ],
    })

    expect(api.apiErrorDetail(err, '上传失败')).toBe('Field required；Extra inputs')
  })

  it('空字符串 detail 走 fallback（后端回 400 但没文案时不说出空气泡）', () => {
    expect(api.apiErrorDetail(httpError({ detail: '' }), '加载数据失败')).toBe('加载数据失败')
  })

  it('detail 是非字符串非数组（对象、数字）时走 fallback', () => {
    expect(api.apiErrorDetail(httpError({ detail: { code: 7 } }), '保存失败')).toBe('保存失败')
    expect(api.apiErrorDetail(httpError({ detail: 42 }), '删除失败')).toBe('删除失败')
  })

  it('数组里混着没有 msg 的条目：只取字符串 msg，全都没有就 fallback', () => {
    expect(
      api.apiErrorDetail(httpError({ detail: [{ loc: ['body'] }, { msg: '坏字段' }] }), '失败'),
    ).toBe('坏字段')
    expect(api.apiErrorDetail(httpError({ detail: [{ loc: ['body'] }] }), '失败')).toBe('失败')
    expect(api.apiErrorDetail(httpError({ detail: [] }), '失败')).toBe('失败')
  })

  it('没有 response 的错误（网络断开、超时、原生 Error）走 fallback', () => {
    expect(api.apiErrorDetail(new Error('timeout of 30000ms exceeded'), '上传失败')).toBe(
      '上传失败',
    )
    expect(api.apiErrorDetail(undefined, '上传失败')).toBe('上传失败')
    expect(api.apiErrorDetail('字符串也能接住', '上传失败')).toBe('上传失败')
  })

  it('响应体是字符串（代理返回的 HTML/纯文本）不会崩', () => {
    expect(api.apiErrorDetail(httpError('<html>502 Bad Gateway</html>'), '导出失败')).toBe(
      '导出失败',
    )
  })

  it('429 带 Retry-After 时把等待秒数拼进文案（t128）', () => {
    const err = {
      response: { status: 429, headers: { 'retry-after': '7' }, data: { detail: '请求过于频繁' } },
    }

    expect(api.apiErrorDetail(err, '失败')).toBe('请求过于频繁（约 7 秒后可重试）')
  })

  it('429 没有 Retry-After 或头不是数字：不编造等待时间', () => {
    expect(api.apiErrorDetail({ response: { status: 429, data: {} } }, '操作失败')).toBe(
      '操作失败',
    )
    expect(
      api.apiErrorDetail(
        { response: { status: 429, headers: { 'retry-after': 'soon' }, data: {} } },
        '操作失败',
      ),
    ).toBe('操作失败')
  })

  it('非 429 不看 Retry-After（那只属于限流语义）', () => {
    expect(
      api.apiErrorDetail(
        { response: { status: 503, headers: { 'retry-after': '5' }, data: { detail: '忙' } } },
        '失败',
      ),
    ).toBe('忙')
  })
})

/**
 * 大块请求的超时档（A167）
 *
 * 这一组钉的不是「参数存在」，而是**一条实测出来的边界**：xlsx 进料的耗时全在服务端处理段
 * （本机 loopback 交付段 0.00 s），单价 3.65～4.95 s/MiB，而实例默认档只有 30 s ⇒
 * 约 8 MiB 的 xlsx（≈108 万行）就会被前端自己掐断，而后端字节闸允许到 256 MiB。
 * 快链路上的 JSON 是 36.9 MiB/s，体积本身撞不穿 30 s —— 所以这一档的理由是 xlsx 不是「大文件」。
 * 三条批量请求必须各带自己的 `timeout`，其余短请求必须**不**跟着放宽 ——
 * 后半句由上面那条实例契约（`timeout: 30000`）守住。
 */
describe('大块请求的每请求超时', () => {
  it('档位是 30 分钟，且远大于实例默认档', () => {
    // 30 min = 闸顶 256 MiB × 实测最慢的 4.95 s/MiB（xlsx ≈ 21 min）再留余量；
    // 这里只钉数量级，推导原文在 api.ts 的注释里。
    expect(api.BULK_REQUEST_TIMEOUT_MS).toBe(30 * 60 * 1000)
    expect(api.BULK_REQUEST_TIMEOUT_MS).toBeGreaterThan(30000)
  })

  it('uploadData 把 timeout 作为第三个实参交给 axios', async () => {
    respondWith({ success: true, path: 'data/a.json', count: 1 })

    await api.uploadData(new File(['{}'], 'a.json', { type: 'application/json' }))

    const config = instance.post.mock.calls[0][2] as { timeout: number }
    expect(config.timeout).toBe(api.BULK_REQUEST_TIMEOUT_MS)
  })

  it('exportData / batchExport 同样带档', async () => {
    respondWithOk()

    await api.exportData('a.json', 'out', ['jsonl'])
    await api.batchExport({ d: 'a.json' }, 'out', ['jsonl'])

    expect(instance.post.mock.calls[0][2]).toEqual({ timeout: api.BULK_REQUEST_TIMEOUT_MS })
    expect(instance.post.mock.calls[1][2]).toEqual({ timeout: api.BULK_REQUEST_TIMEOUT_MS })
  })

  it('短请求（列表 / 状态）不传 per-request config，继续吃 30 s 默认档', async () => {
    respondWithOk()

    await api.getDataFiles()
    await api.getServiceStatus()

    expect(instance.post.mock.calls).toHaveLength(0)
    expect(instance.get.mock.calls[0]).toEqual(['/data/list?all_files=true'])
    expect(instance.get.mock.calls[1][0]).toEqual('/status') // L333/A381
  })
})

/**
 * `isTimeoutError`：把「客户端等不及」和「服务端答错」分开
 *
 * 分开是因为这两件事的后果相反：答错要改输入，等不及可能什么都没错
 * （实测：客户端在 0.60 s 放弃后，服务端照样写完了那份 45 840 001 B 的文件）。
 *
 * 错误对象用 `vi.importActual('axios')` 取**真身** `AxiosError` 来造，形状照
 * `lib/adapters/xhr.js` 的 ontimeout 与 `lib/helpers/composeSignals.js` 的 fetch 档，
 * 而不是我自己编一个 `{ code, message }`：编的形状只能自证，真身的常量若改名会在这里变红。
 */
describe('isTimeoutError', () => {
  /** 真 axios 模块（本文件顶部把 axios 整体换成了替身，所以走 importActual） */
  const realAxios = async () =>
    (await vi.importActual('axios')) as unknown as {
      AxiosError: {
        new (message: string, code?: string): Error
        ECONNABORTED: string
        ETIMEDOUT: string
      }
    }

  it('axios 的两个超时常量与本判据用的是同一串字面量', async () => {
    const { AxiosError } = await realAxios()

    // 若哪天 axios 改了 code 字面量，这条先红，而不是让下面的用例和判据一起自证。
    expect(AxiosError.ECONNABORTED).toBe('ECONNABORTED')
    expect(AxiosError.ETIMEDOUT).toBe('ETIMEDOUT')
  })

  it('xhr/http 档的超时（ECONNABORTED + `timeout of Nms exceeded`）判为超时', async () => {
    const { AxiosError } = await realAxios()
    // 照抄 xhr.js：`'timeout of ' + config.timeout + 'ms exceeded'` + ECONNABORTED
    const err = new AxiosError('timeout of 1800000ms exceeded', 'ECONNABORTED')

    expect(api.isTimeoutError(err)).toBe(true)
  })

  it('fetch 档开了 clarifyTimeoutError（ETIMEDOUT）也判为超时', async () => {
    const { AxiosError } = await realAxios()
    const err = new AxiosError('timeout of 1800000ms exceeded', 'ETIMEDOUT')

    expect(api.isTimeoutError(err)).toBe(true)
  })

  it('用户主动中止同为 ECONNABORTED，但不是超时（这是判据不看 code 就完蛋的那格）', async () => {
    const { AxiosError } = await realAxios()
    // xhr.js 的 abort 分支给的是同一枚 code，只有 message 能把两者分开
    const err = new AxiosError('Request aborted', 'ECONNABORTED')

    expect(api.isTimeoutError(err)).toBe(false)
  })

  it('带 response 的 4xx/5xx 不是超时；没有 code 的原生 Error、null、字符串也不是', () => {
    expect(
      api.isTimeoutError({ response: { status: 504, data: {} }, code: 'ERR_BAD_RESPONSE' }),
    ).toBe(false)
    expect(api.isTimeoutError(new Error('timeout of 30000ms exceeded'))).toBe(false)
    expect(api.isTimeoutError(null)).toBe(false)
    expect(api.isTimeoutError(undefined)).toBe(false)
    expect(api.isTimeoutError('timeout')).toBe(false)
    // 对象上没有 message 时不能把 String(undefined) 当成匹配
    expect(api.isTimeoutError({ code: 'ECONNABORTED' })).toBe(false)
  })
})

/**
 * `bulkErrorDetail`：超时说人话，其余照旧把后端的判决透出来
 *
 * 三条路径都要点到：超时走新文案、有 detail 仍走 detail（这次改动不能把 A162 的成果吃掉）、
 * 没有 detail 也没有超时仍走裸 fallback（不能把「刷新确认」那句撒到所有失败上）。
 */
describe('bulkErrorDetail', () => {
  const timeout = { code: 'ECONNABORTED', message: 'timeout of 1800000ms exceeded' }

  it('超时：先复述是哪件事，再说清「服务端可能已经落盘、别急着重试」', () => {
    const text = api.bulkErrorDetail(timeout, '上传失败')

    expect(text).toContain('上传失败')
    expect(text).toContain('客户端已停止等待')
    expect(text).toContain('已把结果落盘')
    expect(text).toContain('请先确认结果再重试')
  })

  it('非超时且有 detail：原样端出后端那句判决（不吃掉 A162 的收口）', () => {
    const detail = '文件超过 256 MiB 上限'

    expect(api.bulkErrorDetail({ response: { data: { detail } } }, '上传失败')).toBe(detail)
  })

  it('非超时且无 detail：只有裸 fallback，不混进超时文案', () => {
    expect(api.bulkErrorDetail(new Error('Network Error'), '导出失败')).toBe('导出失败')
    expect(api.bulkErrorDetail(undefined, '导出失败')).toBe('导出失败')
  })
})

/**
 * 系统那一族五只 fetchers 的请求体（L234：A279 第九批接线）
 *
 * 这一族的特点是**哨兵多**：页面上有四个「服务端默认」档（`suite` / `rules` / `operation`
 * 与 `output_format` / `path`）加一个空的 `chunk_size`，服务层必须把它们**整键丢掉**而不是
 * 送空值。丢掉与送空值在真实端点上是两种判决：空串 `operation` 是 400「不支持的
 * operation: 」、空串 `suite` 是 400「未知的测试套件」、空串 `path` 是 400「文件路径
 * 不能为空」、`chunk_size: 0` 是 400「chunk_size 必须是不小于 1 的整数」（四档均由
 * `tests/unit/test_system_ops_wiring_l234.py` 在真端点上量过）。
 *
 * 断言用 `JSON.parse(JSON.stringify(body))` 而不是 `toEqual`：axios 发出去的就是这份序列化
 * 结果，`toEqual` 会把「键在但值是 undefined」与「键不在」判成相等，正好放过这里要拦的形状。
 */
describe('系统那一族的请求体与哨兵（L234）', () => {
  /** 第 n 次 POST 真正发出去的那份 body（按 axios 的序列化口径） */
  const sent = (n = 0) => JSON.parse(JSON.stringify(instance.post.mock.calls[n][1]))
  const url = (n = 0) => instance.post.mock.calls[n][0]

  it('monitor 只送 input_file；auto-test 的 suite 空串整键不送，给了才送', async () => {
    respondWithOk()

    await api.runQualityMonitor('mixed.json')
    await api.runDatasetAutoTest('mixed.json')
    await api.runDatasetAutoTest('mixed.json', { suite: 'default' })

    expect([url(0), url(1), url(2)]).toEqual([
      '/system/monitor',
      '/system/auto-test',
      '/system/auto-test',
    ])
    expect(sent(0)).toEqual({ input_file: 'mixed.json' })
    expect(sent(1)).toEqual({ input_file: 'mixed.json' })
    expect(sent(2)).toEqual({ input_file: 'mixed.json', suite: 'default' })
  })

  it('migrate 的 rules 空数组整键不送（空数组等于三条全用，不是「不迁移」）', async () => {
    respondWithOk()

    await api.migrateDataset('mixed.json', 'mig.json', { rules: [] })
    await api.migrateDataset('mixed.json', 'mig.json', { rules: ['rename_output'] })

    expect(sent(0)).toEqual({ input_file: 'mixed.json', output_file: 'mig.json' })
    expect(sent(1)).toEqual({
      input_file: 'mixed.json',
      output_file: 'mig.json',
      rules: ['rename_output'],
    })
  })

  it('stream 的三格空档与 chunk_size 0 全都不送，给了才按 snake_case 送出去', async () => {
    respondWithOk()

    // 页面默认档：operation 与 output_format 都是空串，chunk_size 是 null
    await api.streamProcess('mixed.json', 'out.jsonl', {
      operation: '',
      chunkSize: undefined,
      outputFormat: '',
    })
    await api.streamProcess('mixed.json', 'out.jsonl', {
      operation: 'clean',
      chunkSize: 250,
      outputFormat: 'json',
    })
    // 0 与负数在服务端都是 400，所以这一格也必须被丢掉（不是原样送上去挨判决）
    await api.streamProcess('mixed.json', 'out.jsonl', { chunkSize: 0 })

    expect(url(0)).toBe('/system/stream')
    expect(sent(0)).toEqual({ input_file: 'mixed.json', output_file: 'out.jsonl' })
    expect(sent(1)).toEqual({
      input_file: 'mixed.json',
      output_file: 'out.jsonl',
      operation: 'clean',
      chunk_size: 250,
      output_format: 'json',
    })
    expect(sent(2)).toEqual({ input_file: 'mixed.json', output_file: 'out.jsonl' })
  })

  it('validate-config 的 path 空串不送（省略 = 校验服务自己那份），给了才送', async () => {
    respondWithOk()

    await api.validateConfigFile({ path: '' })
    await api.validateConfigFile({ path: 'config.yaml' })

    expect(url(0)).toBe('/system/validate-config')
    expect(sent(0)).toEqual({})
    expect(sent(1)).toEqual({ path: 'config.yaml' })
  })
})

/**
 * 运行时契约校验（Z 批次，计划 §5）
 *
 * 静态一侧（zod 键集 vs 后端 `response_model`）由
 * `src/schemas/main-schemas.conformance.test.ts` 守；这里守**行为**：
 * 坏响应必须抛、好响应必须原样返回（不是 zod 的裁剪克隆）、可空字段必须放宽。
 *
 * 这些用例和上一层的 fixture 改动是同一件事的两面：接 zod 之前，`respondWith({})`
 * 之类的「形状无关」fixture 全绿，= 契约测试其实没在测契约。
 */
describe('运行时契约校验（Z 批次）', () => {
  it('响应少键时抛可定位的错误，且不把 zod 内部措辞裸透给页面', async () => {
    // `DataFileInfo` 要求 name/path/size 三键，这里只给 name
    respondWith({ files: [{ name: 'a.json' }] })

    await expect(api.getDataFiles()).rejects.toThrow(
      '接口 getDataFiles 的响应不符合契约：字段「files.0.path」（invalid_type）',
    )
  })

  it('通过校验后返回原始 response.data，schema 未声明的键不被剥掉', async () => {
    const payload = { files: [], extra_from_backend: 'keep-me' }
    respondWith(payload)

    await expect(api.getDataFiles()).resolves.toBe(payload)
  })

  it('版本 label 可为 null（后端 Optional[str] 且不排除 null）', async () => {
    respondWith({
      versions: [
        {
          version_id: 'v1',
          label: null,
          description: '',
          created_at: '2026-10-26T10:00:00',
          item_count: 0,
        },
      ],
    })

    await expect(api.getVersions()).resolves.toMatchObject({
      versions: [{ version_id: 'v1', label: null }],
    })
  })

  it('进度两形态都收：空态 status、任务态 11 字段（无 status）', async () => {
    respondWithSequence(
      { status: 'no_checkpoint' },
      {
        task_id: 't1',
        total_items: 10,
        processed_items: 4,
        failed_items: 0,
        progress: 0.4,
        progress_percent: '40.0%',
        elapsed_time: '0:00:04',
        remaining_time: '0:00:06',
        start_time: '2026-10-26T10:00:00',
        last_update: '2026-10-26T10:00:04',
      },
    )

    await expect(api.getProgress()).resolves.toEqual({ status: 'no_checkpoint' })
    await expect(api.getProgress()).resolves.toMatchObject({ task_id: 't1', progress: 0.4 })
  })

  it('进度两形态都不匹配时抛（`{}` 是空转绿的高危形状）', async () => {
    respondWith({})

    await expect(api.getProgress()).rejects.toThrow('接口 getProgress 的响应不符合契约')
  })
})
