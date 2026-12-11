// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * t83 契约：H5「我的」个人资料自助编辑。
 * 静态钉 authApi 两方法的方法/路径字面量并确认既有 6 个方法未被改动；
 * 运行时经 esbuild + vm 真执行 dirtyProfileFields 与 saveProfile，钉
 * 「只提交脏字段」「空串即清空」「失败显后端原文」；端点与脏字段判定各带变异体反证。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { describe, expect, it } from 'vitest'

const here = path.dirname(fileURLToPath(import.meta.url))
const pageSrc = readFileSync(path.join(here, 'mine.vue'), 'utf8')
const servicesSrc = readFileSync(path.join(here, '../../services/index.ts'), 'utf8')

function scriptBody(): string {
  const open = pageSrc.indexOf('>', pageSrc.indexOf('<script setup'))
  const close = pageSrc.indexOf('</script>', open)
  return pageSrc.slice(open + 1, close)
}

/** 从真实源码切出一个顶层函数（按花括号深度收支，回到 0 即止）。 */
function extractFn(body: string, signature: string): string {
  const start = body.indexOf(signature)
  expect(start, '未找到 ' + signature).toBeGreaterThan(-1)
  const lines = body.slice(start).split('\n')
  let depth = 0
  const out: string[] = []
  for (const line of lines) {
    out.push(line)
    for (const ch of line) {
      if (ch === '{') depth += 1
      else if (ch === '}') depth -= 1
    }
    if (out.length > 1 && depth === 0) break
  }
  return out.join('\n')
}

interface ProfileRefs {
  profileOriginal: { value: { name: string; mobile: string; email: string } }
  profileForm: { value: { name: string; mobile: string; email: string } }
  profileSaving: { value: boolean }
  profileError: { value: string }
  profileOpen: { value: boolean }
}

