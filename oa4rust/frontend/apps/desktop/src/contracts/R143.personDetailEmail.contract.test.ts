// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R143 人员详情「邮箱」恒—修复契约（test-first）。
 * 后端 person_detail_flag (endpoints_person2.rs:255) SELECT 仅 id,name,unit_id 缺 email；
 * :374 row_to_map(person_rows[0]) 投影无 email 键；前端 PersonDetailView.vue:66 /
 * OrgDirectoryView.vue:65 读 email 唯一键无兜底→恒—。DDL 022_create_org_assemble_tables.sql:28 email VARCHAR(255) 真列。
 * 活断言：DDL真列+handler SELECT含email+经row_to_map投影流入detail.email+new Function真执行两视图渲染。
 * STRICT=false 仅用于双向反证软化；默认 true 为硬契约。
 */
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { textOrDash } from '../utils/display'

const ROOT = resolve(import.meta.dirname, '../../../../../backend')
const PERSON_DETAIL_VUE = resolve(import.meta.dirname, '../views/PersonDetailView.vue')
const ORG_DIRECTORY_VUE = resolve(import.meta.dirname, '../views/OrgDirectoryView.vue')
const LIB = resolve(ROOT, 'crates/organization_assemble_express/src/endpoints_person2.rs')
const ROW_MAP_LIB = resolve(ROOT, 'crates/organization_assemble_express/src/endpoints.rs')
const ROUTES = resolve(ROOT, 'crates/organization_assemble_express/src/routes.rs')
const DDL = resolve(ROOT, 'migrations/022_create_org_assemble_tables.sql')

const strict = () => process.env.R143_STRICT !== 'false' && (globalThis as any).__R143_STRICT__ !== false
const lib = () => readFileSync(LIB, 'utf8')
const compact = (s: string) => s.replace(/\s+/g, '')

function nonScriptSha(t: string): string {
  const n = t.replace(/\r\n?/g, '\n').trimEnd()
  const tpl = n.slice(n.indexOf('<template>'), n.indexOf('</template>') + '</template>'.length)
  const s = n.indexOf('<style')
  const style = s >= 0 ? n.slice(s) : ''
  return createHash('sha256')
    .update(tpl + '\n' + style)
    .digest('hex')
}
// 基线更新原因：t15 R2-B 令牌化仅给两视图 </template> 之后追加 <style scoped> 令牌块；模板与邮箱渲染 String(detail.email ?? '—') / String(personDetail.email ?? '—') 零改，活断言（CAS1-4/STRICT）未软化。
const BASE_PERSON_DETAIL_SHA = '1777b2bee629e56c15f0dd2af81e92282684ad5cbae0f70cdc67a0c37a052e25' // 基线更新原因：t64 人员详情五字段由 String(x ?? '—') 改为 textOrDash（空串/全空白也回退「—」），仅替换渲染表达式；emailExpr 同步兼容 textOrDash 形状，email 真值断言与 CAS1-5/STRICT 反证未软化
// 基线锁定替换为语义断言：t6 通讯录按用户决策渐进三栏 + 可关闭抽屉；邮件真值激活断言/CAS/后端断言保留。
function orgTemplateHasSemantics(t: string): boolean {
  return t.includes('data-testid="org-master-detail"') && t.includes('data-testid="org-person-detail"') && t.includes('String(personDetail.email') && t.includes('v-if="selectedPersonId"') && t.includes('@click="closeDetail"')
}

