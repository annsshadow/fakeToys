// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * R591 契约：H5 修改密码的本地预校验必须与后端 personal/password.rs 同源规则
 * （6-64 位、同时含字母和数字、不与原密码相同）。
 * 正向与边界直接调用真实模块；反证对源码做字符串变异后用 esbuild + vm 真执行，
 * 断言变异后原断言必须失守并附失败原文，而不是只断言字面量存在。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { describe, expect, it } from 'vitest'
import { validateNewPassword } from './password'

const src = readFileSync(resolve(import.meta.dirname, './password.ts'), 'utf8')

type Validator = (oldPassword: string, newPassword: string) => string | null

async function runMutated(from: string, to: string): Promise<Validator> {
  expect(src.split(from).length - 1, '变异锚点必须恰好出现一次: ' + from).toBe(1)
  const mutated = src.replace(from, to)
  const code = (
    await transformWithEsbuild(mutated, 'mutated-password.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  const sandbox: Record<string, any> = { exports: {}, module: { exports: {} } }
  vm.createContext(sandbox)
  new vm.Script(code + '\nmodule.exports = { validateNewPassword }').runInContext(sandbox)
  return sandbox.module.exports.validateNewPassword as Validator
}

/** 断言必须失败；返回失败原文，便于在反证里核对。 */
function failureOf(fn: () => void): string {
  try {
    fn()
  } catch (error) {
    return error instanceof Error ? error.message : String(error)
  }
  throw new Error('期望断言失败，但它通过了')
}

const OLD = 'oldPass1'

describe('R591 正向：符合后端规则的密码通过', () => {
  it('6 位（下界）含字母数字通过', () => {
    expect(validateNewPassword(OLD, 'ab1234')).toBeNull()
  })

  it('9 位含字母数字通过', () => {
    expect(validateNewPassword(OLD, 'abc123456')).toBeNull()
  })

  it('64 位（上界）含字母数字通过', () => {
    expect(validateNewPassword(OLD, 'a1'.repeat(32))).toBeNull()
  })

  it('含非 ASCII 字母（后端 is_alphabetic 同口径）与数字也通过', () => {
    expect(validateNewPassword(OLD, '密码123456')).toBeNull()
  })

  it('源码注释不再残留「至少 10 位」旧门槛', () => {
    expect(src).not.toContain('至少 10 位')
  })
})

describe('R591 边界：越界与缺字符类被拒且文案写明规则', () => {
  it('5 位被拒，文案含 6-64', () => {
    expect(validateNewPassword(OLD, 'ab123')).toContain('6-64')
  })

  it('65 位被拒，文案含 6-64', () => {
    expect(validateNewPassword(OLD, 'a1'.repeat(32) + 'a')).toContain('6-64')
  })

  it('纯数字 10 位被拒，文案含「字母和数字」', () => {
    expect(validateNewPassword(OLD, '1234567890')).toContain('字母和数字')
  })

  it('纯字母 10 位被拒，文案含「字母和数字」', () => {
    expect(validateNewPassword(OLD, 'abcdefghij')).toContain('字母和数字')
  })

  it('与原密码相同（含去空白后相同）仍被拒', () => {
    expect(validateNewPassword('samePass12', 'samePass12')).toBe('新密码不能与原密码相同')
    expect(validateNewPassword('samePass12', '  samePass12  ')).toBe('新密码不能与原密码相同')
  })

  it('空密码仍提示填写完整', () => {
    expect(validateNewPassword('   ', 'ab1234')).toBe('请填写完整密码')
    expect(validateNewPassword(OLD, '   ')).toBe('请填写完整密码')
  })
})

describe('R591 反证：三处变异必须各自判红', () => {
  it('把小阈值改回 10 → 6 位用例失败', async () => {
    const mutated = await runMutated('length < 6 || length > 64', 'length < 10')
    expect(mutated(OLD, 'ab1234')).not.toBeNull()
    expect(failureOf(() => expect(mutated(OLD, 'ab1234')).toBeNull())).toContain('to be null')
  })

  it('删掉字母数字校验 → 纯数字用例失败', async () => {
    const mutated = await runMutated(
      "if (!/\\p{L}/u.test(trimmedNew) || !/\\p{N}/u.test(trimmedNew)) return '新密码需同时包含字母和数字'",
      '',
    )
    expect(mutated(OLD, '1234567890')).toBeNull()
    expect(failureOf(() => expect(mutated(OLD, '1234567890')).toContain('字母和数字'))).toContain('invalid for this assertion')
  })

  it('把长度文案改回「新密码至少 10 位」→ 文案断言失败', async () => {
    const mutated = await runMutated("'新密码长度需为 6-64 位'", "'新密码至少 10 位'")
    expect(mutated(OLD, 'ab123')).toBe('新密码至少 10 位')
    expect(failureOf(() => expect(mutated(OLD, 'ab123')).toContain('6-64'))).toContain("to contain '6-64'")
  })
})
