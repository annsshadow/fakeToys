// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R600 桌面个人中心修改密码：与后端同源的中文规则说明、本地预校验、已知英文错误中文化。
 *
 * 正向：① 规则说明 role=note + placeholder；② 本地校验先于请求；③ 规则同源（运行时）；
 *       ④ 两条已知英文错误映射成中文、未登记原文保留（运行时）；⑤ R328 D1 语义保留。
 * 边界：⑥ 正好 6 位与正好 64 位通过；⑦ 65 位拒绝；⑧ 纯字母/纯数字拒绝。
 * 反证（对真实源文件做一次性文本变异后断言守卫判红）：⑨ 删本地规则校验；⑩ 去掉英文中文化映射；⑪ 去掉 role=note 提示。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const src = readFileSync(resolve(import.meta.dirname, 'Personal.vue'), 'utf8')

function functionSource(source: string, name: string): string {
  const start = source.indexOf('function ' + name + '(')
  if (start < 0) return ''
  const end = source.indexOf('\n}', start)
  if (end < 0) return ''
  return source.slice(start, end + 2)
}

/** 去掉 TS 类型标注，让抽出的源码能被 new Function 当普通 JS 求值。 */
function toJs(fn: string): string {
  const brace = fn.indexOf('{')
  if (brace < 0) return fn
  const head = fn.slice(0, brace)
  const params = head.slice(head.indexOf('(') + 1, head.lastIndexOf(')'))
  const cleanParams = params.split(',').map((p) => p.split(':')[0].trim()).filter(Boolean).join(', ')
  const name = /function\s+(\w+)/.exec(head)?.[1] ?? ''
  return 'function ' + name + '(' + cleanParams + ') ' + fn.slice(brace)
}

function countOf(source: string, text: string): number {
  return source.split(text).length - 1
}

const HINT = '<p class="form-hint" role="note" data-testid="personal-password-hint">新密码需为 6-64 位，且同时包含字母和数字。</p>'

function passwordHint(source = src): boolean {
  return source.includes(HINT)
}

function placeholderStatesRule(source = src): boolean {
  return source.includes('placeholder="6-64 位，含字母和数字"')
}

function savePasswordBody(source = src): string {
  const start = source.indexOf('function savePassword()')
  const end = source.indexOf('function handleAvatarUpload')
  return start >= 0 && end > start ? source.slice(start, end) : ''
}

function hasLocalRule(source = src): boolean {
  const body = savePasswordBody(source)
  const call = body.indexOf('const ruleError = validateNewPassword(pwdForm.value.oldPassword, pwdForm.value.newPassword)')
  const mutate = body.indexOf('pwdMutation.mutate(')
  return call >= 0 && body.includes('pwdError.value = ruleError') && mutate > call
}

function evaluateRule(source = src): (oldPassword: string, newPassword: string) => string | null {
  const fn = toJs(functionSource(source, 'validateNewPassword'))
  return new Function(fn + '\nreturn validateNewPassword')() as (o: string, n: string) => string | null
}

function mutationBlock(source = src): string {
  const start = source.indexOf('const pwdMutation = useMutation({')
  const end = source.indexOf('function savePassword()')
  return start >= 0 && end > start ? source.slice(start, end) : ''
}

function extractOnSuccessBody(block: string): string {
  const k = block.indexOf('onSuccess:')
  if (k < 0) return ''
  const open = block.indexOf('{', k)
  let depth = 0
  for (let j = open; j < block.length; j++) {
    if (block[j] === '{') depth++
    else if (block[j] === '}') {
      depth--
      if (depth === 0) return block.slice(open, j + 1)
    }
  }
  return ''
}

/** 真执行 mutation 级 onSuccess：返回写入的错误文案、是否清空表单、成功/错误 toast。 */
function runOnSuccess(source: string, resp: any): { error: string; cleared: boolean; successToasts: string[]; errorToasts: string[] } {
  const body = extractOnSuccessBody(mutationBlock(source))
  const state = { error: '', form: { oldPassword: 'old', newPassword: 'new', confirmPassword: 'new' } }
  const successToasts: string[] = []
  const errorToasts: string[] = []
  const env: Record<string, unknown> = {
    pwdForm: { value: state.form },
    pwdError: {
      get value() {
        return state.error
      },
      set value(v: string) {
        state.error = v
      },
    },
    pwdSaving: { value: true },
    toast: {
      success: (m: string) => successToasts.push(m),
      error: (m: string) => errorToasts.push(m),
    },
  }
  const names = Object.keys(env)
  const fn = new Function(...names, 'resp', 'return (function(resp)' + body + ')(resp);') as (...args: unknown[]) => void
  fn(...names.map((n) => env[n]), resp)
  return { error: state.error, cleared: state.form.oldPassword === '', successToasts, errorToasts }
}

