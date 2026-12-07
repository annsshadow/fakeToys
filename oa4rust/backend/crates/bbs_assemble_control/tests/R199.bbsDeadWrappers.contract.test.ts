// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R199 BBS 批量删除 6 个零消费未接线死 handler（test-first）。
 * topic_creamed_list/topic_filter_list/topic_index_list/topic_search/user_reply_list/user_subject_list
 * 均未被 routes.rs import/接线；真实现函数 list_topics_creamed/list_subjects_filtered/list_subjects_index
 * 与 R126 守卫 list_subjects_recommended_index/subject_search、topic_filter_listsubjectinfo 必须保留。
 * strict()=false 仅软化删除断言；真实现/路由/生成物/基线守卫恒硬。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const LIB = resolve(import.meta.dirname, '../src/lib.rs')
const ROUTES = resolve(import.meta.dirname, '../src/routes.rs')
const GEN = resolve(import.meta.dirname, '../../mcp_server/src/generated_routes.rs')
const RT = resolve(import.meta.dirname, '../../../../tests/contracts/route-methods.test.ts')

const strict = () => process.env.R199_STRICT !== 'false' && (globalThis as any).__R199_STRICT__ !== false
const compact = (s: string) => s.replace(/\s+/g, '')
const lib = () => readFileSync(LIB, 'utf8')
const routes = () => readFileSync(ROUTES, 'utf8')
const gen = () => readFileSync(GEN, 'utf8')
const rt = () => readFileSync(RT, 'utf8')

const DEAD = ['topic_creamed_list','topic_filter_list','topic_index_list','topic_search','user_reply_list','user_subject_list']
const hasDead = (src: string, name: string) => {
  const s = compact(src)
  return s.includes('pubasyncfn' + name + '(') || s.includes('pubfn' + name + '(')
}
const LIVE_FNS = [
  'pub async fn list_topics_creamed(',
  'pub async fn list_subjects_filtered(',
  'pub async fn list_subjects_index(',
  'pub async fn list_subjects_recommended_index(',
  'pub async fn subject_search(',
  'pub async fn topic_filter_listsubjectinfo(',
]
const LIVE_ROUTES = ['post(crate::topic_filter_listsubjectinfo)','put(subject_creamed_list)','put(subject_filter_list)','put(subject_index_list)']
const LIVE_IMPORTS = ['subject_creamed_list','subject_filter_list','subject_index_list']
const GEN_PATH = 'path: "/bbs/assemble/control/reply/filter/list/page/{page}/count/{count}",'

describe('R199 BBS 批量删除 6 个零消费死 handler', () => {
  it('6 个死 handler 定义全部清零：lib.rs/routes.rs 不得再声明', () => {
    if (!strict()) return
    const l = lib(), r = routes()
    for (const name of DEAD) {
      expect(hasDead(l, name), 'lib.rs 须删死 handler ' + name).toBe(false)
      expect(hasDead(r, name), 'routes.rs 不得接线死 handler ' + name).toBe(false)
    }
  })

  it('真实现函数与 R126 守卫 handler 逐字保留（恒硬）', () => {
    const l = compact(lib())
    for (const fn of LIVE_FNS) expect(l.includes(compact(fn)), '真实现函数须保留 ' + fn).toBe(true)
    const r = compact(routes())
    for (const route of LIVE_ROUTES) expect(r.includes(compact(route)), '路由注册须保留 ' + route).toBe(true)
    for (const imp of LIVE_IMPORTS) expect(r.includes(imp), 'routes.rs import 须保留 ' + imp).toBe(true)
  })

  it('生成物登记与 route 基线零回归（恒硬）', () => {
    // R207 裁决 D：GEN_PATH 与裁决 A 的孤儿 tool_name 属同一 RouteDef 块，整块删除后一并清零。
    expect(gen().includes(GEN_PATH), '生成物孤儿端点路径登记须清零（R207 裁决 D）').toBe(false)
    const t = rt()
    expect(t.includes('const UNREGISTERED_BASELINE = 859'), 'UNREGISTERED 基线须为 859').toBe(true)
    expect(t.includes('const API_UNREGISTERED_BASELINE = 129'), 'API_UNREGISTERED 基线须为 129').toBe(true)
    expect(t.includes('const MIN_REGISTERED_PATHS = 4052'), 'MIN_REGISTERED 基线须为 4052（t2 去 /api 与 /program_center 前缀后按实测下调）').toBe(true)
  })

  it('双向反证/3组 CAS：死定义回归、真实现误删、基线上调均须被锁住', () => {
    if (!strict()) return
    const c1 = lib().replace('pub async fn uuid_generate(', 'pub async fn topic_creamed_list(')
    expect(c1, 'CAS1 须命中 lib.rs 注入点').not.toBe(lib())
    expect(hasDead(c1, 'topic_creamed_list'), 'CAS1 死定义回归须被锁住').toBe(true)
    const c2 = lib().replace('pub async fn list_topics_creamed(', 'pub async fn __gone__(')
    expect(c2, 'CAS2 须命中真实现注入点').not.toBe(lib())
    expect(compact(c2).includes(compact('pub async fn list_topics_creamed(')), 'CAS2 真实现误删须失守').toBe(false)
    const c3 = rt().replace('const UNREGISTERED_BASELINE = 859', 'const UNREGISTERED_BASELINE = 860')
    expect(c3, 'CAS3 须命中基线注入点').not.toBe(rt())
    expect(c3.includes('const UNREGISTERED_BASELINE = 859'), 'CAS3 基线上调须被锁住').toBe(false)
  })

  it('软化自洽：FALSE 仅跳过删除断言，真值文件与硬断言不变', () => {
    for (const name of DEAD) expect(hasDead(lib(), name), '软化不得改变磁盘真值').toBe(false)
    expect(compact(routes()).includes(compact(LIVE_ROUTES[0])), '软化不得关闭硬断言').toBe(true)
  })
})
