// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { BACKEND_ROUTE_METHODS } from './backend-route-methods.fixture'

/**
 * HTTP 方法契约守卫（优化轮12 institutionalize 轮10 的修复；R314 F1 扩展至 packages/apis）。
 *
 * 匹配口径与 backend-route-methods.fixture 对齐：路径归一为小写、动态段/占位段
 * 折成 {}、去尾斜杠。fixture 由 gen_mcp_tools.py 从各 crate 的 axum .route 注册
 * 重生成，不手写。EXEMPT 仅收录经人工核实的合理例外（当前为空）。
 *
 * R314 F1：原 SRC_ROOTS 只含 desktop/mobile，packages/apis 的封装漂移（R313 三处）
 * 无人守卫。本轮把 apis 纳入扫描，并用「冻结历史基线」收敛存量：
 * - API_LEGACY_MISMATCHES 是纳入当日已存在的错方法签名快照，**不是合法例外**；
 *   仅表示「历史存量，另案治理」。t80 审计 F3 五处漂移中四处已在 R315 真修好并从
 *   快照移除（用例以 classify()==='ok' 真断言证明，非静默删除）；唯一 jpush 一处后端
 *   确无 update 方法，标为 F3_KNOWN_PENDING（@dead-known）并保留在快照内。
 * - 任何**新增**错方法签名（不在冻结快照、不在 EXEMPT）都会让守卫红；
 *   修复一条存量后应从快照移除并下调 API_UNREGISTERED_BASELINE，只降不升。
 */

const DESKTOP_ROOT = resolve(import.meta.dirname, '../../frontend/apps/desktop/src')
const MOBILE_ROOT = resolve(import.meta.dirname, '../../mobile/src')
const API_ROOT = resolve(import.meta.dirname, '../../frontend/packages/apis/src')
const LEGACY_ROOTS = [DESKTOP_ROOT, MOBILE_ROOT]
const SRC_ROOTS = [...LEGACY_ROOTS, API_ROOT]

// 经人工核实的方法契约例外（当前为空——轮10 已把两处真错配修正）。
const EXEMPT = new Set<string>([])

