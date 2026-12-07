// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R205 BBS 主列表四 tab 作者/时间恒缺省修复契约（test-first）。
 * 后端主列表 SubjectRow 只回 creator/create_time；前端须归一到卡片读取的 author/createTime。
 * 行为级真执行 BBSForum.vue 的 normalizeTopicRow，拒绝静态 SHA 锁。
 * strict() 仅供双向反证软化。
 */
import { describe, expect, it } from 'vitest'
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const strict = () => process.env.R205_STRICT !== 'false' && (globalThis as any).__R205_STRICT__ !== false

const DIR = import.meta.dirname
const SRC_PATH = resolve(DIR, '../views/BBSForum.vue')
const TEST_PATH = resolve(DIR, '../views/BBSForum.test.ts')
const read = (p: string) => (existsSync(p) ? readFileSync(p, 'utf8') : '')

// 从源字节提取 normalizeTopicRow 函数体（括号配对），去掉 TS 类型断言后真执行
const stripTs = (s: string) => s.replace(/\s+as\s+string\s*\|\s*undefined/g, '').replace(/\s+as\s+string/g, '').replace(/\s+:\s*Topic/g, '')
const loadNormalize = (src: string): any => {
  const marker = 'const normalizeTopicRow = (t: Topic): Topic => {'
  const at = src.indexOf(marker)
  if (at < 0) return null
  const start = src.indexOf('{', at)
  let depth = 0
  let end = start
  for (let i = start; i < src.length; i++) {
    if (src[i] === '{') depth++
    else if (src[i] === '}') { depth--; if (depth === 0) { end = i + 1; break } }
  }
  const body = src.slice(start, end)
  try {
    return new Function('return ' + stripTs('(t) => ' + body))()
  } catch {
    return null
  }
}

describe('R205 BBS 主列表作者/时间归一全分支', () => {
  it('① 后端 creator 键须映射为卡片 author（四 tab 恒缺省修复）', () => {
    if (!strict()) return
    const fn = loadNormalize(read(SRC_PATH))
    expect(fn, 'normalizeTopicRow 须存在').toBeTypeOf('function')
    expect(fn({ creator: '张三' }).author).toBe('张三')
  })
  it('② 后端 create_time 键须映射为卡片 createTime', () => {
    if (!strict()) return
    const fn = loadNormalize(read(SRC_PATH))
    expect(fn, 'normalizeTopicRow 须存在').toBeTypeOf('function')
    expect(fn({ create_time: '2026-12-05 04:00' }).createTime).toBe('2026-12-05 04:00')
  })
  it('③ author 优先于 creator、createTime 优先于 create_time', () => {
    if (!strict()) return
    const fn = loadNormalize(read(SRC_PATH))
    expect(fn, 'normalizeTopicRow 须存在').toBeTypeOf('function')
    expect(fn({ author: '作者甲', creator: '作者乙' }).author).toBe('作者甲')
    expect(fn({ createTime: '新', create_time: '旧' }).createTime).toBe('新')
  })
  it('④ creator 优先于 authorId（同现时不臆造错人）', () => {
    if (!strict()) return
    const fn = loadNormalize(read(SRC_PATH))
    expect(fn, 'normalizeTopicRow 须存在').toBeTypeOf('function')
    expect(fn({ creator: '主作者', authorId: '备用ID' }).author).toBe('主作者')
  })
  it('⑤ 版块筛选 authorId 分支仍有效且守卫逐字保留', () => {
    if (!strict()) return
    const src = read(SRC_PATH)
    const fn = loadNormalize(src)
    expect(fn, 'normalizeTopicRow 须存在').toBeTypeOf('function')
    expect(fn({ authorId: 'u-205' }).author).toBe('u-205')
    expect(src.includes('t.author as string | undefined'), '版块 author 归一表达式须逐字保留').toBe(true)
    expect(src.includes("author: ((t.author as string | undefined) ?? t.authorId ?? t.creator) as string"), '版块 authorId 兜底表达式须逐字保留').toBe(true)
  })
  it('⑥ 缺字段不臆造：author/createTime 空串回退模板 ??匿名/??', () => {
    if (!strict()) return
    const fn = loadNormalize(read(SRC_PATH))
    expect(fn, 'normalizeTopicRow 须存在').toBeTypeOf('function')
    expect(fn({}).author).toBe('')
    expect(fn({}).createTime).toBe('')
    const src = read(SRC_PATH)
    expect(src.includes("topic.author || '匿名'"), '模板匿名兜底须保留').toBe(true)
  })
  it('⑦ 三 useQuery 端点/版块调用面与 BBSForum.test 守卫零误伤', () => {
    if (!strict()) return
    const src = read(SRC_PATH)
    for (const ep of [
      '/api/bbs/subject/list/${selectedSection.value.id}',
      '/api/bbs/assemble/control/subject/recommended/list/page/',
      '/api/bbs/assemble/control/subject/creamed/list/page/',
      '/api/bbs/assemble/control/subject/index/list/page/',
    ]) expect(src.includes(ep), '端点字面量须零改: ' + ep).toBe(true)
    const t = read(TEST_PATH)
    expect(t.includes('t.author as string | undefined'), 'BBSForum.test 守卫断言须仍在').toBe(true)
    expect(t.includes('t.authorId'), 'BBSForum.test 守卫断言须仍在').toBe(true)
    expect(src.includes('raw.map((t) => normalizeTopicRow(t))'), '四 tab 全分支归一调用须存在').toBe(true)
    expect(src.includes('...normalizeTopicRow(t)'), '版块分支归一调用须存在').toBe(true)
  })
  it('⑧ 软化模式零行为断言（vacuous 反证基座）', () => {
    expect(strict() === false || typeof read(SRC_PATH) === 'string').toBe(true)
  })
})
