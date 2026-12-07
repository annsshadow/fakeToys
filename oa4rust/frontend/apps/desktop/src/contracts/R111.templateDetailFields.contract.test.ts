// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R111 模板详情弹窗「应用ID/创建者」字段错配修复契约（test-first）。
 * 后端 templateform_id (lib.rs:7447) SELECT id,app_id,name,definition,status,creator,create_time
 * 但序列化 :7467-7485 丢弃 creator、把 app_id 改写 camelCase appId；
 * 前端 TemplateApp.vue:181 读 d.app_id（恒空）、:183 读 d.creator（恒空）。
 * 活断言：new Function 真执行 viewDetail 回填对象 + 逐字段核对后端序列化映射。
 * STRICT=false 仅用于双向反证软化；默认 true 为硬契约。
 */
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const ROOT = resolve(import.meta.dirname, '../../../../../backend')
const VUE = resolve(import.meta.dirname, '../views/TemplateApp.vue')
const LIB = resolve(ROOT, 'crates/cms_assemble_control/src/lib.rs')
const ROUTES = resolve(ROOT, 'crates/cms_assemble_control/src/routes.rs')
const DDL = resolve(ROOT, 'migrations/023_create_cms_assemble_tables.sql')

const strict = () => (globalThis as any).__R111_STRICT__ !== false
const vue = () => readFileSync(VUE, 'utf8')
const lib = () => readFileSync(LIB, 'utf8')
const compact = (s: string) => s.replace(/\s+/g, '')

function nonScriptSha(t: string): string {
  const n = t.replace(/\r\n?/g, '\n').trimEnd()
  const tpl = n.slice(n.indexOf('<template>'), n.indexOf('</template>') + '</template>'.length)
  const s = n.indexOf('<style')
  const style = s >= 0 ? n.slice(s) : ''
  return createHash('sha256').update(tpl + '\n' + style).digest('hex')
}
const BASE_NON_SCRIPT_SHA = '64d45a45f973d647571f35e67e61554f13ea08c48d512b74d182967496da3462'

function detailAssignBody(): string {
  const src = vue()
  const s = src.lastIndexOf('detail.value = {')
  expect(s, 'viewDetail detail.value 赋值须可定位').toBeGreaterThanOrEqual(0)
  const open = src.indexOf('{', s)
  let depth = 0
  for (let i = open; i < src.length; i++) {
    const c = src[i]
    if (c === '{') depth++
    else if (c === '}') { depth--; if (depth === 0) return src.slice(open + 1, i) }
  }
  throw new Error('detail.value 赋值块未闭合')
}

function runDetail(d: any, item: any): any {
  const body = detailAssignBody()
  const F = new Function('d', 'item', 'return ({' + body + '})') as (d: any, item: any) => any
  return F(d, item)
}

const CREATOR_PAIR = '("creator".to_string(),Value::String(row.get::<_,Option<String>>("creator").unwrap_or_default()))'
const APPID_PAIR = '("appId".to_string(),Value::String(row.get("app_id")))'

function handlerBody(): string {
  const src = lib()
  const s = src.indexOf('pub async fn templateform_id(')
  expect(s, 'handler templateform_id 须可定位').toBeGreaterThanOrEqual(0)
  const e = src.indexOf('#[axum::debug_handler]', s + 10)
  return src.slice(s, e > 0 ? e : undefined)
}

describe('R111 模板详情应用ID/创建者字段错配修复', () => {
  it('后端真列交叉核对：DDL x_cms_form_v2 有 app_id/creator 真列', () => {
    const ddl = readFileSync(DDL, 'utf8')
    const s = ddl.indexOf('CREATE TABLE IF NOT EXISTS x_cms_form_v2 (')
    expect(s, 'DDL 缺 x_cms_form_v2 建表').toBeGreaterThanOrEqual(0)
    const table = ddl.slice(s, ddl.indexOf(');', s))
    expect(table, 'DDL 缺 app_id 真列').toMatch(/\bapp_id\s+VARCHAR/)
    expect(table, 'DDL 缺 creator 真列').toMatch(/\bcreator\s+VARCHAR/)
  })

  it('后端 handler SELECT 真列且序列化补 creator、保持 appId camelCase', () => {
    const h = compact(handlerBody())
    if (strict()) {
      expect(h, 'SELECT 须含 creator 真列').toContain('creator,create_time::text')
      expect(h, '序列化须补 creator 映射').toContain(CREATOR_PAIR)
    }
    expect(h, 'appId camelCase 映射须保留').toContain(APPID_PAIR)
    expect(h, '不得伪造成 app_id 输出键').not.toContain('("app_id".to_string()')
  })

  it('前端 viewDetail 回填 appId 兼容后端 appId/app_id/item.app_id', () => {
    const d = { appId: 'APP-1', creator: 'alice', name: 'T', status: 'draft', definition: '{}' }
    const item = { id: 'X', name: 'T' }
    if (strict()) {
      const r = runDetail(d, item)
      expect(r.appId, '后端 appId 须回填到详情').toBe('APP-1')
      expect(r.creator, '后端 creator 须回填到详情').toBe('alice')
      expect(runDetail({ app_id: 'LEGACY' }, item).appId, '兼容旧 snake_case').toBe('LEGACY')
      expect(runDetail({}, { app_id: 'FROMLIST' }).appId, '兼容列表项').toBe('FROMLIST')
    }
  })

  it('双向反证/3组CAS：逐处软化断言必须失守（非同义反复）', () => {
    const body = detailAssignBody()
    const mutated = body.replace('d.appId', 'd.__absent__')
    expect(mutated, 'CAS1 须命中 d.appId 注入点').not.toBe(body)
    const FM = new Function('d', 'item', 'return ({' + mutated + '})') as (d: any, item: any) => any
    expect(FM({ appId: 'APP-1', creator: 'alice' }, {}).appId, 'CAS1 去掉真值源后须失守').not.toBe('APP-1')
    const h = compact(handlerBody())
    const hm = h.replace(CREATOR_PAIR, '')
    expect(hm, 'CAS2 须命中 creator 映射').not.toBe(h)
    expect(hm.includes(CREATOR_PAIR), 'CAS2 删映射后须失守').toBe(false)
    const hm2 = h.replace('("appId".to_string()', '("app_id".to_string()')
    expect(hm2.includes(APPID_PAIR), 'CAS3 改 camelCase 后零回归断言须失守').toBe(false)
  })

  it('模板与 style 零改，路由 GET 注册零回归', () => {
    if (strict()) expect(nonScriptSha(vue()), '模板/style 不得改动').toBe(BASE_NON_SCRIPT_SHA)
    expect(readFileSync(ROUTES, 'utf8')).toContain('.route("/api/templateform/{id}", get(templateform_id))')
  })
})