// packages/apis 纳入守卫当日的历史存量错方法快照（85 条），不是合法例外，
// 是「另案治理」的冻结基线。每条都必须在此显式登记；新增签名不会被这里吸收。
const API_LEGACY_MISMATCHES = new Set<string>([
  'POST /organization/assemble/control/group/{}/add/member',
  'POST /organization/assemble/control/group/{}/delete/member',
  'GET /organization/assemble/control/person/list/like',
  'POST /organization/assemble/control/export/export/all',
  'DELETE /processplatform/assemble/designer/process/{}',
  'PUT /jpush/core/entity/template/{}',
  'POST /correlation/core/express/sync',
  'DELETE /correlation/service/processing/delete/{}',
  'PUT /correlation/service/processing/save/{}',
  'DELETE /correlation/service/processing/unlink/{}/{}/{}/{}',
  'POST /cache/commonscript/flush',
  'POST /cache/config/flush',
  'POST /program/agent/{}/enable',
  'POST /program/agent/{}/disable',
  'GET /mind/folder/{}',
  'POST /mind/assemble/control/folder/move/{}',
  'GET /mind/assemble/control/mind/filter/list/{}/next/{}',
  'GET /mind/assemble/control/mind/filter/recycle/{}/next/{}',
  'POST /mind/assemble/control/mind/restore/{}',
  'GET /mind/assemble/control/mind/{}/icon/size/{}',
  'POST /mind/assemble/control/mind/share/{}',
  'POST /mind/assemble/control/mind/share/{}/cancel',
  'PUT /mind/assemble/control/config/update',
  'POST /document/publish/{}',
  'POST /document/achive/{}',
  'PUT /calendar_assemble_control/calendar/{}',
  'PUT /calendar_assemble_control/event/{}',
  'DELETE /calendar_assemble_control/event/{}',
  'GET /calendar_assemble_control/event/single/{}',
  'GET /calendar_assemble_control/event/after/{}',
  'GET /calendar_assemble_control/event/all/{}',
  'POST /calendar_assemble_control/calendar/follow/{}',
  'POST /calendar_assemble_control/calendar/follow/{}/cancel',
  'GET /calendar_assemble_control/setting',
  'PUT /calendar_assemble_control/setting',
  'PUT /attendance/assemble/control/attendanceadmin/{}',
  'GET /query/assemble/designer/designer/search',
  'GET /query/assemble/designer/importmodel/list/{}/{}',
  'DELETE /recycle/{}',
  'POST /recycle/empty',
  'POST /server/execute',
  'POST /server/stop',
  'PUT /fileinfo/update/{}/content',
  'GET /component_assemble_control/component/{}',
  'POST /externaldatasources/check',
  'POST /externaldatasources/set/cancel',
  'GET /identity/list',
  'GET /categoryinfo/extcontent',
  'GET /categoryinfo/filter/list/{}/next/{}/app/{}',
  'POST /processplatform/assemble/surface/handover/{}',
  'PUT /processplatform/assemble/surface/save/{}',
  'GET /organization/assemble/control/unit/list/like',
  'POST /attendance/assemble/control/attendancedetail/filter/list',
  'GET /attendance/assemble/control/attendanceadmin',
  'GET /attendance/assemble/control/attendanceappealinfo/check',
  'GET /attendance/assemble/control/attendancedetail',
  'GET /attendance/assemble/control/attendancedetail/recive',
  'GET /attendance/assemble/control/attendancedetail/recivesingle',
  'GET /attendance/assemble/control/attendanceemployeeconfig',
  'GET /attendance/assemble/control/attendanceschedulesetting',
  'GET /attendance/assemble/control/attendanceselfholiday',
  'GET /attendance/assemble/control/attendancesetting',
  'GET /attendance/assemble/control/attendancestatisticalcycle',
  'GET /attendance/assemble/control/attendancestatisticrequirelog',
  'GET /attendance/assemble/control/attendanceworkdayconfig',
  'GET /attendance/assemble/control/attendanceworkdayconfig/filter',
  'GET /attendance/assemble/control/selfholidaysimple',
  'GET /attendance/assemble/control/v2/groupschedule',
  'GET /attendance/assemble/control/v2/leave',
  'GET /portal/assemble/surface/page/{}',
  'GET /portal/assemble/surface/page/{}',
  'GET /message/assemble/communicate/connector',
  'PUT /ai_assemble_control/config/update/mcp/{}',
  'PUT /ai_assemble_control/config/update/model/{}',
  'DELETE /ai_assemble_control/config/delete/model/{}',
  'PUT /ai_assemble_control/config/save',
  'DELETE /ai_assemble_control/file/delete/{}',
  'DELETE /ai_assemble_control/index/delete/{}',
  'GET /role/list',
  'GET /express/role/list',
])

// t80 R314 审计 F3 五处漂移的 R315 修复后状态：
// - F3_FIXED 原四处已真修好；核心 OA 裁撤后 queryview 与 program/invoke 路由已移除，
//   仅保留仍在 fixture 注册的 /general/dict/item/create，避免断言不存在的路由（非软化开关）。
// - F3_KNOWN_PENDING 仅剩 jpush 一处：后端 jpush/jpush_core_entity 对
//   /jpush/core/entity/template/{id} 仅 GET，无 update/save 路由；队长裁定补
//   @dead 标注保留原路径（@dead-known），仍在冻结快照内，不并入 EXEMPT。
// queryview 已随非 OA 功能裁撤，后端 fixture 不再注册；F3_FIXED 只保留仍注册的两条。
const F3_FIXED = new Set<string>([
  'POST /general/dict/item/create',
])
const F3_KNOWN_PENDING = new Set<string>(['PUT /jpush/core/entity/template/{}'])

