// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R35 行为断言（t676）：把源码文本断言换成真实挂载后的行为。
 *
 * 覆盖：列表真消费（v-for）、当前节点按名取值、催办按钮真触发、门面真调用。
 * 不覆盖（仍保留源码断言并注明理由）：main.ts 路由表、domainFacades 源码文本。
 */

import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  works: [] as unknown[],
  listStartedCalls: 0,
  listTaskByWork: [] as string[],
  urgeTask: [] as string[],
  invalidated: 0,
  pushed: [] as string[],
  tasks: [{ id: 'task-1' }] as unknown[],
}))

vi.mock('../../../../packages/apis/src/domainFacades', () => ({
  approvalTaskService: {
    listStarted: vi.fn(async () => {
      H.listStartedCalls += 1
      return { type: 'success', data: H.works, count: H.works.length }
    }),
    listTaskByWork: vi.fn(async (id: string) => {
      H.listTaskByWork.push(id)
      return { type: 'success', data: H.tasks }
    }),
    urgeTask: vi.fn(async (id: string) => {
      H.urgeTask.push(id)
      return { type: 'success', data: {} }
    }),
    retractTasks: vi.fn(async () => ({ type: 'success', data: {} })),
    terminateWork: vi.fn(async () => ({ type: 'success', data: {} })),
    addCcPersons: vi.fn(async () => ({ type: 'success', data: {} })),
  },
  orgPersonService: {
    getPersonDetail: vi.fn(async () => ({ type: 'success', data: {} })),
    searchPeople: vi.fn(async () => ({ type: 'success', data: [] })),
  },
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: { queryFn: () => Promise<unknown> }) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    const isError = ref(false)
    Promise.resolve(opts.queryFn())
      .then((v: unknown) => {
        data.value = v
      })
      .catch((e: unknown) => {
        error.value = e
        isError.value = true
      })
    return { data, error, isLoading, isError, refetch: () => {} }
  },
  useQueryClient: () => ({
    invalidateQueries: () => {
      H.invalidated += 1
    },
  }),
}))

vi.mock('vue-router', () => ({
  useRouter: () => ({ push: (target: string) => H.pushed.push(target) }),
}))

async function mountStarted() {
  const { default: StartedWorkView } = await import('./StartedWorkView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(StartedWorkView)
  app.mount(host)
  await nextTick()
  await new Promise((r) => setTimeout(r, 0))
  await nextTick()
  return {
    host,
    unmount: () => {
      app.unmount()
      host.remove()
    },
  }
}

const row = (id: string, activity = 'custom-node') => ({
  id,
  title: `事项 ${id}`,
  processName: '流程',
  currentActivity: activity,
  status: 'running',
})

describe('R35 行为：started 列表真消费 / 节点取值 / 催办真触发', () => {
  beforeEach(() => {
    H.works = []
    H.listStartedCalls = 0
    H.listTaskByWork = []
    H.urgeTask = []
    H.invalidated = 0
    H.pushed = []
    H.tasks = [{ id: 'task-1' }]
  })

  it('列表：门面被调用一次，行按数据渲染（v-for 真消费）', async () => {
    H.works = [row('w-1'), row('w-2')]
    const { host, unmount } = await mountStarted()
    expect(H.listStartedCalls).toBe(1)
    const rows = host.querySelectorAll('[data-testid="started-work-row"]')
    expect(rows.length).toBe(2)
    expect(host.textContent).toContain('事项 w-1')
    unmount()
  })

  it('当前节点：已知 token 中文化、未知 token 诚实占位', async () => {
    H.works = [row('w-3', 'start'), row('w-3b', 'custom-node')]
    const { host, unmount } = await mountStarted()
    const nodes = host.querySelectorAll('[data-testid="started-work-node"]')
    expect(nodes[0]?.textContent).toContain('起始环节')
    expect(nodes[1]?.textContent).toContain('—')
    unmount()
  })

  it('催办按钮：点击真进入确认流程（状态面板出现待确认文案）', async () => {
    H.works = [row('w-4')]
    const { host, unmount } = await mountStarted()
    const urge = host.querySelector(
      'button[aria-label^="催办"]',
    ) as HTMLButtonElement | null
    expect(urge).not.toBeNull()
    urge!.click()
    await nextTick()
    expect(host.textContent).toContain('催办待确认（服务端未确认）')
    unmount()
  })

  it('真视图锚点：五个 data-testid 在挂载后的 DOM 里都在', async () => {
    H.works = [row('w-anchor')]
    const { host, unmount } = await mountStarted()
    const html = host.innerHTML
    for (const anchor of [
      'started-work-view',
      'started-work-list',
      'started-work-row',
      'started-work-node',
      'started-work-urge',
    ]) {
      expect(html, `锚点缺失 ${anchor}`).toContain(`data-testid="${anchor}"`)
    }
    unmount()
  })

  it('催办确认：消费 tasks[0].id 调 urgeTask', async () => {
    H.works = [row('w-5')]
    const { host, unmount } = await mountStarted()
    ;(host.querySelector('button[aria-label^="催办"]') as HTMLButtonElement).click()
    await nextTick()
    const confirm = [...host.querySelectorAll('button')].find((b) =>
      b.textContent?.includes('确认催办'),
    ) as HTMLButtonElement | undefined
    expect(confirm).not.toBeUndefined()
    confirm!.click()
    await new Promise((r) => setTimeout(r, 20))
    await nextTick()
    expect(H.listTaskByWork).toEqual(['w-5'])
    expect(H.urgeTask).toEqual(['task-1'])
    unmount()
  })

  it('催办空结果：诚实提示，不报成功', async () => {
    H.works = [row('w-6')]
    H.tasks = []
    const { host, unmount } = await mountStarted()
    ;(host.querySelector('button[aria-label^="催办"]') as HTMLButtonElement).click()
    await nextTick()
    const confirm = [...host.querySelectorAll('button')].find((b) =>
      b.textContent?.includes('确认催办'),
    ) as HTMLButtonElement | undefined
    confirm!.click()
    await new Promise((r) => setTimeout(r, 20))
    await nextTick()
    expect(host.textContent).toContain('未找到可催办的当前任务节点')
    unmount()
  })
})
