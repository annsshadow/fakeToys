// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R170 RED 契约测试：task_id_expire handler 整体删除（test-first）。
 *
 * 业务意图（why）：
 * task_id_expire 是 o2server 契约的任务过期短路径，与 task_id_pass_expired（另一条真实端点）
 * 名字相邻但语义不同。R170 授权整体删除 task_id_expire：函数 + 写副作用 + 两条路由 +
 * 生成物两条 tool_name + security_gate_tests 引用必须一起归零，不能只删函数留下孤儿登记
 * （否则虚增 MCP 契约面）。受保护的 task_id_pass_expired 必须原样保留，防止整体删除误伤。
 *
 * 判定口径：可删 ⟺ 该 handler 的全部痕迹归零；受保护项恒在。
 * 当前工作树尚未删除，故“待删目标须归零”断言为 RED；CAS 用内存字符串注入证明判定函数
 * 双向有效，不写工作树。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const LIB = resolve(import.meta.dirname, '../src/lib.rs')
const ROUTES = resolve(import.meta.dirname, '../src/routes.rs')
const GEN = resolve(import.meta.dirname, '../../mcp_server/src/generated_routes.rs')
const GATE = resolve(import.meta.dirname, '../src/security_gate_tests.rs')

const compact = (s: string) => s.replace(/\s+/g, '')
const lib = () => readFileSync(LIB, 'utf8')
const routes = () => readFileSync(ROUTES, 'utf8')
const gen = () => readFileSync(GEN, 'utf8')
const gate = () => readFileSync(GATE, 'utf8')
const count = (s: string, sub: string) => s.split(sub).length - 1

// ── 待删目标字面量 ─────────────────────────────────────────
const EXPIRE_FN = 'pub async fn task_id_expire('
const EXPIRE_WRITE = '&[&"expired", &id]' // expire 写 "expired"；pass_expired 写 "pending"
const EXPIRE_UPDATE = 'UPDATE x_task SET task_status = $1 WHERE id = $2'
const EXPIRE_ROUTE_GUARD = 'get(crate::task_id_expire)' // compact 后匹配
const TOOL_EXPIRE_ID = 'legacy_processplatform_service_processing_processplatform_service_processing_task_expire_id'
const TOOL_ID_EXPIRE = 'legacy_processplatform_service_processing_processplatform_service_processing_task_id_expire'
const GATE_REF = 'crate::task_id_expire('

// ── 受保护字面量 ───────────────────────────────────────────
const PASS_FN = 'pub async fn task_id_pass_expired('
const PASS_ROUTE_GUARD = 'get(crate::task_id_pass_expired)'
const TOOL_PASS_EXPIRED = 'legacy_processplatform_service_processing_processplatform_service_processing_task_id_pass_expired'

// 判定函数：待删目标是否仍存在（GREEN 后须全部为 false/0）
const expireFnPresent = (s: string) => compact(s).includes(compact(EXPIRE_FN))
const expireWritePresent = (s: string) => {
  const c = compact(s)
  const start = c.indexOf(compact(EXPIRE_FN))
  const end = c.indexOf(compact(PASS_FN), start)
  const body = start >= 0 ? (end > start ? c.slice(start, end) : c.slice(start)) : ''
  return body.includes(compact(EXPIRE_UPDATE)) && body.includes(compact(EXPIRE_WRITE))
}
const expireRouteCount = (s: string) => count(compact(s), compact(EXPIRE_ROUTE_GUARD))
const expireToolPresent = (s: string) => s.includes(TOOL_EXPIRE_ID) && s.includes(TOOL_ID_EXPIRE)
const gateRefPresent = (s: string) => s.includes(GATE_REF) && s.includes('"task_id_expire"')
const protectedPresent = (libS: string, routesS: string, genS: string) =>
  compact(libS).includes(compact(PASS_FN)) &&
  count(compact(routesS), compact(PASS_ROUTE_GUARD)) >= 2 &&
  genS.includes(TOOL_PASS_EXPIRED)

