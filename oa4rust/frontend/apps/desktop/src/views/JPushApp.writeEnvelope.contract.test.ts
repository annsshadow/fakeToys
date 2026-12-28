// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom

import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ verb: string; path: string; body?: unknown }>,
  writeResp: { type: 'success', data: {} } as Record<string, unknown>,
  confirm: true,
  devices: [] as Array<Record<string, unknown>>,
  successes: [] as string[],
  errors: [] as string[],
}))

vi.mock('@oa4rust/sdk', () => {
  const record = (verb: string) => (path: string, body?: unknown) => {
    H.calls.push({ verb, path, body })
    return Promise.resolve(H.writeResp)
  }
  class ApiError extends Error {
    status: number
    payload: unknown
    constructor(message: string, status = 0, payload?: unknown) {
      super(message)
      this.name = 'ApiError'
      this.status = status
      this.payload = payload
    }
  }
  const extractErrorMessage = (payload: unknown): string => {
    if (!payload || typeof payload !== 'object') return ''
    const value = payload as { message?: unknown; prompt?: unknown }
    return typeof value.message === 'string' ? value.message : typeof value.prompt === 'string' ? value.prompt : ''
  }
  return {
    ApiError,
    extractErrorMessage,
    api: {
      get: (path: string) => {
        H.calls.push({ verb: 'get', path })
        if (path.includes('device/list')) return Promise.resolve({ type: 'success', data: H.devices })
        return Promise.resolve({ type: 'success', data: [] })
      },
      post: record('post'),
      put: record('put'),
      delete: record('delete'),
      upload: record('upload'),
    },
    useSession: () => ({
      state: { user: { name: '管理员', roles: ['admin'], roleList: ['admin'] } },
    }),
  }
})