async function profileHarness(opts: { dirtyMutate?: (src: string) => string } = {}) {
  const body = scriptBody()
  let dirtySrc = extractFn(body, 'function dirtyProfileFields')
  if (opts.dirtyMutate) dirtySrc = opts.dirtyMutate(dirtySrc)
  const saveSrc = extractFn(body, 'async function saveProfile')
  const snippet = (
    await transformWithEsbuild(dirtySrc + '\n' + saveSrc, 't83-profile.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  const refs: ProfileRefs = {
    profileOriginal: { value: { name: '', mobile: '', email: '' } },
    profileForm: { value: { name: '', mobile: '', email: '' } },
    profileSaving: { value: false },
    profileError: { value: '' },
    profileOpen: { value: true },
  }
  const updateCalls: Record<string, string>[] = []
  const initCalls: boolean[] = []
  const notices: string[] = []
  let updateImpl: (data: Record<string, string>) => Promise<unknown> = async () => ({ type: 'success' })
  const sandbox: Record<string, any> = {
    exports: {},
    module: { exports: {} },
    ...refs,
    authApi: {
      updateProfile: (data: Record<string, string>) => {
        updateCalls.push(data)
        return updateImpl(data)
      },
    },
    session: {
      init: async (force: boolean) => {
        initCalls.push(force)
      },
    },
    refreshGroups: () => {},
    feedback: {
      success: (text: string) => {
        notices.push(text)
      },
    },
  }
  vm.createContext(sandbox)
  new vm.Script(snippet + '\nmodule.exports = { dirtyProfileFields, saveProfile }').runInContext(sandbox)
  // 页面代码与 ApiError 在真实运行中同处一个 realm；测试里跨 vm 边界抛错必须用该 realm 的 Error 构造，
  // 否则 e instanceof Error 为 false，测到的就不是生产行为。
  const makeError = vm.runInContext('(message) => new Error(message)', sandbox) as (message: string) => Error
  return {
    dirtyProfileFields: sandbox.module.exports.dirtyProfileFields as () => Record<string, string>,
    saveProfile: sandbox.module.exports.saveProfile as () => Promise<void>,
    refs,
    updateCalls,
    initCalls,
    notices,
    makeError,
    setUpdateImpl: (impl: (data: Record<string, string>) => Promise<unknown>) => {
      updateImpl = impl
    },
  }
}

function checkAuthEndpoints(src: string): void {
  expect(src).toMatch(/info: \(\) => mapi\.get<[^\n]*\('\/personal\/info'\)/)
  expect(src).toMatch(/updateProfile: \(data: \{[^\n]*\}\) =>\s*\n\s*mapi\.put<never>\('\/personal\/update', data\)/)
  for (const p of [
    '/authentication/login',
    '/authentication/logout',
    '/authentication/who',
    '/authentication/refresh',
    '/authentication/captcha',
    '/person/password',
  ]) {
    expect(src, '既有方法不得被改动: ' + p).toContain(p)
  }
}

const BASE = { name: '张三', mobile: '13900000000', email: 'a@b.c' }

describe('authApi 自助资料端点', () => {
  it('info 走 GET /personal/info，updateProfile 走 PUT /personal/update', () => {
    checkAuthEndpoints(servicesSrc)
  })

  it('反证：把 updateProfile 的路径改成 /personal/info 后必须失败', () => {
    expect(() => checkAuthEndpoints(servicesSrc.replace("'/personal/update'", "'/personal/info'"))).toThrow()
  })
})

describe('mine.vue 编辑资料入口', () => {
  it('入口是可键盘可达的伪按钮，表单只在 profileOpen 时渲染', () => {
    expect(pageSrc).toMatch(
      /role="button" tabindex="0" aria-label="编辑资料" @tap="toggleProfileEdit" @keydown\.enter="toggleProfileEdit" @keydown\.space\.prevent="toggleProfileEdit"/,
    )
    expect(pageSrc).toContain('<view v-if="profileOpen" class="card profile-card" role="form" aria-label="编辑个人资料">')
    expect(pageSrc).toContain(':disabled="profileSaving || !profileDirty"')
  })

  it('UI 明确说明留空即清空', () => {
    expect(pageSrc).toContain('留空表示清除')
    expect(pageSrc).toContain('留空并保存表示清除该字段')
  })

  it('档案区仍按名读取会话字段（R12 既有行表达式不动）', () => {
    const profile = pageSrc.slice(pageSrc.indexOf('aria-label="我的档案"'), pageSrc.indexOf('aria-label="快捷设置"'))
    expect(profile).toContain('session.user?.email')
    expect(profile).toContain('session.user?.mobile')
    expect(profile).toContain('groups.join')
  })
})

describe('dirtyProfileFields 只提交脏字段', () => {
  it('未改字段不进补丁', async () => {
    const h = await profileHarness()
    h.refs.profileOriginal.value = { ...BASE }
    h.refs.profileForm.value = { ...BASE, mobile: '13800138000' }
    expect(h.dirtyProfileFields()).toEqual({ mobile: '13800138000' })
  })

  it('空串被保留为「清空」语义而不是被丢弃', async () => {
    const h = await profileHarness()
    h.refs.profileOriginal.value = { ...BASE }
    h.refs.profileForm.value = { ...BASE, mobile: '' }
    expect(h.dirtyProfileFields()).toEqual({ mobile: '' })
  })

  it('未改动时补丁为空', async () => {
    const h = await profileHarness()
    h.refs.profileOriginal.value = { ...BASE }
    h.refs.profileForm.value = { ...BASE }
    expect(h.dirtyProfileFields()).toEqual({})
  })

  it('反证：若把未改字段也无条件提交，只有脏字段的断言必须失败', async () => {
    const h = await profileHarness({
      dirtyMutate: (src) => src.replace("if (name !== (original.name ?? '')) patch.name = name", 'patch.name = name'),
    })
    h.refs.profileOriginal.value = { ...BASE }
    h.refs.profileForm.value = { ...BASE, mobile: '13800138000' }
    expect(Object.keys(h.dirtyProfileFields())).toEqual(['name', 'mobile'])
    expect(() => expect(h.dirtyProfileFields()).toEqual({ mobile: '13800138000' })).toThrow()
  })
})

describe('saveProfile 成功与失败分支', () => {
  it('成功：提交脏字段 → session.init(true) 刷新 → 收表单并提示', async () => {
    const h = await profileHarness()
    h.refs.profileOriginal.value = { ...BASE }
    h.refs.profileForm.value = { ...BASE, email: 'new@b.c' }
    await h.saveProfile()
    expect(h.updateCalls).toEqual([{ email: 'new@b.c' }])
    expect(h.initCalls).toEqual([true])
    expect(h.refs.profileOpen.value).toBe(false)
    expect(h.notices).toEqual(['资料已更新'])
    expect(h.refs.profileError.value).toBe('')
  })

  it('HTTP 200 + 业务错误信封：显示后端原文，不刷新不收表单', async () => {
    const h = await profileHarness()
    h.refs.profileOriginal.value = { ...BASE }
    h.refs.profileForm.value = { ...BASE, mobile: '139' }
    h.setUpdateImpl(async () => ({ type: 'error', message: '手机号格式不正确' }))
    await h.saveProfile()
    expect(h.refs.profileError.value).toBe('手机号格式不正确')
    expect(h.initCalls).toEqual([])
    expect(h.refs.profileOpen.value).toBe(true)
  })

  it('抛错（ApiError 带后端 message）：透传原文，不吞错', async () => {
    const h = await profileHarness()
    h.refs.profileOriginal.value = { ...BASE }
    h.refs.profileForm.value = { ...BASE, email: 'x@y.z' }
    h.setUpdateImpl(async () => {
      throw h.makeError('没有权限执行该操作')
    })
    await h.saveProfile()
    expect(h.refs.profileError.value).toBe('没有权限执行该操作')
    expect(h.initCalls).toEqual([])
  })

  it('无改动不发请求', async () => {
    const h = await profileHarness()
    h.refs.profileOriginal.value = { ...BASE }
    h.refs.profileForm.value = { ...BASE }
    await h.saveProfile()
    expect(h.updateCalls).toEqual([])
    expect(h.refs.profileError.value).toBe('没有改动需要保存')
  })
})
