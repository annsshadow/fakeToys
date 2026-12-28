// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R487 行为断言（t679，note 090 的 it4）：四态 + busy 防重入 + 失败原文。
 *
 * 真挂载 StartProcessView，mock 门面与 vue-query（照 R613/R91 先例）。
 * it3（取数/提交顺序、api 零直连、附件走 uploadFile、XformRuntime v-model）本轮未做。
 */

import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  processes: [] as unknown[],
  processesMode: 'ok' as 'ok' | 'loading' | 'error',
  startWorkCalls: [] as Array<{ id: string; title: string; request: unknown }>,
  startWorkDelayMs: 0,
  startWorkReject: false,
  saveWorkDataCalls: 0,
  saveWorkDataReject: false,
  refetches: 0,
  // it3（t687）：真实表单定义、上传、提交顺序与 v-model 的观测点
  processDefinition: { id: 'p-1', name: '流程一' } as Record<string, unknown>,
  formDefinition: {} as Record<string, unknown>,
  uploads: [] as unknown[],
  order: [] as string[],
  savedPayload: null as null | Record<string, unknown>,
  directApiCalls: [] as string[],
  draft: null as null | Record<string, unknown>,
  routeQuery: {} as Record<string, string>,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => {
      H.directApiCalls.push('get ' + path)
      throw new Error('视图不得直连 api')
    }),
    post: vi.fn(async (path: string) => {
      H.directApiCalls.push('post ' + path)
      return { data: {} }
    }),
    put: vi.fn(async (path: string) => {
      H.directApiCalls.push('put ' + path)
      return { data: {} }
    }),
    delete: vi.fn(async (path: string) => {
      H.directApiCalls.push('delete ' + path)
      return { data: {} }
    }),
    upload: vi.fn(async (path: string) => {
      H.directApiCalls.push('upload ' + path)
      return { data: {} }
    }),
  },
  useSession: () => ({ state: { user: { name: '管理员', roles: ['admin'] } } }),
}))

