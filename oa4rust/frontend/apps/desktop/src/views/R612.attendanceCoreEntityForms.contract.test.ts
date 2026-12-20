// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R612：考勤「其他」分组六个核心实体入口由浏览器 prompt 改为中文化内联表单。
 * 正向：入口零 prompt / 表单 label 全中文且空值 role=alert 拦截 / recordCreate 真值 body /
 * 删除保留二次确认 / 成功 toast 与 guardedWrite 保留。
 * 反证：改回 prompt、去掉空值拦截、去掉删除确认 → 守卫必红（实跑原文见任务报告）。
 */
// @vitest-environment node
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
// t650：源码文本断言不依赖格式（空白/换行/缩进）——比较前统一折叠空白。
const normSrc = (s: unknown): string => String(s).replace(/\s+/g, ' ').trim()


const SRC = readFileSync(fileURLToPath(new URL('./AttendanceApp.vue', import.meta.url)), 'utf8')
const OPS = ['recordCreate', 'recordUpdate', 'recordDelete', 'ruleCreate', 'ruleUpdate', 'ruleDelete']
const BT = String.fromCharCode(96)

function extractFn(source: string, sig: string): string | null {
  const i = source.indexOf(sig)
  if (i < 0) return null
  const open = source.indexOf('{', i)
  if (open < 0) return null
  let depth = 0
  let quote: string | null = null
  let esc = false
  for (let j = open; j < source.length; j++) {
    const c = source[j]
    if (quote) {
      if (esc) { esc = false; continue }
      if (c === '\\') { esc = true; continue }
      if (c === quote) quote = null
      continue
    }
    if (c === "'" || c === '"' || c === BT) { quote = c; continue }
    if (c === '{') depth++
    else if (c === '}') {
      depth--
      if (depth === 0) return source.slice(i, j + 1)
    }
  }
  return null
}

function stripTs(s: string): string {
  return s.replace(/\(e: any\)/g, '(e)').replace(/: string/g, '').replace(/: any/g, '')
}

type CoreCall = { method: string; args: any[] }

function runCore(op: string, form: Record<string, unknown>, opts: { confirm?: boolean } = {}, source = SRC) {
  const calls: any = { api: [] as CoreCall[], toast: [] as any[], confirm: [] as string[], guarded: 0, loadData: 0, loadRules: 0 }
  const api: any = new Proxy({}, {
    get: (_t, method: string) => async (...args: any[]) => {
      calls.api.push({ method, args })
      return { type: 'success', data: {} }
    },
  })
  const toast = {
    success: (m: string) => calls.toast.push(['success', m]),
    error: (m: string) => calls.toast.push(['error', m]),
  }
  const confirmMsg = async (m: string) => {
    calls.confirm.push(m)
    return opts.confirm === undefined ? true : opts.confirm
  }
  const guardedWrite = async (p: Promise<any>) => { calls.guarded++; return await p }
  const configForm = { value: { kind: op, error: '', ...form } }
  const loadData = () => { calls.loadData++ }
  const loadRules = () => { calls.loadRules++ }
  const body = extractFn(source, 'async function attCoreEntity(op: string)')
  if (!body) throw new Error('无法提取 attCoreEntity')
  const names = ['api', 'toast', 'confirmMsg', 'guardedWrite', 'configForm', 'loadData', 'loadRules']
  const params = [api, toast, confirmMsg, guardedWrite, configForm, loadData, loadRules]
  const fn = new Function(...names, stripTs(body) + '\nreturn attCoreEntity')(...params)
  return { fn, calls, form: configForm.value }
}

function guardNoPrompt(source = SRC): void {
  const body = extractFn(source, 'async function attCoreEntity(op: string)') ?? ''
  if (body.includes('prompt(')) throw new Error('attCoreEntity 仍在用浏览器 prompt')
  for (const op of OPS) {
    if (!source.includes('@click="openConfigForm(\'' + op + '\')"')) throw new Error('入口未接内联表单：' + op)
  }
  if (source.includes('@click="attCoreEntity(')) throw new Error('入口仍直接调用 attCoreEntity')
}

async function guardEmptyBlocked(source = SRC): Promise<void> {
  const create = runCore('recordCreate', {}, {}, source)
  await create.fn('recordCreate')
  if (create.calls.api.length) throw new Error('空人员账号仍发请求')
  if (create.form.error !== '请输入人员账号') throw new Error('空人员账号未给中文错误：' + create.form.error)
  const rule = runCore('ruleCreate', { ruleName: '夜班规则' }, {}, source)
  await rule.fn('ruleCreate')
  if (rule.calls.api.length) throw new Error('空开始时间仍发请求')
  if (rule.form.error !== '请输入开始时间') throw new Error('空开始时间未给中文错误：' + rule.form.error)
}