vi.mock('../utils/toast', () => ({
  confirmMsg: async () => H.confirm,
  toast: {
    success: (message: string) => H.successes.push(String(message)),
    error: (message: string) => H.errors.push(String(message)),
    info: () => {},
  },
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: { queryFn: () => Promise<unknown> }) => {
    const data = { value: null as unknown }
    Promise.resolve()
      .then(() => opts.queryFn())
      .then((value) => {
        data.value = value
      })
      .catch(() => {})
    return { data, error: { value: null }, isLoading: { value: false }, isError: { value: false }, refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
  useMutation: (opts: { mutationFn: (...a: unknown[]) => Promise<unknown> }) => ({
    mutate: (...a: unknown[]) => void opts.mutationFn(...a),
    mutateAsync: (...a: unknown[]) => opts.mutationFn(...a),
    isPending: { value: false },
  }),
}))

vi.mock('vue-router', () => ({
  useRouter: () => ({ push: () => {} }),
  useRoute: () => ({ query: {}, params: {} }),
}))

// jsdom 环境里全局 URL 是 jsdom 的实现，node:fs 不接受它作为路径；用 fileURLToPath 解析字符串，
// 同时避免依赖 process.cwd()（全量测试从 apps/desktop 起跑时旧兜底路径会重复拼接）。
const source = readFileSync(path.join(path.dirname(fileURLToPath(import.meta.url)), 'JPushApp.vue'), 'utf8')

const AsyncFn = Object.getPrototypeOf(async () => {}).constructor as any
const BT = String.fromCharCode(96)

function stripTs(s: string): string {
  return s
    .replace(/\s+as\s+any\b/g, '')
    .replace(/:\s*any\b/g, '')
    .replace(/:\s*string\b/g, '')
    .replace(/:\s*boolean\b/g, '')
    .replace(/:\s*number\b/g, '')
}

function bodyOf(sig: string): string {
  const idx = source.indexOf(sig)
  if (idx < 0) throw new Error(`sig not found: ${sig}`)
  let i = idx + sig.length
  while (i < source.length && source[i] !== '{') i++
  if (i >= source.length) throw new Error(`no body: ${sig}`)
  const start = i
  let depth = 0
  let quote = ''
  let esc = false
  for (; i < source.length; i++) {
    const c = source[i]
    if (quote) {
      if (esc) {
        esc = false
        continue
      }
      if (c === '\\') {
        esc = true
        continue
      }
      if (c === quote) quote = ''
      continue
    }
    if (c === "'" || c === '"' || c === BT) {
      quote = c
      continue
    }
    if (c === '{') depth++
    else if (c === '}') {
      depth--
      if (depth === 0) return source.slice(start, i + 1)
    }
  }
  throw new Error(`unbalanced: ${sig}`)
}

function helper(): (r: any) => boolean {
  if (source.indexOf('function jpushWriteSucceeded') < 0) return (() => false) as any
  return new Function('resp', stripTs(bodyOf('function jpushWriteSucceeded'))) as any
}

function stubs(resp: any, confirm = true) {
  const success: string[] = []
  const errors: string[] = []
  const infos: string[] = []
  const writes: string[] = []
  const record = (entry: string) => {
    return async (...args: any[]) => {
      writes.push(args.length ? `${entry} ${args.map((a) => (typeof a === 'string' ? a : JSON.stringify(a))).join(' ')}` : entry)
      return resp
    }
  }
  const jpushService = {
    createPush: record('POST /jpush/create'),
    savePush: record('POST /jpush/save/'),
    deletePush: record('POST /jpush/delete/'),
    bindDevice: record('POST /jpush_assemble_control/device/bind'),
    unbindAllPersonDevices: record('POST /jpush_assemble_control/device/admin/unbind/all/person'),
    unbindDevice: record('DELETE /jpush_assemble_control/device/unbind/'),
    registerCoreDevice: record('POST /jpush/core/entity/device/create'),
    deleteCoreDevice: record('DELETE /jpush/core/entity/device/'),
    sendMessage: record('POST /jpush_assemble_control/message/send'),
    sendTestMessage: record('POST /jpush_assemble_control/message/test/send'),
    unbindNew: record('GET /jpush_assemble_control/device/unbind/new/'),
    getPushTypeConfig: record('GET /jpush_assemble_control/device/config/push/type'),
    sendWxTemplateTest: record('POST /mpweixin/menu/test/send/to/'),
    bindControlDevice: record('POST /jpush/assemble/control/device/bind'),
  }
  const toast = {
    success: (m: string) => {
      success.push(String(m))
    },
    error: (m: string) => {
      errors.push(String(m))
    },
    info: (m: string) => {
      infos.push(String(m))
    },
  }
  const confirmMsg = async (_m: string) => confirm
  const prompt = (_m: string, _d?: string) => 'R395-X'
  return { success, errors, infos, writes, jpushService, toast, confirmMsg, prompt }
}

async function runWrite(op: string, resp: any, confirm = true) {
  const s = stubs(resp, confirm)
  const fn = new AsyncFn(
    'op',
    'jpushService',
    'toast',
    'confirmMsg',
    'jpushPrompt',
    'jpushWriteSucceeded',
    stripTs(bodyOf('async function jpushWrite(')),
  )
  await fn(op, s.jpushService, s.toast, s.confirmMsg, s.prompt, helper())
  return s
}

async function runUnbind(resp: any) {
  const s = stubs(resp)
  const fn = new AsyncFn(
    'jpushService',
    'toast',
    'jpushPrompt',
    'jpushWriteSucceeded',
    stripTs(bodyOf('async function jpushUnbindNew(')),
  )
  await fn(s.jpushService, s.toast, s.prompt, helper())
  return s
}

async function runWx(resp: any) {
  const s = stubs(resp)
  const wxForm = { value: { person: 'p', templateId: 't', content: 'c' } }
  const fn = new AsyncFn('jpushService', 'toast', 'wxForm', 'jpushWriteSucceeded', stripTs(bodyOf('async function sendWxTest(')))
  await fn(s.jpushService, s.toast, wxForm, helper())
  return s
}

async function runCtrl(resp: any) {
  const s = stubs(resp)
  const fn = new AsyncFn(
    '_op',
    'jpushService',
    'toast',
    'jpushPrompt',
    'jpushWriteSucceeded',
    stripTs(bodyOf('async function jpushCtrlWrite(')),
  )
  await fn('ctrlBind', s.jpushService, s.toast, s.prompt, helper())
  return s
}

async function runDel(resp: any, confirm = true) {
  const s = stubs(resp, confirm)
  const devices = { value: [{ id: 1 }, { id: 2 }] }
  const d = { id: 1, alias: 'dev1' }
  const fn = new AsyncFn(
    'd',
    'jpushService',
    'toast',
    'confirmMsg',
    'devices',
    'jpushWriteSucceeded',
    'deviceLabel',
    stripTs(bodyOf('async function delDevice(')),
  )
  await fn(d, s.jpushService, s.toast, s.confirmMsg, devices, helper(), (x: any) => String(x?.token ?? x?.id ?? ''))
  return { ...s, devices }
}

describe('jpushWriteSucceeded 信封判定', () => {
  it('type:error 判失败', () => {
    expect(helper()({ type: 'error', message: 'x' })).toBe(false)
  })
  it('success:false 判失败', () => {
    expect(helper()({ type: 'success', success: false })).toBe(false)
  })
  it('type:success 判成功', () => {
    expect(helper()({ type: 'success', data: {} })).toBe(true)
  })
  it('type:success + data:{} 无权威bool 判成功', () => {
    expect(helper()({ type: 'success', data: { id: 1 } })).toBe(true)
  })
  it('type缺省且success非false 判成功', () => {
    expect(helper()({ data: {} })).toBe(true)
  })
  it('null/undefined/非对象 判失败', () => {
    expect(helper()(null)).toBe(false)
    expect(helper()(undefined)).toBe(false)
    expect(helper()('x')).toBe(false)
  })
})

describe('jpushWrite 十分支写链', () => {
  const ops = [
    'jpushCreate',
    'jpushSave',
    'jpushDelete',
    'deviceBind',
    'deviceUnbindAll',
    'deviceUnbind',
    'deviceRegister',
    'messageSend',
    'messageTest',
    'coreDeviceDelete',
  ]
  for (const op of ops) {
    it(`分支 ${op} type:error 不弹成功且透传message`, async () => {
      const s = await runWrite(op, { type: 'error', message: `R395后端拒绝:${op}` })
      expect(s.success).toEqual([])
      expect(s.errors.join(' ')).toContain(`R395后端拒绝:${op}`)
    })
  }
  it('jpushSave success:false 不弹成功', async () => {
    const s = await runWrite('jpushSave', { type: 'success', success: false, message: 'R395-save-false' })
    expect(s.success).toEqual([])
    expect(s.errors.join(' ')).toContain('R395-save-false')
  })
  it('jpushSave type:success 保留原成功提示', async () => {
    const s = await runWrite('jpushSave', { type: 'success', data: {} })
    expect(s.success.some((m) => m.indexOf('推送操作已提交') >= 0)).toBe(true)
    expect(s.errors).toEqual([])
  })
  it('jpushDelete confirm取消零写', async () => {
    const s = await runWrite('jpushDelete', { type: 'success' }, false)
    expect(s.writes.length).toBe(0)
    expect(s.success).toEqual([])
  })
})

describe('jpushUnbindNew 新版解绑(GET写语义)', () => {
  it('type:error 不弹成功且透传message', async () => {
    const s = await runUnbind({ type: 'error', message: 'R395解绑被拒' })
    expect(s.success).toEqual([])
    expect(s.errors.join(' ')).toContain('R395解绑被拒')
  })
  it('type:success 保留原成功提示', async () => {
    const s = await runUnbind({ type: 'success', data: {} })
    expect(s.success.some((m) => m.indexOf('设备已解绑') >= 0)).toBe(true)
    expect(s.errors).toEqual([])
  })
})

describe('jpushCtrlWrite 控制域写链', () => {
  it('type:error 不弹成功', async () => {
    const s = await runCtrl({ type: 'error', message: 'R395控制被拒' })
    expect(s.success).toEqual([])
    expect(s.errors.join(' ')).toContain('R395控制被拒')
  })
  it('type:success 保留原成功提示', async () => {
    const s = await runCtrl({ type: 'success', data: {} })
    expect(s.success.some((m) => m.indexOf('控制操作已提交') >= 0)).toBe(true)
  })
})

describe('sendWxTest 微信测试发送', () => {
  it('type:error 不得提示已受理/已入队', async () => {
    const s = await runWx({ type: 'error', message: 'R395微信被拒' })
    expect(s.success).toEqual([])
    expect(s.errors.join(' ')).toContain('R395微信被拒')
  })
  it('type:success + accepted 提示已入队', async () => {
    const s = await runWx({ type: 'success', data: { accepted: true } })
    expect(s.success.join(' ')).toContain('已入队')
  })
  it('type:success + 无flags 提示已受理', async () => {
    const s = await runWx({ type: 'success', data: {} })
    expect(s.success.join(' ')).toContain('已受理')
  })
})

describe('delDevice 删除设备', () => {
  it('type:error 不删本地行且透传message', async () => {
    const s = await runDel({ type: 'error', message: 'R395删设备被拒' })
    expect(s.devices.value.length).toBe(2)
    expect(s.success).toEqual([])
    expect(s.errors.join(' ')).toContain('R395删设备被拒')
  })
  it('type:success 才删本地行', async () => {
    const s = await runDel({ type: 'success', data: {} })
    expect(s.devices.value.length).toBe(1)
  })
  it('confirm取消零写不删行', async () => {
    const s = await runDel({ type: 'success' }, false)
    expect(s.writes.length).toBe(0)
    expect(s.devices.value.length).toBe(2)
  })
})

// ── t736：以下为真挂载行为断言 ─────────────────────────────────────────────
//
// 上面几组保留的理由（逐条）：它们从 SFC 切出**真实函数体**再执行，覆盖的是
// 「十条操作分支各自的 URL / 提示字段」以及 envelope 判定的防御性输入
// （null / 非对象 / 缺 type）。逐支挂载要驱动每条操作自己的 FormDialog 或提示序列；
// 而它们共享的 envelope 后果（成功/失败提示）已由下面的挂载用例在真实 UI 上覆盖。

async function mountJpush(): Promise<{ host: HTMLElement; unmount: () => void }> {
  const { default: View } = await import('./JPushApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  await new Promise((r) => setTimeout(r, 30))
  await nextTick()
  return { host, unmount: () => { app.unmount(); host.remove() } }
}

function clickButton(host: HTMLElement, text: string): void {
  const button = Array.from(host.querySelectorAll('button')).find((node) =>
    (node.textContent ?? '').includes(text),
  ) as HTMLButtonElement | undefined
  if (!button) throw new Error('找不到按钮: ' + text)
  button.click()
}

async function settle(ms = 10): Promise<void> {
  await new Promise((r) => setTimeout(r, ms))
  await nextTick()
}

describe('JPushApp 写回执的产品后果（挂载行为）', () => {
  beforeEach(() => {
    H.calls = []
    H.writeResp = { type: 'success', data: {} }
    H.confirm = true
    H.devices = []
    H.successes = []
    H.errors = []
    document.body.innerHTML = ''
  })

  it('type:error：不弹成功，错误里是服务端原文', async () => {
    H.writeResp = { type: 'error', message: 'R395后端拒绝' }
    const { host, unmount } = await mountJpush()
    try {
      clickButton(host, '解绑全部')
      await settle()
      expect(H.successes).toEqual([])
      expect(H.errors.join(' ')).toContain('R395后端拒绝')
    } finally {
      unmount()
    }
  })

  it('type:success：弹成功', async () => {
    const { host, unmount } = await mountJpush()
    try {
      clickButton(host, '解绑全部')
      await settle()
      expect(H.successes.length).toBeGreaterThan(0)
      expect(H.errors).toEqual([])
    } finally {
      unmount()
    }
  })

  it('删除设备：确认后成功才删行；失败保留；取消零请求', async () => {
    H.devices = [{ id: 'd-1', platform: 'h5', token: 'tok-1' }]
    const { host, unmount } = await mountJpush()
    try {
      const deleteBtn = () =>
        Array.from(host.querySelectorAll('.jpush-item .jpush-btn--danger')).find((node) =>
          (node.textContent ?? '').includes('删除'),
        ) as HTMLButtonElement

      H.confirm = false
      deleteBtn().click()
      await settle()
      expect(H.calls.filter((c) => c.verb === 'delete'), '取消后仍发了删除').toEqual([])

      H.confirm = true
      H.writeResp = { type: 'error', message: '删除被拒' }
      deleteBtn().click()
      await settle()
      expect(host.querySelectorAll('.jpush-item').length, '失败却删了行').toBe(1)
      expect(H.errors.join(' ')).toContain('删除被拒')

      H.writeResp = { type: 'success', data: {} }
      deleteBtn().click()
      await settle()
      expect(H.calls.some((c) => c.verb === 'delete' && c.path.includes('/jpush/core/entity/device/d-1'))).toBe(true)
      expect(host.querySelectorAll('.jpush-item').length, '成功后没删行').toBe(0)
    } finally {
      unmount()
    }
  })

  it('微信测试：accepted 提示已入队、无 flags 提示已受理、error 两样都不提示', async () => {
    const { host, unmount } = await mountJpush()
    try {
      clickButton(host, '微信模板测试')
      await settle()
      const fill = (label: string, value: string) => {
        const input = host.querySelector(`input[aria-label="${label}"]`) as HTMLInputElement
        input.value = value
        input.dispatchEvent(new Event('input'))
      }
      fill('目标人员 unique', 'p')
      fill('模板 ID', 't')
      fill('发送内容', 'c')

      H.writeResp = { type: 'success', data: { accepted: true } }
      clickButton(host, '发送测试')
      await settle()
      expect(H.calls.some((c) => c.verb === 'post' && c.path === '/mpweixin/menu/test/send/to/p')).toBe(true)
      expect(H.successes.join(' ')).toContain('已入队')

      H.successes = []
      H.writeResp = { type: 'success', data: {} }
      clickButton(host, '发送测试')
      await settle()
      expect(H.successes.join(' ')).toContain('已受理')

      H.successes = []
      H.errors = []
      H.writeResp = { type: 'error', message: '微信被拒' }
      clickButton(host, '发送测试')
      await settle()
      expect(H.successes.join(' ')).not.toMatch(/已入队|已受理/)
      expect(H.errors.join(' ')).toContain('微信被拒')
    } finally {
      unmount()
    }
  })
})
