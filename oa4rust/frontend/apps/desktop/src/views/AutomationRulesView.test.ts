// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t1002 · 自动化规则管理视图（真挂载）。
 *
 * 断言的是运行时行为而不是源码文本：列表渲染、创建成功后重新拉取、
 * 后端 400 字段错误原文、删除确认（取消不发请求）、非 admin 不渲染。
 * 门面与登录态在模块边界 mock，视图本身完整挂载。
 */
// @vitest-environment jsdom
import { createApp, nextTick } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  rules: [] as Array<Record<string, unknown>>,
  masterEnabled: true,
  listCalls: 0,
  creates: [] as Array<Record<string, unknown>>,
  updates: [] as Array<{ id: number; body: unknown }>,
  deletes: [] as number[],
  switchCalls: [] as boolean[],
  switchError: null as Error | null,
  createError: null as Error | null,
  roles: ['admin'] as string[],
  toast: [] as string[],
}))

vi.mock('../../../../packages/apis/src/domainFacades', () => ({
  approvalTaskService: {
    listAutomationRules: () => {
      H.listCalls += 1
      return Promise.resolve({ type: 'success', data: { enabled: H.masterEnabled, rules: H.rules } })
    },
    createAutomationRule: (body: Record<string, unknown>) => {
      H.creates.push(body)
      return H.createError ? Promise.reject(H.createError) : Promise.resolve({ type: 'success', data: {} })
    },
    updateAutomationRule: (id: number, body: unknown) => {
      H.updates.push({ id, body })
      return Promise.resolve({ type: 'success', data: {} })
    },
    deleteAutomationRule: (id: number) => {
      H.deletes.push(id)
      return Promise.resolve({ type: 'success', data: { id } })
    },
    setAutomationEnabled: (enabled: boolean) => {
      H.switchCalls.push(enabled)
      if (H.switchError) return Promise.reject(H.switchError)
      H.masterEnabled = enabled
      return Promise.resolve({ type: 'success', data: { enabled } })
    },
  },
}))

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { roles: H.roles } } }),
}))

vi.mock('../utils/toast', () => ({
  toast: {
    success: (m: string) => H.toast.push('success:' + m),
    error: (m: string) => H.toast.push('error:' + m),
  },
}))

const RULES = [
  { id: 1, name: '规则甲', enabled: true, event: 'task_completed', action: 'webhook', action_config: { url: 'https://a.example/hook' } },
  { id: 2, name: '规则乙', enabled: false, event: 'task_completed', action: 'message', action_config: { title: '提醒' } },
]

