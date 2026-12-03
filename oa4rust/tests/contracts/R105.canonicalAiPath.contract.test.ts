// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// R105 后端 API 规范前缀 /api/ai/... 新增 + 旧 alias 零死链的活契约。
// 静态源码级断言：routes.rs 路由注册 / generated_routes.rs 重生成 / 两 fixture 同步。
// 双向反证：__R105_STRICT__=false 软化新增路径断言，证明硬断言确为拦点；
// it3「旧 alias 全保留」不受 STRICT 影响，是软化时仍跑的恒真锚点。

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const STRICT = (globalThis as Record<string, unknown>).__R105_STRICT__ !== false

const ROOT = resolve(import.meta.dirname, '../..')
const ROUTES = resolve(ROOT, 'backend/crates/ai_assemble_control/src/routes.rs')
const GENERATED = resolve(ROOT, 'backend/crates/mcp_server/src/generated_routes.rs')
const METHODS_FIXTURE = resolve(import.meta.dirname, 'backend-route-methods.fixture.ts')
const REGISTERED_FIXTURE = resolve(import.meta.dirname, 'backend-registered-routes.fixture.ts')

const routesSrc = readFileSync(ROUTES, 'utf8')
const generatedSrc = readFileSync(GENERATED, 'utf8')
const methodsFixture = readFileSync(METHODS_FIXTURE, 'utf8')
const registeredFixture = readFileSync(REGISTERED_FIXTURE, 'utf8')

const compact = (s: string): string => s.replace(/\s+/g, '')
const routesC = compact(routesSrc)

function between(src: string, start: string, end: string): string {
  const s = src.indexOf(start)
  if (s < 0) throw new Error('missing ' + start)
  const e = src.indexOf(end, s)
  if (e < 0) throw new Error('missing ' + end + ' after ' + start)
  return src.slice(s, e + end.length)
}

const CANON_GET = '"/api/ai/assemble/config/get/mcp/{id}"'
const CANON_LIST = '"/api/ai/assemble/config/list/mcp/paging/{page}/size/{size}"'
const HANDLER_GET = 'config_get_mcp_flag'
const HANDLER_LIST = 'config_list_mcp_paging_page_size_size'

describe('R105 canonical AI API path + legacy alias parity', () => {
  it('新规范路径已在 routes.rs 注册且参数名统一为 {id}', () => {
    if (STRICT) {
      expect(routesC).toContain('.route(' + CANON_GET + ',get(' + HANDLER_GET + '),)')
      expect(routesC).toContain('.route(' + CANON_LIST + ',get(' + HANDLER_LIST + '),)')
      expect(routesC).not.toContain('/api/ai/assemble/config/get/mcp/{flag}')
    }
  })

  it('新规范路径与旧 alias 指向同一 handler（行为一致，零逻辑改动）', () => {
    if (STRICT) {
      const canonBlock = compact(between(routesSrc, CANON_GET, '),'))
      const legacyBlock = compact(between(routesSrc, '"/api/ai/config/get/mcp/{flag}"', '))'))
      expect(canonBlock).toContain('get(' + HANDLER_GET + ')')
      expect(legacyBlock).toContain('get(' + HANDLER_GET + ')')
    }
  })

  it('旧三前缀 alias 全部保留（零死链，向后兼容）', () => {
    expect(routesC).toContain('.route("/api/ai_assemble_control/config/get/mcp/{flag}",get(' + HANDLER_GET + '),)')
    expect(routesC).toContain('.route("/api/ai/assemble/control/config/get/mcp/{id}",get(' + HANDLER_GET + '),)')
    expect(routesC).toContain('.route("/api/ai/config/get/mcp/{flag}",get(' + HANDLER_GET + '))')
    expect(routesC).toContain('.route("/api/ai_assemble_control/config/list/mcp/paging/{page}/size/{size}",get(' + HANDLER_LIST + '),)')
    expect(routesC).toContain('.route("/api/ai/assemble/control/config/list/mcp/paging/{page}/size/{size}",get(' + HANDLER_LIST + '),)')
    expect(routesC).toContain('.route("/api/ai/config/list/mcp/paging/{page}/size/{size}",get(' + HANDLER_LIST + '),)')
  })

  it('generated_routes.rs 已重生成含新规范路径 tool_name', () => {
    if (STRICT) {
      expect(generatedSrc).toContain('legacy_ai_assemble_control_ai_assemble_config_get_mcp_id')
      expect(generatedSrc).toContain('legacy_ai_assemble_control_ai_assemble_config_list_mcp_paging_page_size_size')
      expect(generatedSrc).toContain(CANON_GET)
      expect(generatedSrc).toContain(CANON_LIST)
    }
  })

  it('两 fixture 已同步含新规范路径条目', () => {
    if (STRICT) {
      expect(methodsFixture).toContain("'/api/ai/assemble/config/get/mcp/{}': ['GET']")
      expect(methodsFixture).toContain("'/api/ai/assemble/config/list/mcp/paging/{}/size/{}': ['GET']")
      expect(registeredFixture).toContain("'/api/ai/assemble/config/get/mcp/{id}'")
      expect(registeredFixture).toContain("'/api/ai/assemble/config/list/mcp/paging/{page}/size/{size}'")
    }
  })
})