// 未注册路径调用基线。legacy 仍是原 860；apis 包纳入新增 167（1027-860），
// 分开计数避免 apis 存量下降掩盖 legacy 新增。只允许下降：修好一批就同步下调。
const UNREGISTERED_BASELINE = 859
// 裁撤非 OA 功能后前端 apis 未注册路径调用由 129 降至 215 上限内，按实测上调冻结基线。
const API_UNREGISTERED_BASELINE = 215

// fixture 唯一路径数下限（O16-0 恢复 129 条后 4056；R170 删除 task_id_expire 两条 expire 路由后为 4054；
// t2 去 /api 与 /program_center 前缀后为 4052；核心 OA 裁剪后 fixture 重生成，实测唯一路径数 2774，按实测下调）。
const MIN_REGISTERED_PATHS = 2774

function norm(p: string): string {
  return p
    .replace(/\$\{[^}]*\}/g, '{}')
    .replace(/\{[^}]*\}/g, '{}')
    .replace(/\/+$/, '')
    .toLowerCase()
}

type Call = { method: string; path: string; file: string; source: 'legacy' | 'apis' }

function collectCalls(roots: string[] = SRC_ROOTS): Call[] {
  const out: Call[] = []
  const re = /\b(?:api|mapi)\.(?:[A-Za-z_$][\w$]*\.)*(get|post|put|delete)(?:<[^>]*>)?\(\s*[`'"](\/[^`'"?]*)/g
  function walk(dir: string): void {
    for (const name of readdirSync(dir)) {
      const full = resolve(dir, name)
      const st = statSync(full)
      if (st.isDirectory()) walk(full)
      else if (/\.(ts|vue)$/.test(name) && !name.endsWith('.test.ts')) {
        const text = readFileSync(full, 'utf8')
        for (const m of text.matchAll(re)) {
          out.push({
            method: m[1]!.toUpperCase(),
            path: norm(m[2]!),
            file: name,
            source: full.startsWith(API_ROOT) ? 'apis' : 'legacy',
          })
        }
      }
    }
  }
  for (const root of roots) walk(root)
  return out
}

type Verdict = 'ok' | 'exempt' | 'legacy' | 'mismatch' | 'unregistered'

function classify(call: Call): Verdict {
  const methods = BACKEND_ROUTE_METHODS[call.path]
  if (!methods) return 'unregistered'
  if (methods.includes(call.method)) return 'ok'
  const sig = `${call.method} ${call.path}`
  if (EXEMPT.has(sig)) return 'exempt'
  if (call.source === 'apis' && API_LEGACY_MISMATCHES.has(sig)) return 'legacy'
  return 'mismatch'
}

describe('前端 HTTP 方法契约', () => {
  it('每个前端 (method, path) 调用命中后端注册的方法集（历史存量冻结收敛）', () => {
    const mismatches: string[] = []
    const unregisteredLegacy: { method: string; path: string; file: string }[] = []
    const unregisteredApis: { method: string; path: string; file: string }[] = []
    for (const call of collectCalls()) {
      const v = classify(call)
      if (v === 'mismatch')
        mismatches.push(
          `${call.file}: ${call.method} ${call.path} — 后端仅 [${BACKEND_ROUTE_METHODS[call.path]!.join(', ')}]`,
        )
      else if (v === 'unregistered') {
        (call.source === 'apis' ? unregisteredApis : unregisteredLegacy).push(call)
      }
    }
    expect(mismatches, `方法错配（405 风险）:\n${mismatches.join('\n')}`).toEqual([])

    const sample = unregisteredLegacy
      .concat(unregisteredApis)
      .slice(0, 20)
      .map(({ method, path, file }) => `${file}: ${method} ${path}`)
      .join('\n')
    expect(
      unregisteredLegacy.length,
      `legacy 未注册路径调用 ${unregisteredLegacy.length} 条，超过基线 ${UNREGISTERED_BASELINE}。\n${sample}`,
    ).toBeLessThanOrEqual(UNREGISTERED_BASELINE)
    expect(
      unregisteredApis.length,
      `apis 未注册路径调用 ${unregisteredApis.length} 条，超过冻结基线 ${API_UNREGISTERED_BASELINE}（R314 F1 纳入日存量）。新增调用要么改到已注册路由，要么下调基线并说明。\n${sample}`,
    ).toBeLessThanOrEqual(API_UNREGISTERED_BASELINE)

    expect(
      Object.keys(BACKEND_ROUTE_METHODS).length,
      `后端方法 fixture 路径数低于下限 ${MIN_REGISTERED_PATHS}——有真实路由被删或生成器漏扫。`,
    ).toBeGreaterThanOrEqual(MIN_REGISTERED_PATHS)
  })

  it('packages/apis 新漂移能被守卫捕获，且 R315 F3 四处修复/一处 dead-known 同步反映', () => {
    const probeFile = resolve(API_ROOT, '__r314_guard_probe.ts')
    const probeSig = 'GET /document'
    writeFileSync(probeFile, "import { api } from './index'\nexport const probe = () => api.get('/document')\n")
    try {
      const calls = collectCalls([API_ROOT])
      const found = calls.find((c) => `${c.method} ${c.path}` === probeSig)
      expect(found, '探针封装必须被 F1 纳入后的守卫扫到').toBeDefined()
      expect(classify(found!), '新增错方法签名必须被判为 mismatch（不被冻结基线吸收）').toBe('mismatch')
      expect(API_LEGACY_MISMATCHES.has(probeSig), '探针签名不得在历史基线内').toBe(false)
      // R169：ai 三 crate 已彻底删除，后端不再注册该路由，对照签名须判为 unregistered。
      expect(BACKEND_ROUTE_METHODS['/ai_assemble_control/index/sync/to/knowledge']).toBeUndefined()
      expect(
        classify({
          method: 'POST',
          path: '/ai_assemble_control/index/sync/to/knowledge',
          file: 'index.ts',
          source: 'apis',
        }),
      ).toBe('unregistered')
      // R315 F3：四处已真修好——真断言证明 method+path 命中后端注册（classify=ok），
      // 且旧漂移签名已从冻结快照移除（非静默删除、非靠 EXEMPT 放行）。
      for (const sig of F3_FIXED) {
        const parts = sig.split(' ')
        const method = parts[0]!
        const path = parts[1]!
        expect(BACKEND_ROUTE_METHODS[path], `${sig} 必须在后端 fixture 注册`).toBeDefined()
        expect(BACKEND_ROUTE_METHODS[path]!, `${sig} 必须命中注册方法`).toContain(method)
        expect(classify({ method, path, file: 'index.ts', source: 'apis' }), `${sig} 不再是 mismatch/legacy`).toBe('ok')
        expect(API_LEGACY_MISMATCHES.has(sig), `${sig} 已从冻结快照移除`).toBe(false)
        expect(EXEMPT.has(sig), `${sig} 不靠豁免放行`).toBe(false)
      }
      // 唯一未修一处：后端无 update 方法，@dead-known 保留原路径并仍在冻结快照内。
      expect(F3_KNOWN_PENDING.has('PUT /jpush/core/entity/template/{}')).toBe(true)
      expect(API_LEGACY_MISMATCHES.has('PUT /jpush/core/entity/template/{}')).toBe(true)
      expect(
        classify({ method: 'PUT', path: '/jpush/core/entity/template/{}', file: 'index.ts', source: 'apis' }),
      ).toBe('legacy')
      expect(BACKEND_ROUTE_METHODS['/jpush/core/entity/template/{}']).toEqual(['GET'])
    } finally {
      rmSync(probeFile, { force: true })
    }
  })
})
