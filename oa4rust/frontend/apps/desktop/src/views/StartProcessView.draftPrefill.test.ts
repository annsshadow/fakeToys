// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t693 回归：草稿箱「继续编辑」的回填值不许被表单定义 watcher 用初始值冲掉。
 *
 * 场景（确定性编排）：`?draft=id` 进入发起页；表单定义与草稿两次响应在**同一拍**里先后落地
 * （定义先、草稿后）。草稿值被应用之后，`watch(definition)` 的回调才在下一拍 flush，
 * 用 `initialFormValues(def)` 重算 `values`。旧实现此时已把 `draftForm` 清空，
 * 于是草稿内容被悄悄抹掉。
 *
 * 判据：标题与表单字段都必须是草稿里的真值。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  draft: null as null | Record<string, unknown>,
  formDefinition: {} as Record<string, unknown>,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async () => {
      throw new Error('视图不得直连 api')
    }),
    post: vi.fn(async () => ({ data: {} })),
    put: vi.fn(async () => ({ data: {} })),
    delete: vi.fn(async () => ({ data: {} })),
    upload: vi.fn(async () => ({ data: {} })),
  },
  useSession: () => ({ state: { user: null } }),
  extractErrorMessage: (e: unknown) => String((e as Error)?.message ?? ''),
}))

const PROCESS = { id: 'p-1', name: '流程一' }

vi.mock('../../../../packages/apis/src/domainFacades', () => ({
  processStartService: {
    startableProcesses: vi.fn(async () => ({ type: 'success', data: [PROCESS] })),
    getProcessDefinition: vi.fn(async () => ({
      type: 'success',
      data: { begin: { form: 'f-1' } },
    })),
    getFormDefinition: vi.fn(async () => ({ type: 'success', data: H.formDefinition })),
    startWork: vi.fn(async () => ({ type: 'success', data: { id: 'w-1' } })),
    saveWorkData: vi.fn(async () => ({ type: 'success', data: {} })),
  },
  contentCenterService: {
    uploadFile: vi.fn(async () => ({ type: 'success', data: { id: 'file-9', name: 'a.txt' } })),
  },
  draftService: {
    get: vi.fn(async () => ({ data: H.draft })),
    save: vi.fn(async () => ({ type: 'success', data: {} })),
  },
}))

vi.mock('@tanstack/vue-query', () => ({
  // 刻意不实现 enabled 的延迟语义：每个 query 在 setup 就开跑，好让「定义」与「草稿」
  // 两份响应都由用例自己排先后。
  useQuery: (opts: any) => {
    const data = ref<unknown>(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const run = async () => {
      isLoading.value = true
      try {
        data.value = await opts.queryFn()
        error.value = null
      } catch (e) {
        error.value = e
      } finally {
        isLoading.value = false
      }
    }
    void Promise.resolve().then(run)
    return { data, error, isLoading, refetch: run }
  },
  useQueryClient: () => ({ invalidateQueries: async () => {} }),
}))

vi.mock('vue-router', () => ({
  useRoute: () => ({ query: { draft: 'd-1' }, params: {} }),
  useRouter: () => ({ push: () => {} }),
}))

async function settle(rounds = 200): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

describe('t693 草稿回填不被 definition watcher 冲掉', () => {
  beforeEach(() => {
    H.draft = { title: '草稿标题', data: { reason: '草稿事由' }, process: 'p-1' }
    H.formDefinition = {
      moduleList: {
        'm-reason': { id: 'm-reason', type: 'Textfield', name: 'reason', label: '事由' },
      },
      layouts: { desktop: { root: ['m-reason'] }, mobile: { root: ['m-reason'] } },
    }
    document.body.innerHTML = ''
  })

  it('继续编辑后标题与表单值都保留', async () => {
    const { default: View } = await import('./StartProcessView.vue')
    const host = document.createElement('div')
    document.body.appendChild(host)
    const app = createApp(View)
    app.mount(host)
    await settle()
    try {
      ;(host.querySelector('.process-item') as HTMLButtonElement).click()
      await settle(20)
      await settle()

      const title = host.querySelector('input[aria-label="事项标题"]') as HTMLInputElement
      const field = host.querySelector('.xform-runtime input') as HTMLInputElement
      expect(title?.value).toBe('草稿标题')
      expect(field?.value, '草稿的表单值被 definition watcher 冲掉了').toBe('草稿事由')
    } finally {
      app.unmount()
    }
  })
})