function mappingComplete(source = src): boolean {
  const pairs = [
    ['password length must be between 6 and 64', '新密码长度需为 6-64 位'],
    ['password must contain at least one letter and one digit', '新密码需同时包含字母和数字'],
  ]
  return pairs.every(([en, zh]) => countOf(source, en) >= 2 && source.includes("? '" + zh + "'"))
}

describe('R600 桌面修改密码规则契约', () => {
  it('① 新密码 label 后有 role=note 的规则说明，placeholder 写明 6-64 位含字母和数字', () => {
    expect(passwordHint()).toBe(true)
    expect(placeholderStatesRule()).toBe(true)
  })

  it('② savePassword 在发请求前先做本地规则校验并提前返回', () => {
    expect(hasLocalRule()).toBe(true)
  })

  it('③ 本地规则与后端同源：长度、字母数字、不得等于当前密码（运行时真执行）', () => {
    const rule = evaluateRule()
    expect(rule('old12', 'ab12')).toBe('新密码长度需为 6-64 位')
    expect(rule('old12', 'abcdefgh')).toBe('新密码需同时包含字母和数字')
    expect(rule('same12', 'same12')).toBe('新密码不能与当前密码相同')
    expect(rule('old12', 'new123')).toBeNull()
  })

  it('④ 两条已知英文错误映射成中文，未登记原文原样保留（运行时真执行 onSuccess）', () => {
    expect(mappingComplete()).toBe(true)
    expect(runOnSuccess(src, { type: 'error', message: 'password length must be between 6 and 64' }).error).toBe('新密码长度需为 6-64 位')
    expect(runOnSuccess(src, { type: 'error', message: 'password must contain at least one letter and one digit' }).error).toBe(
      '新密码需同时包含字母和数字',
    )
    expect(runOnSuccess(src, { type: 'error', message: 'old password mismatch' }).error).toBe('old password mismatch')
  })

  it('⑤ R328 D1 语义保留：HTTP 200 + type:error 不弹成功、不清表单、错误仍可见', () => {
    const out = runOnSuccess(src, { type: 'error', message: 'old password mismatch' })
    expect(out.successToasts).toEqual([])
    expect(out.cleared).toBe(false)
    expect(out.errorToasts.join('|')).toContain('old password mismatch')
    expect(countOf(src, "resp?.type === 'error'")).toBeGreaterThanOrEqual(2)
  })

  it('⑥ 边界：正好 6 位与正好 64 位通过', () => {
    const rule = evaluateRule()
    expect(rule('old12', 'ab12cd')).toBeNull()
    expect(rule('old12', 'a1' + 'x'.repeat(62))).toBeNull()
  })

  it('⑦ 边界：65 位被长度规则拒绝', () => {
    expect(evaluateRule()('old12', 'a1' + 'x'.repeat(63))).toBe('新密码长度需为 6-64 位')
  })

  it('⑧ 边界：纯字母与纯数字都被字母数字规则拒绝', () => {
    const rule = evaluateRule()
    expect(rule('old12', 'abcdefgh')).toBe('新密码需同时包含字母和数字')
    expect(rule('old12', '12345678')).toBe('新密码需同时包含字母和数字')
  })

  it('⑨ 反证：删掉本地规则校验 → ② 判红', () => {
    expect(hasLocalRule()).toBe(true)
    const block = '  const ruleError = validateNewPassword(pwdForm.value.oldPassword, pwdForm.value.newPassword)\n  if (ruleError) {\n    pwdError.value = ruleError\n    return\n  }\n'
    const mutated = src.replace(block, '')
    expect(mutated).not.toBe(src)
    expect(hasLocalRule(mutated)).toBe(false) // 实算：false（调用已不存在）
  })

  it('⑩ 反证：去掉英文中文化映射 → ④ 判红', () => {
    expect(mappingComplete()).toBe(true)
    const mutated = src.split("rawMessage === 'password length must be between 6 and 64'").join('false')
    expect(mutated).not.toBe(src)
    expect(mappingComplete(mutated)).toBe(false) // 实算：false（英文原文不再被比对）
    expect(runOnSuccess(mutated, { type: 'error', message: 'password length must be between 6 and 64' }).error).toBe(
      'password length must be between 6 and 64',
    )
  })

  it('⑪ 反证：去掉 role=note 提示 → ① 判红', () => {
    expect(passwordHint()).toBe(true)
    const mutated = src.replace(HINT, '')
    expect(mutated).not.toBe(src)
    expect(passwordHint(mutated)).toBe(false) // 实算：false
  })
})