describe('R170 task_id_expire 整体删除：可删目标归零 + 受保护项保留', () => {
  it('可删目标：函数+写副作用+两路由+两tool_name+gate引用须全部归零（RED：当前仍存在→失败）', () => {
    // why：整体删除要求痕迹归零；任一处残留都会虚增 MCP 契约面或留下审计引用，故逐项断言。
    expect(expireFnPresent(lib()), 'lib.rs task_id_expire 函数须删除').toBe(false)
    expect(expireWritePresent(lib()), 'lib.rs task_id_expire 写副作用（expired）须删除').toBe(false)
    expect(expireRouteCount(routes()), 'routes.rs 两条 task_id_expire 路由须删除').toBe(0)
    expect(expireToolPresent(gen()), 'generated_routes.rs 两条 task_id_expire tool_name 须删除').toBe(false)
    expect(gateRefPresent(gate()), 'security_gate_tests.rs task_id_expire 引用须清理').toBe(false)
  })

  it('受保护项：task_id_pass_expired 函数+两路由+相邻 tool_name 须保留（恒通过）', () => {
    // why：task_id_pass_expired 是另一条真实端点，名字相邻但语义不同，整体删除不得误伤。
    expect(compact(lib()).includes(compact(PASS_FN)), 'task_id_pass_expired 函数须保留').toBe(true)
    expect(count(compact(routes()), compact(PASS_ROUTE_GUARD)), '两条 pass_expired 路由须保留').toBe(2)
    expect(gen().includes(TOOL_PASS_EXPIRED), '相邻 pass_expired tool_name 须保留').toBe(true)
    expect(protectedPresent(lib(), routes(), gen()), '受保护项聚合须成立').toBe(true)
  })

  it('CAS1-CAS3 双向反证：注入待删痕迹须被判定函数捕捉（内存注入，不写工作树）', () => {
    // why：证明每个“归零”断言能真实捕捉回归，而非恒真。
    // CAS1 生成物两 tool_name：先构造干净版本再注入（按字面量移除，规避换行差异）。
    const cleanGen = gen().split(TOOL_EXPIRE_ID).join('').split(TOOL_ID_EXPIRE).join('')
    expect(expireToolPresent(cleanGen), 'CAS1 干净生成物须无目标 tool_name').toBe(false)
    const anchorTool = 'tool_name: "' + TOOL_PASS_EXPIRED + '"'
    expect(cleanGen.includes(anchorTool), 'CAS1 注入锚点须存在').toBe(true)
    const injectedGen = cleanGen.replace(
      anchorTool,
      'tool_name: "' + TOOL_EXPIRE_ID + '",\n        tool_name: "' + TOOL_ID_EXPIRE + '",\n        ' + anchorTool,
    )
    expect(expireToolPresent(injectedGen), 'CAS1 注入两 tool_name 须被捕捉').toBe(true)

    // CAS2 lib.rs 函数签名+写副作用：GREEN 后 expire 函数已删，改为在干净 lib 的 PASS_FN 锚点前注入 expire 函数块。
    // why：证明“归零”断言不是恒真——注入含签名+写副作用的块后，两个判定函数须翻转为 true。
    const cLib = compact(lib())
    expect(expireFnPresent(cLib), 'CAS2 干净 lib 须无 expire 函数').toBe(false)
    expect(expireWritePresent(cLib), 'CAS2 干净 lib 须无 expire 写副作用').toBe(false)
    const passAnchor = compact(PASS_FN)
    expect(cLib.includes(passAnchor), 'CAS2 注入锚点 PASS_FN 须存在').toBe(true)
    const expireBlock = compact(
      '#[allow(non_snake_case)]\n' + EXPIRE_FN +
      'pool: PgPool, id: String) -> Result<()> {\n' +
      'sqlx::query("' + EXPIRE_UPDATE + '").bind(' + EXPIRE_WRITE + ').execute(&pool).await?;\n' +
      'Ok(())\n}\n'
    )
    const injectedLib = cLib.replace(passAnchor, expireBlock + passAnchor)
    expect(injectedLib, 'CAS2 须命中注入点').not.toBe(cLib)
    expect(expireFnPresent(injectedLib), 'CAS2 注入 expire 函数签名须被捕捉').toBe(true)
    expect(expireWritePresent(injectedLib), 'CAS2 注入 expire 写副作用须被捕捉').toBe(true)

    // CAS3 routes.rs 路由：GREEN 后 expire 路由已删，改为在干净 routes 的 pass_expired 锚点前注入一条。
    // why：证明“归零”断言不是恒真——注入一条 expire 路由后 expireRouteCount 须翻转为 1。
    const cRoutes = compact(routes())
    expect(count(cRoutes, compact(EXPIRE_ROUTE_GUARD)), 'CAS3 干净 routes 须无 expire 路由').toBe(0)
    const route1 = compact('.route("/api/processplatform/service/processing/task/expire/{id}", get(crate::task_id_expire))')
    const anchorRoute = compact('.route("/api/processplatform/service/processing/task/{id}/pass/expired", get(crate::task_id_pass_expired))')
    expect(cRoutes.includes(anchorRoute), 'CAS3 注入锚点 PASS 路由须存在').toBe(true)
    const injectedRoutes = cRoutes.replace(anchorRoute, route1 + anchorRoute)
    expect(injectedRoutes, 'CAS3 须命中注入点').not.toBe(cRoutes)
    expect(count(injectedRoutes, compact(EXPIRE_ROUTE_GUARD)), 'CAS3 注入路由须被捕捉').toBe(1)
  })

  it('CAS4 反向：误删 pass_expired 须被受保护断言捕捉（内存注入，不写工作树）', () => {
    // why：证明“受保护”断言不是恒真——删掉它就会失守。
    const broken = lib().replace(PASS_FN, 'pub async fn task_id_pass_expired_REMOVED(')
    expect(broken, 'CAS4 须命中误删注入点').not.toBe(lib())
    expect(compact(broken).includes(compact(PASS_FN)), 'CAS4 误删 pass_expired 须被保护断言捕捉').toBe(false)
    expect(protectedPresent(broken, routes(), gen()), 'CAS4 聚合保护断言须失守').toBe(false)
  })
})