vi.mock('../../../../packages/apis/src/domainFacades', () => ({
  processStartService: {
    approvers: vi.fn(async () => ({ type: 'success', data: [{ id: 'reviewer', name: '审批人' }] })),
    startableProcesses: vi.fn(async () => {
      if (H.processesMode === 'loading') return new Promise(() => {})
      if (H.processesMode === 'error') throw new Error('流程清单加载失败')
      return { type: 'success', data: H.processes }
    }),
    getProcessDefinition: vi.fn(async () => ({
      type: 'success',
      data: H.processDefinition,
    })),
    getFormDefinition: vi.fn(async () => ({ type: 'success', data: H.formDefinition })),
    startWork: vi.fn(async (id: string, title: string, request: unknown) => {
      H.order.push('startWork')
      H.startWorkCalls.push({ id, title, request })
      if (H.startWorkDelayMs) await new Promise((r) => setTimeout(r, H.startWorkDelayMs))
      if (H.startWorkReject) throw new Error('发起被拒绝：服务端原文')
      return { type: 'success', data: { id: 'w-1', formSaved: !H.saveWorkDataReject } }
    }),
    saveWorkData: vi.fn(async (_id: string, payload: Record<string, unknown>) => {
      H.order.push('saveWorkData')
      H.saveWorkDataCalls += 1
      H.savedPayload = payload
      if (H.saveWorkDataReject) throw new Error('保存被拒绝：服务端原文')
      return { type: 'success', data: {} }
    }),
  },
  contentCenterService: {
    uploadFile: vi.fn(async (formData: unknown) => {
      H.uploads.push(formData)
      return { type: 'success', data: { id: 'file-9', name: 'a.txt' } }
    }),
  },
  draftService: {
    save: vi.fn(async () => ({ type: 'success', data: {} })),
    get: vi.fn(async () => H.draft),
  },
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: { queryFn: () => Promise<unknown> }) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(true)
    const isError = ref(false)
    Promise.resolve()
      .then(() => opts.queryFn())
      .then((v: unknown) => {
        data.value = v
      })
      .catch((e: unknown) => {
        error.value = e
        isError.value = true
      })
      .finally(() => {
        isLoading.value = false
      })
    return {
      data,
      error,
      isLoading,
      isError,
      refetch: () => {
        H.refetches += 1
        return Promise.resolve()
      },
    }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

vi.mock('vue-router', () => ({
  useRoute: () => ({ query: H.routeQuery, params: {} }),
  useRouter: () => ({ push: () => {} }),
}))

async function flush(ms = 0): Promise<void> {
  await new Promise((r) => setTimeout(r, ms))
  await nextTick()
  await new Promise((r) => setTimeout(r, 0))
  await nextTick()
}

async function selectApprover(host: HTMLElement) {
  host.querySelector<HTMLButtonElement>('.search-button')!.click()
  await flush()
  host.querySelector<HTMLButtonElement>('.result-item')!.click()
  await nextTick()
}

async function mount() {
  const { default: View } = await import('./StartProcessView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  await flush()
  return {
    host,
    unmount: () => {
      app.unmount()
      host.remove()
    },
  }
}

describe('R487 行为：发起流程四态 + busy 防重入 + 失败原文', () => {
  beforeEach(() => {
    H.processes = []
    H.processesMode = 'ok'
    H.startWorkCalls = []
    H.startWorkDelayMs = 0
    H.startWorkReject = false
    H.saveWorkDataCalls = 0
    H.saveWorkDataReject = false
    H.refetches = 0
    H.processDefinition = { id: 'p-1', name: '流程一' }
    H.formDefinition = {}
    H.uploads = []
    H.order = []
    H.savedPayload = null
    H.directApiCalls = []
    H.draft = null
    H.routeQuery = {}
  })

  it('loading：role=status 且显示加载中', async () => {
    H.processesMode = 'loading'
    const { host, unmount } = await mount()
    const status = host.querySelector('[role="status"]')
    expect(status?.textContent ?? '').toContain('加载中')
    unmount()
  })

  it('error：role=alert，点重试真的重新取数', async () => {
    H.processesMode = 'error'
    const { host, unmount } = await mount()
    expect(host.querySelector('[role="alert"]')).not.toBeNull()
    const retry = [...host.querySelectorAll('button')].find((b) => b.textContent?.includes('重试'))
    expect(retry).not.toBeUndefined()
    retry!.click()
    await flush()
    expect(H.refetches).toBeGreaterThanOrEqual(1)
    unmount()
  })

  it('empty：空态文案', async () => {
    H.processes = []
    const { host, unmount } = await mount()
    expect(host.textContent).toContain('暂无可发起的流程')
    unmount()
  })

  it('list：流程清单真渲染', async () => {
    H.processes = [{ id: 'p-1', name: '流程一' }]
    const { host, unmount } = await mount()
    const items = host.querySelectorAll('.process-list li')
    expect(items.length).toBe(1)
    expect(items[0]?.textContent).toContain('流程一')
    unmount()
  })

  it('真实选择审批人和上传附件，表单随建单一次提交，不做第二次覆盖写入', async () => {
    H.processes = [{ id: 'p-1', name: '流程一' }]
    H.processDefinition = { begin: { form: 'f-1' } }
    H.formDefinition = {
      moduleList: {
        'm-reason': { id: 'm-reason', type: 'Textfield', name: 'reason', label: '事由' },
        'm-file': { id: 'm-file', type: 'attachment', name: 'files', label: '附件' },
      },
      layouts: {
        desktop: { root: ['m-reason', 'm-file'] },
        mobile: { root: ['m-reason', 'm-file'] },
      },
    }
    const { host, unmount } = await mount()
    ;(host.querySelector('.process-item') as HTMLButtonElement).click()
    await flush(60)

    // XformRuntime 真渲染：文本模块进 DOM（附件模块被摘出去单独渲染）
    const runtimeInput = host.querySelector('.xform-runtime input') as HTMLInputElement
    expect(runtimeInput, 'XformRuntime 未渲染文本模块').not.toBeNull()
    runtimeInput.value = '我的事由'
    runtimeInput.dispatchEvent(new Event('input'))
    await nextTick()

    // 附件：真的经 contentCenterService.uploadFile，且值进入列表
    const fileInput = host.querySelector('input[type="file"]') as HTMLInputElement
    expect(fileInput, '附件控件未渲染').not.toBeNull()
    const file = new File(['abc'], 'a.txt', { type: 'text/plain' })
    Object.defineProperty(fileInput, 'files', { value: [file], configurable: true })
    fileInput.dispatchEvent(new Event('change'))
    await flush()
    expect(H.uploads).toHaveLength(1)
    expect(host.querySelector('.attachment-name')?.textContent).toBe('a.txt')

    const titleInput = host.querySelector('input[aria-label="事项标题"]') as HTMLInputElement
    titleInput.value = '标题三'
    titleInput.dispatchEvent(new Event('input'))
    await selectApprover(host)
    await nextTick()
    const submit = [...host.querySelectorAll('button')].find((b) =>
      b.textContent?.includes('发起流程'),
    ) as HTMLButtonElement
    submit.click()
    await flush(60)

    expect(H.order).toEqual(['startWork'])
    expect(H.startWorkCalls[0].request).toMatchObject({
      approver: 'reviewer', formData: { reason: '我的事由', files: 'file-9' }, idempotencyKey: expect.any(String),
    })
    // api 零直连：所有请求都经门面
    expect(H.directApiCalls).toEqual([])
    unmount()
  })



  it('busy：延迟响应下双击只发一次 startWork', async () => {
    H.processes = [{ id: 'p-1', name: '流程一' }]
    H.startWorkDelayMs = 120
    const { host, unmount } = await mount()
    ;(host.querySelector('.process-item') as HTMLButtonElement).click()
    await flush(60)
    const titleInput = host.querySelector('input[aria-label="事项标题"]') as HTMLInputElement
    expect(titleInput).not.toBeNull()
    titleInput.value = '标题一'
    titleInput.dispatchEvent(new Event('input'))
    await selectApprover(host)
    await nextTick()
    const submit = [...host.querySelectorAll('button')].find((b) =>
      b.textContent?.includes('发起流程'),
    ) as HTMLButtonElement
    expect(submit).not.toBeUndefined()
    submit.click()
    submit.click()
    await flush(200)
    expect(H.startWorkCalls).toHaveLength(1)
    expect(H.startWorkCalls[0].request, '事由留空时也要保留可补正的字段').toMatchObject({ formData: { reason: '' } })
    unmount()
  })

  it('失败原文：startWork 拒绝后展示可读错误', async () => {
    H.processes = [{ id: 'p-1', name: '流程一' }]
    H.startWorkReject = true
    const { host, unmount } = await mount()
    ;(host.querySelector('.process-item') as HTMLButtonElement).click()
    await flush(60)
    const titleInput = host.querySelector('input[aria-label="事项标题"]') as HTMLInputElement
    titleInput.value = '标题二'
    titleInput.dispatchEvent(new Event('input'))
    await nextTick()
    const submit = [...host.querySelectorAll('button')].find((b) =>
      b.textContent?.includes('发起流程'),
    ) as HTMLButtonElement
    submit.click()
    await flush(50)
    expect(host.textContent).toContain('请选择审批人')
    expect(H.startWorkCalls).toHaveLength(0)
    await selectApprover(host)
    submit.click()
    await flush(50)
    expect(host.querySelector('[data-testid="start-submit-error"]')?.textContent ?? '').toContain(
      '发起被拒绝',
    )
    unmount()
  })

  // t122 H2：startWork 已成功后保存失败，重试只能保存，不能再次发起。
  it('H2：startWork 成功后保存失败不得再次发起；重试只保存', async () => {
    H.processes = [{ id: 'p-1', name: '流程一' }]
    H.processDefinition = { begin: { form: 'f-1' } }
    H.formDefinition = {
      moduleList: {
        'm-reason': { id: 'm-reason', type: 'Textfield', name: 'reason', label: '事由' },
      },
      layouts: { desktop: { root: ['m-reason'] }, mobile: { root: ['m-reason'] } },
    }
    H.saveWorkDataReject = true
    const { host, unmount } = await mount()
    ;(host.querySelector('.process-item') as HTMLButtonElement).click()
    await flush(60)
    const runtimeInput = host.querySelector('.xform-runtime input') as HTMLInputElement
    runtimeInput.value = '我的事由'
    runtimeInput.dispatchEvent(new Event('input'))
    await nextTick()
    const titleInput = host.querySelector('input[aria-label="事项标题"]') as HTMLInputElement
    titleInput.value = '标题四'
    titleInput.dispatchEvent(new Event('input'))
    await selectApprover(host)
    await nextTick()
    const submit = [...host.querySelectorAll('button')].find((b) =>
      b.textContent?.includes('发起流程'),
    ) as HTMLButtonElement
    submit.click()
    await flush(60)

    expect(H.startWorkCalls).toHaveLength(1)
    expect(
      host.querySelector('[data-testid="start-submit-error"]')?.textContent ?? '',
    ).toContain('已发起，但表单数据保存失败')
    expect(
      (host.querySelector('.process-item') as HTMLButtonElement).disabled,
      '已发起后不得再切换流程',
    ).toBe(true)
    expect(titleInput.disabled, '已发起后标题必须锁定').toBe(true)

    H.saveWorkDataReject = false
    const retry = [...host.querySelectorAll('button')].find((b) =>
      b.textContent?.includes('重试保存表单'),
    ) as HTMLButtonElement
    expect(retry, '保存失败后必须提供只保存的重试入口').not.toBeUndefined()
    retry.click()
    await flush(60)
    expect(H.startWorkCalls, '重试不得再次 startWork').toHaveLength(1)
    expect(H.saveWorkDataCalls).toBe(2)
    unmount()
  })
})