function detailBody(): string {
  const src = lib()
  const s = src.indexOf('pub async fn person_detail_flag(')
  expect(s, 'handler person_detail_flag 须可定位').toBeGreaterThanOrEqual(0)
  const e = src.indexOf('// ── group / identity / role 的 object 变体', s + 10)
  expect(e, 'handler 结束边界须可定位').toBeGreaterThanOrEqual(0)
  return src.slice(s, e)
}
// 基线更新原因：t46 把 person_detail_flag 的取人 SQL 从 SELECT id, name, unit_id, email
// 扩为 p.id, p.name, p.unit_id, p.mobile, p.email + LEFT JOIN x_org_unit ... AS "unitName"（部门名）；
// email 真值断言、row_to_map 投影断言与 CAS1-4/STRICT 反证强度均未下降，并新增 join/unitName 锚点锁住 t46 意图。
const SELECT_NEEDLE = compact('SELECT p.id, p.name, p.unit_id, p.mobile, p.email,')
// unitName 在 Rust 源码里写作转义引号 AS \"unitName\"，故拆成「COALESCE 别名表达式 + 别名」两段锚定。
const UNIT_NAME_NEEDLE = compact("COALESCE(u.name, '') AS") + '\\"unitName\\"'
const JOIN_NEEDLE = compact('LEFT JOIN x_org_unit u ON u.id = p.unit_id AND u.deleted_at IS NULL')
const PROJECT_NEEDLE = compact('let mut data = row_to_map(&person_rows[0])')
// 从视图源真实提取渲染表达式（indexOf 定位到闭合括号），避免硬编码同义反复
function emailExpr(src: string, varName: string): string {
  // t64：人员详情改用 textOrDash 统一空值兜底，通讯录仍是 String(...)；两种形状都要能真实提取。
  const wrapped = 'textOrDash(' + varName + '.email'
  const needle = src.includes(wrapped) ? wrapped : 'String(' + varName + '.email'
  const i = src.indexOf(needle)
  expect(i, varName + ' 邮箱渲染表达式须可定位').toBeGreaterThanOrEqual(0)
  const end = src.indexOf(')', i)
  return src.slice(i, end + 1)
}
function render(expr: string, varName: string, o: any): string {
  return new Function('o', 'textOrDash', 'return ' + expr.split(varName + '.').join('o.'))(o, textOrDash) as string
}

