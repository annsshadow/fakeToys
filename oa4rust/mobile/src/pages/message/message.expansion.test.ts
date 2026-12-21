// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t14 · 消息中心：标记已读后的重拉不得把正在看的详情收起。
 *
 * 业务缺口：markRead() 成功后会 await load() 重拉收件箱，load() 用新对象整体替换 rows；
 * 而展开态 expandedRow 存的是旧对象引用，模板 `expandedRow === row` 于是全部失配，
 * 用户刚展开的消息详情在「已标记为已读」的瞬间消失。复现：消息中心 → 展开一条未读
 * → 点「标记已读」→ 详情自动收起。
 *
 * 修法：重拉后按稳定业务键（消息 id）把展开态迁移到新行。本测试抽取真实
 * idOf + reattachExpanded 片段在 vm 里驱动，断言运行时行为而不是源码文本。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { beforeEach, describe, expect, it } from 'vitest'

const here = path.dirname(fileURLToPath(import.meta.url))
const source = readFileSync(path.join(here, 'message.vue'), 'utf8')

let code = ''

beforeEach(async () => {
  const open = source.indexOf('>', source.indexOf('<script setup'))
  const close = source.indexOf('</script>', open)
  const body = source.slice(open + 1, close)
  const start = body.indexOf('function idOf')
  const end = body.indexOf('\nfunction maskPii', start)
  expect(start, 'message.vue 必须有 idOf').toBeGreaterThan(-1)
  expect(end, 'idOf 之后必须有 maskPii 作为抽取边界').toBeGreaterThan(start)
  const snippet = body.slice(start, end)
  const js = (
    await transformWithEsbuild(snippet, 't14-message.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  code = `${js}\nmodule.exports = { reattachExpanded }`
})

function api(): Record<string, any> {
  const sandbox: Record<string, any> = { exports: {}, module: { exports: {} } }
  vm.createContext(sandbox)
  new vm.Script(code).runInContext(sandbox)
  return sandbox.module.exports
}

describe('消息详情展开态在重拉后保留（t14）', () => {
  it('同一消息 id 的新对象仍视为展开：重拉不收起详情', () => {
    const { reattachExpanded } = api()
    const previous = { id: 'msg-1', title: '会议通知' }
    const refreshed = [{ id: 'msg-1', title: '会议通知' }]
    expect(reattachExpanded(previous, refreshed)).toBe(refreshed[0])
  })

  it('消息已不在新列表中时收起（不指向已被移除的旧行）', () => {
    const { reattachExpanded } = api()
    expect(reattachExpanded({ id: 'msg-1' }, [{ id: 'msg-2' }])).toBeNull()
  })

  it('无 id 的行保持原引用，不因迁移逻辑丢失展开能力', () => {
    const { reattachExpanded } = api()
    const previous = { title: '无标识消息' }
    expect(reattachExpanded(previous, [{ title: '另一条' }])).toBe(previous)
    expect(reattachExpanded(null, [{ id: 'msg-1' }])).toBeNull()
  })

  it('load() 真的接上了迁移（防 helper 变成死代码）', () => {
    expect(source).toMatch(/expandedRow\.value = reattachExpanded\(expandedRow\.value, rows\.value\)/)
  })
})