async function flush(): Promise<void> {
  for (let i = 0; i < 40; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

async function mount(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./AutomationRulesView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  await flush()
  return { host, app }
}

function setValue(el: HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement, value: string): void {
  el.value = value
  el.dispatchEvent(new Event('input'))
  el.dispatchEvent(new Event('change'))
}

function form(host: HTMLElement): HTMLFormElement {
  const el = host.querySelector('[data-testid="automation-rule-form"]') as HTMLFormElement | null
  if (!el) throw new Error('表单未渲染')
  return el
}

beforeEach(() => {
  H.rules = []
  H.masterEnabled = true
  H.listCalls = 0
  H.creates = []
  H.updates = []
  H.deletes = []
  H.switchCalls = []
  H.switchError = null
  H.createError = null
  H.roles = ['admin']
  H.toast = []
  document.body.innerHTML = ''
})

describe('AutomationRulesView（t1002）', () => {
  it('① 列表渲染：规则行、动作描述与启用状态', async () => {
    H.rules = RULES
    const { host, app } = await mount()
    const rows = host.querySelectorAll('[data-testid="automation-rule-row"]')
    expect(rows.length).toBe(2)
    const text = host.textContent ?? ''
    expect(text).toContain('规则甲')
    expect(text).toContain('webhook → https://a.example/hook')
    expect(text).toContain('已启用')
    expect(text).toContain('已停用')
    expect(text).toContain('message：提醒')
    app.unmount()
    host.remove()
  })

  it('② 创建成功后重新拉取列表', async () => {
    H.rules = RULES
    const { host, app } = await mount()
    expect(H.listCalls).toBe(1)
    ;(host.querySelector('[data-testid="automation-create-entry"]') as HTMLButtonElement).click()
    await flush()
    setValue(host.querySelector('#automation-name') as HTMLInputElement, '新规则')
    setValue(host.querySelector('#automation-url') as HTMLInputElement, 'https://x.example/h')
    form(host).dispatchEvent(new Event('submit', { cancelable: true }))
    await flush()
    expect(H.creates).toEqual([
      { name: '新规则', event_type: 'task_completed', action_type: 'webhook', action_config: { url: 'https://x.example/h' } },
    ])
    expect(H.listCalls, '创建成功后必须重新拉取').toBe(2)
    app.unmount()
    host.remove()
  })

  it('③ 后端 400 字段错误原文显示在 role=alert，表单保持打开', async () => {
    H.createError = new Error('name: 已存在')
    const { host, app } = await mount()
    ;(host.querySelector('[data-testid="automation-create-entry"]') as HTMLButtonElement).click()
    await flush()
    setValue(host.querySelector('#automation-name') as HTMLInputElement, '重复规则')
    form(host).dispatchEvent(new Event('submit', { cancelable: true }))
    await flush()
    const error = host.querySelector('[data-testid="automation-form-error"]')
    expect(error, '400 原文必须显示').not.toBeNull()
    expect(error?.getAttribute('role')).toBe('alert')
    expect(error?.textContent).toContain('name: 已存在')
    expect(host.querySelector('[data-testid="automation-rule-form"]'), '失败不得关闭表单').not.toBeNull()
    app.unmount()
    host.remove()
  })

  it('④ 删除先确认：取消不发请求，确认只发一次并刷新', async () => {
    H.rules = [RULES[0]]
    const { host, app } = await mount()
    ;(host.querySelector('button[aria-label^="删除规则"]') as HTMLButtonElement).click()
    await flush()
    const dialog = host.querySelector('.o2-dialog') as HTMLElement | null
    expect(dialog, '必须弹出确认框').not.toBeNull()
    ;(dialog!.querySelector('.o2-btn--ghost') as HTMLButtonElement).click()
    await flush()
    expect(H.deletes, '取消不得发请求').toEqual([])
    expect(host.querySelector('.o2-dialog')).toBeNull()

    ;(host.querySelector('button[aria-label^="删除规则"]') as HTMLButtonElement).click()
    await flush()
    ;(host.querySelector('.o2-dialog .o2-btn--danger') as HTMLButtonElement).click()
    await flush()
    expect(H.deletes).toEqual([1])
    expect(H.listCalls).toBe(2)
    app.unmount()
    host.remove()
  })

  it('⑤ 非 admin 不渲染管理界面', async () => {
    H.roles = []
    H.rules = RULES
    const { host, app } = await mount()
    expect(host.querySelector('[data-testid="automation-rule-table"]')).toBeNull()
    expect(host.querySelector('[data-testid="automation-create-entry"]')).toBeNull()
    expect(host.textContent).toContain('仅管理员可访问')
    app.unmount()
    host.remove()
  })

  it('⑥ 不提供无效的「进程内总开关」展示或交互（t18）', async () => {
    H.rules = RULES
    const { host, app } = await mount()
    const text = host.textContent ?? ''
    // 该 flag 不参与投递判断（approval_automation.rs 仅展示处读取），
    // 保留「总开关」展示/按钮会误导用户以为存在全局开关。
    expect(text, '不得展示进程内总开关字样').not.toContain('进程内总开关')
    expect(host.querySelector('.ar-master'), '不得保留总开关展示元素').toBeNull()
    expect(host.querySelector('[data-testid*="master" i]'), '不得提供总开关交互控件').toBeNull()
    expect(
      Array.from(host.querySelectorAll('button, input, select')).some((el) =>
        (el.getAttribute('aria-label') ?? '').includes('总开关'),
      ),
      '不得提供总开关交互控件',
    ).toBe(false)
    app.unmount()
    host.remove()
  })

  it('⑦ 真全局开关：反映后端状态，点击切换并重新拉取（t21）', async () => {
    H.rules = RULES
    H.masterEnabled = false
    const { host, app } = await mount()
    const toggle = host.querySelector('[data-testid="automation-global-switch"]') as HTMLButtonElement | null
    expect(toggle, '必须渲染可操作的全局开关').not.toBeNull()
    expect(host.textContent, '开关必须反映后端关闭态').toContain('已停用')
    expect(host.textContent, '关闭态必须给出语义提示').toContain('不会再触发')
    toggle!.click()
    await flush()
    expect(H.switchCalls, '点击必须以目标值调用后端一次').toEqual([true])
    expect(host.textContent).toContain('已启用')
    expect(H.listCalls, '切换成功后必须重新拉取').toBe(2)
    expect(H.toast).toContain('success:全局自动化已开启')
    app.unmount()
    host.remove()
  })

  it('⑧ 全局开关切换失败：报错且不改状态（t21）', async () => {
    H.rules = RULES
    H.masterEnabled = true
    H.switchError = new Error('网络异常')
    const { host, app } = await mount()
    const toggle = host.querySelector('[data-testid="automation-global-switch"]') as HTMLButtonElement
    toggle.click()
    await flush()
    expect(H.switchCalls).toEqual([false])
    expect(H.toast).toContain('error:网络异常')
    expect(host.textContent, '失败后状态不变').toContain('已启用')
    app.unmount()
    host.remove()
  })

})