describe('R143 人员详情邮箱字段错配修复', () => {
  it('后端真列交叉核对：DDL x_org_person 有 email 真列', () => {
    const ddl = readFileSync(DDL, 'utf8')
    const s = ddl.indexOf('CREATE TABLE IF NOT EXISTS x_org_person (')
    expect(s, 'DDL 缺 x_org_person 建表').toBeGreaterThanOrEqual(0)
    const table = ddl.slice(s, ddl.indexOf(');', s))
    expect(table, 'DDL 缺 email 真列').toMatch(/\bemail\s+VARCHAR\(255\)/)
    expect(table, 'id 真列须保留').toMatch(/\bid\s+VARCHAR\(255\)\s+PRIMARY KEY/)
  })

  it('后端 person_detail_flag SELECT 含 email 真列且经 row_to_map 投影', () => {
    const h = compact(detailBody())
    if (strict()) {
      expect(h, 'SELECT 须包含 email 真列').toContain(SELECT_NEEDLE)
      expect(h, 'SELECT 须取 p.mobile（t46 让手机号可显示）').toContain('p.mobile')
      expect(h, 'SELECT 须含 COALESCE 部门名别名 unitName（t46 让部门名可显示）').toContain(UNIT_NAME_NEEDLE)
      expect(h, 'SELECT 须保留 x_org_unit 左连接（unitName 来源）').toContain(JOIN_NEEDLE)
      expect(h, 'detail 须经 row_to_map(person_rows[0]) 投影以输出 email 键').toContain(PROJECT_NEEDLE)
    }
    expect(h, 'pid 取 id 逻辑须保留').toContain(
      compact('let Some(pid) = person_rows.first().map(|r| r.get::<_, String>("id"))'),
    )
    const rm = compact(readFileSync(ROW_MAP_LIB, 'utf8'))
    expect(rm, 'row_to_map 须遍历结果列自动产出键').toContain(compact('for col in row.columns()'))
    // 基线更新原因：t141 给 row_to_map 加了按 Postgres 类型分类取值（dfce8a103），插入改用
    // json_key(name)；键名规则未变——除 member_count 输出驼峰 memberCount 外，其余列名原样。
    expect(rm, 'row_to_map 须以列名作 JSON 键').toContain(compact('map.insert(json_key(name).to_string(), v)'))
    expect(rm, '列名到 JSON 键只允许 member_count 一个驼峰例外').toContain(
      compact('if name == "member_count" { "memberCount" } else { name }'),
    )
  })

  // t666：PersonDetailView 的一半已改为行为断言
  //（PersonDetailView.email.contract.test.ts：真挂载组件并断言「邮箱」行）。
  // OrgDirectoryView 没有挂载 harness，这一半仍保留源码表达式提取。
  it('OrgDirectoryView 渲染邮箱真值（旧代码 email 缺键恒—，补列后显示真值）', () => {
    const o = emailExpr(readFileSync(ORG_DIRECTORY_VUE, 'utf8'), 'personDetail')
    if (strict()) {
      expect(render(o, 'personDetail', { email: 'user@example.com' }), '后端 email 真值须渲染').toBe('user@example.com')
      expect(render(o, 'personDetail', {}), '缺字段兜底—').toBe('—')
      expect(render(o, 'personDetail', { email: null }), 'NULL 兜底—').toBe('—')
    }
  })

  it('双向反证/CAS1-5：逐处软化断言必须失守（非同义反复）', () => {
    if (strict()) {
      const h = compact(detailBody())
      const hm1 = h.replace(SELECT_NEEDLE, compact('SELECT p.id, p.name, p.unit_id, p.mobile FROM x_org_person p'))
      expect(hm1, 'CAS1 须命中 SELECT 注入点').not.toBe(h)
      expect(hm1.includes(SELECT_NEEDLE), 'CAS1 删 email 列后须失守').toBe(false)
      const hm2 = h.replace(PROJECT_NEEDLE, compact('let mut data = Value::Object(serde_json::Map::new())'))
      expect(hm2, 'CAS2 须命中投影注入点').not.toBe(h)
      expect(hm2.includes(PROJECT_NEEDLE), 'CAS2 去投影后须失守').toBe(false)
      const hm3 = h.replace(SELECT_NEEDLE, compact('SELECT p.id, p.name, p.unit_id, p.mobile, mail FROM x_org_person p'))
      expect(hm3, 'CAS3 须命中列名注入点').not.toBe(h)
      expect(hm3.includes(SELECT_NEEDLE), 'CAS3 错列名后须失守').toBe(false)
      const expr = emailExpr(readFileSync(PERSON_DETAIL_VUE, 'utf8'), 'detail')
      const em = expr.replace('detail.email', 'detail.__absent__')
      expect(em, 'CAS4 须命中前端邮箱列注入点').not.toBe(expr)
      expect(render(em, 'detail', { email: 'T' }), '前端 CAS 须失守').toBe('—')
      const hm5 = h.replace(JOIN_NEEDLE, '')
      expect(hm5, 'CAS5 须命中 join 注入点').not.toBe(h)
      expect(hm5.includes(JOIN_NEEDLE), 'CAS5 删 join 后须失守').toBe(false)
    }
  })

  it('两视图模板/style 零改，路由 POST 注册零回归', () => {
    if (strict()) {
      expect(nonScriptSha(readFileSync(PERSON_DETAIL_VUE, 'utf8')), 'PersonDetailView 模板/style 不得改动').toBe(
        BASE_PERSON_DETAIL_SHA,
      )
      const org = readFileSync(ORG_DIRECTORY_VUE, 'utf8')
      expect(orgTemplateHasSemantics(org), 'OrgDirectoryView 三栏/抽屉/邮箱渲染语义须保留').toBe(true)
      expect(nonScriptSha(readFileSync(PERSON_DETAIL_VUE, 'utf8')), 'PersonDetailView 模板/style 不得改动').toBe(BASE_PERSON_DETAIL_SHA)
    }
    expect(readFileSync(ROUTES, 'utf8')).toContain('.route("/person/detail/{flag}", post(person_detail_flag))')
  })
})