async function guardDeleteConfirm(source = SRC): Promise<void> {
  const rec = runCore('recordDelete', { id: 'r-1' }, { confirm: false }, source)
  await rec.fn('recordDelete')
  if (rec.calls.api.length) throw new Error('取消后仍删除考勤记录')
  if (!String(rec.calls.confirm[0] ?? '').includes('确定删除')) throw new Error('删除考勤记录缺二次确认')
  const rule = runCore('ruleDelete', { id: 'k-1' }, { confirm: false }, source)
  await rule.fn('ruleDelete')
  if (rule.calls.api.length) throw new Error('取消后仍删除考勤规则')
  if (!String(rule.calls.confirm[0] ?? '').includes('确定删除')) throw new Error('删除考勤规则缺二次确认')
}

describe('R612 考勤核心实体六入口内联表单：正向', () => {
  it('①六个入口不再出现 await prompt', () => {
    expect(() => guardNoPrompt(SRC)).not.toThrow()
    const body = extractFn(SRC, 'async function attCoreEntity(op: string)') ?? ''
    expect(normSrc(body)).not.toContain(normSrc('prompt('))
    expect(normSrc(body)).toContain(normSrc('configForm.value'))
  })

  it('②表单 label 全中文，空值 role=alert 拦截且不发请求', async () => {
    for (const label of ['人员账号', '打卡时间', '记录 ID', '规则名称', '开始时间', '结束时间', '规则 ID']) {
      expect(SRC, '缺少中文 label：' + label).toContain('>' + label + '</label>')
    }
    expect(normSrc(SRC)).toContain(normSrc('data-testid="attendance-config-error" role="alert"'))
    await expect(guardEmptyBlocked(SRC)).resolves.toBeUndefined()
  })

  it('③recordCreate 请求体含真实人员账号与打卡时间', async () => {
    const { fn, calls } = runCore('recordCreate', { userId: 'U-1', checkInTime: '2026-11-22 09:00' })
    await fn('recordCreate')
    expect(calls.api).toEqual([
      { method: 'post', args: ['/attendance/core/entity/record/create', { userId: 'U-1', checkInTime: '2026-11-22 09:00', status: 'normal' }] },
    ])
  })

  it('④删除类保留二次确认，取消则不删', async () => {
    const cancelled = runCore('recordDelete', { id: 'r-1' }, { confirm: false })
    await cancelled.fn('recordDelete')
    expect(cancelled.calls.confirm[0]).toContain(normSrc('确定删除该考勤记录'))
    expect(cancelled.calls.api).toEqual([])
    const confirmed = runCore('recordDelete', { id: 'r-1' }, { confirm: true })
    await confirmed.fn('recordDelete')
    expect(confirmed.calls.api[0].args[0]).toBe('/attendance/core/entity/record/r-1/delete')
    const rule = runCore('ruleDelete', { id: 'k-1' }, { confirm: false })
    await rule.fn('ruleDelete')
    expect(rule.calls.confirm[0]).toContain(normSrc('确定删除该考勤规则'))
    expect(rule.calls.api).toEqual([])
  })

  it('⑤成功 toast 与 guardedWrite 保留，成功后刷新列表', async () => {
    const { fn, calls } = runCore('recordCreate', { userId: 'U-1', checkInTime: '2026-11-22 09:00' })
    await fn('recordCreate')
    expect(calls.guarded).toBe(1)
    expect(calls.toast).toContainEqual(['success', '考勤核心实体操作已提交'])
    expect(calls.loadData).toBeGreaterThan(0)
  })
})

describe('R612 考勤核心实体六入口内联表单：反证', () => {
  it('⑥改回 prompt → 入口守卫必红', () => {
    expect(() => guardNoPrompt(SRC)).not.toThrow()
    const promptBack = SRC.replace('  const form = configForm.value', "  const form = configForm.value\n  await prompt('人员 ID:')")
    expect(() => guardNoPrompt(promptBack)).toThrow()
  })

  it('⑦去掉空值拦截 → 空值守卫必红', async () => {
    await expect(guardEmptyBlocked(SRC)).resolves.toBeUndefined()
    const noGuard = SRC.replace("      if (!userId) { form.error = '请输入人员账号'; return }\n", '')
    await expect(guardEmptyBlocked(noGuard)).rejects.toThrow()
  })

  it('⑧去掉删除确认 → 确认守卫必红', async () => {
    await expect(guardDeleteConfirm(SRC)).resolves.toBeUndefined()
    const noConfirm = SRC.replace("      if (!(await confirmMsg('确定删除该考勤记录？'))) return\n", '')
    await expect(guardDeleteConfirm(noConfirm)).rejects.toThrow()
  })
})
