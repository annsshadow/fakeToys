// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R585：通讯录人员抽屉的「关联登录账号」入口。
 * 正向：1 七个 testid 结构齐全且复用既有 listLoginAccounts；2 提交调用 updatePerson(id, { person: account })；
 * 3 空账号不发请求并提示；4 成功后提示、关表单、刷新视图；5 解除关联传 { person: null }。
 * 反证：6 关联值写死 x 必红；7 去掉空值拦截必红；8 成功后不刷新必红；9 解绑写成空串必红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
// t650：源码文本断言不依赖格式（空白/换行/缩进）——比较前统一折叠空白。
const normSrc = (s: unknown): string => String(s).replace(/\s+/g, ' ').trim()


const source = readFileSync(resolve(import.meta.dirname, 'OrgDirectoryView.vue'), 'utf8')

/** 按配对括号从源码切出一个函数的完整定义（含签名）。 */
function sliceFunction(name: string, src: string): string {
  const match = new RegExp('(?:async )?function ' + name + '\\s*\\(').exec(src)
  if (!match) throw new Error('未找到函数 ' + name)
  const brace = src.indexOf('{', match.index)
  let depth = 0
  for (let i = brace; i < src.length; i++) {
    if (src[i] === '{') depth += 1
    else if (src[i] === '}') {
      depth -= 1
      if (depth === 0) return src.slice(match.index, i + 1)
    }
  }
  throw new Error('函数未闭合 ' + name)
}

/** 只取函数体，交给 new Function 真执行。 */
function functionBody(name: string, src: string): string {
  const fn = sliceFunction(name, src)
  return fn.slice(fn.indexOf('{') + 1, fn.lastIndexOf('}'))
}

function sandbox(account: string) {
  const calls: [string, Record<string, unknown>][] = []
  const linkAccount = { value: account }
  const linkError = { value: '' }
  const linkNotice = { value: '' }
  const linkBusy = { value: false }
  const linkOpen = { value: true }
  const selectedPersonId = { value: 'p-1' }
  let refreshed = 0
  const orgPersonService = {
    updatePerson: async (id: string, payload: Record<string, unknown>) => {
      calls.push([id, payload])
      return { type: 'success' }
    },
  }
  const refreshPersonViews = async () => { refreshed += 1 }
  return {
    calls,
    linkAccount,
    linkError,
    linkNotice,
    linkOpen,
    refreshed: () => refreshed,
    args: { linkAccount, linkError, linkNotice, linkBusy, linkOpen, selectedPersonId, orgPersonService, refreshPersonViews },
  }
}

async function runSubmitLink(src = source, account = 'alice') {
  const box = sandbox(account)
  const a = box.args
  const run = new Function(
    'linkAccount', 'linkError', 'linkNotice', 'linkBusy', 'linkOpen', 'selectedPersonId', 'orgPersonService', 'refreshPersonViews',
    'return (async () => {' + functionBody('submitLink', src) + '})()',
  )
  await run(a.linkAccount, a.linkError, a.linkNotice, a.linkBusy, a.linkOpen, a.selectedPersonId, a.orgPersonService, a.refreshPersonViews)
  return box
}

async function runSubmitUnlink(src = source) {
  const box = sandbox('')
  const a = box.args
  const run = new Function(
    'linkError', 'linkNotice', 'linkBusy', 'linkOpen', 'selectedPersonId', 'orgPersonService', 'refreshPersonViews',
    'return (async () => {' + functionBody('submitUnlink', src) + '})()',
  )
  await run(a.linkError, a.linkNotice, a.linkBusy, a.linkOpen, a.selectedPersonId, a.orgPersonService, a.refreshPersonViews)
  return box
}

/** 正向守卫：2 关联按输入账号写入。 */
async function linksByAccount(src = source): Promise<boolean> {
  const box = await runSubmitLink(src)
  return box.calls.length === 1 && box.calls[0][0] === 'p-1' && box.calls[0][1].person === 'alice'
}
/** 正向守卫：3 空账号被拦截。 */
async function blocksEmptyAccount(src = source): Promise<boolean> {
  const box = await runSubmitLink(src, '   ')
  return box.calls.length === 0 && box.linkError.value === '请输入登录账号'
}
/** 正向守卫：4 成功后刷新视图。 */
async function refreshesAfterLink(src = source): Promise<boolean> {
  const box = await runSubmitLink(src)
  return box.refreshed() === 1
}
/** 正向守卫：5 解绑传 null。 */
async function unlinksWithNull(src = source): Promise<boolean> {
  const box = await runSubmitUnlink(src)
  return box.calls.length === 1 && box.calls[0][0] === 'p-1' && box.calls[0][1].person === null
}

describe('R585 通讯录「关联登录账号」入口', () => {
  it('1 抽屉含七个 testid 且候选账号复用既有 listLoginAccounts', () => {
    const testids = ['org-person-link', 'org-person-link-toggle', 'org-person-link-form', 'org-person-link-error', 'org-person-unlink', 'org-person-link-notice']
    for (const testid of testids) expect(source, '缺少 testid ' + testid).toContain('data-testid="' + testid + '"')
    expect(normSrc(source)).toContain(normSrc('id="org-person-link-account"'))
    expect(normSrc(source)).toContain(normSrc('list="org-link-accounts"'))
    expect(source).toMatch(/<datalist id="org-link-accounts"><option v-for="a in linkCandidates" :key="a\.uniqueId" :value="a\.uniqueId">/)
    expect(source.match(/orgPersonService\.listLoginAccounts\(\)/g) ?? []).toHaveLength(1)
  })

  it('2 提交关联调用 updatePerson(id, { person: account })', async () => {
    expect(await linksByAccount()).toBe(true)
  })

  it('3 空账号不发请求且写入提示', async () => {
    expect(await blocksEmptyAccount()).toBe(true)
  })

  it('4 关联成功后提示、关闭表单并刷新视图', async () => {
    const box = await runSubmitLink()
    expect(box.linkNotice.value).toBe('已关联登录账号 alice')
    expect(box.linkOpen.value).toBe(false)
    expect(box.refreshed()).toBe(1)
  })

  it('5 解除关联传 { person: null } 并刷新', async () => {
    const box = await runSubmitUnlink()
    expect(box.calls).toEqual([['p-1', { person: null }]])
    expect(box.linkNotice.value).toBe('已解除登录账号关联')
    expect(box.refreshed()).toBe(1)
  })

  it('6 反证：关联值写死为 x 时 2 的守卫必红', async () => {
    const mutated = source.replace("updatePerson(selectedPersonId.value, { person: account })", "updatePerson(selectedPersonId.value, { person: 'x' })")
    expect(mutated).not.toBe(source)
    expect(await linksByAccount(mutated)).toBe(false)
  })

  it('7 反证：去掉空值拦截后 3 的守卫必红', async () => {
    const mutated = source.replace("if (!account) { linkError.value = '请输入登录账号'; return }", '')
    expect(mutated).not.toBe(source)
    expect(await blocksEmptyAccount(mutated)).toBe(false)
  })

  it('8 反证：成功后不刷新时 4 的守卫必红', async () => {
    const mutated = source.replace('    linkOpen.value = false\n    await refreshPersonViews()', '    linkOpen.value = false')
    expect(mutated).not.toBe(source)
    expect(await refreshesAfterLink(mutated)).toBe(false)
  })

  it('9 反证：解绑写成空串时 5 的守卫必红', async () => {
    const mutated = source.replace('{ person: null }', "{ person: '' }")
    expect(mutated).not.toBe(source)
    expect(await unlinksWithNull(mutated)).toBe(false)
  })
})
