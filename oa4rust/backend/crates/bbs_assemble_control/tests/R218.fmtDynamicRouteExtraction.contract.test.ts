// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// R218 A 类：generate_handler_tests.py 的 extract_routes 首参正则强制双引号字面量，
// 无法匹配 &fmt("...") / format!(...) 动态路由，致真实 handler 被误判
// not-accessible 落入 SKIPPED。本测试编码 why：动态路由首参必须被表达式解析、
// 产物不得误判不可达、守卫须钉住判据；R215 crate:: 前缀与 R217 跨行不得回退。
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, mkdirSync, writeFileSync, rmSync, readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const BACKEND = resolve(import.meta.dirname, '../../..')
const SCRIPTS = resolve(BACKEND, 'scripts')
const TESTS_GENERATED = resolve(BACKEND, 'crates/bbs_assemble_control/src/tests_generated.rs')
const ROUTES_RS = resolve(BACKEND, 'crates/bbs_assemble_control/src/routes.rs')
const CHECK_SCRIPT = resolve(SCRIPTS, 'check_generated_tests_up_to_date.py')
const MCP_SCRIPT = resolve(SCRIPTS, 'gen_mcp_tools.py')
const OPENAPI_SCRIPT = resolve(SCRIPTS, 'gen_openapi_paths.py')
const read = (p: string): string => readFileSync(p, 'utf8')

let fixtureDir = ''
let extracted: Record<string, [string, string]> = {}
let extractionError = ''

beforeAll(() => {
  fixtureDir = mkdtempSync(join(tmpdir(), 'r218-fmt-'))
  try {
    mkdirSync(join(fixtureDir, 'src'))
    writeFileSync(join(fixtureDir, 'src', 'routes.rs'), [
      'use axum::routing::{get, post, delete};',
      'pub fn r() -> Router {',
      '    Router::new()',
      '        .route(&fmt("attachment/{id}"), get(u2::u2_attachment_get))',
      '        .route(format!("x/{}"), post(plain_handler))',
      '        .route("/api/single", get(crate::plain_literal))',
      '        .route(',
      '            "/api/multi",',
      '            delete(crate::multiline_handler),',
      '        )',
      '}',
      '',
    ].join('\n'), 'utf8')
    const pyCode = [
      'import sys, json, os',
      "sys.path.insert(0, os.environ['R218_SCRIPTS'])",
      'import generate_handler_tests as g',
      "res = g.extract_routes(os.environ['R218_FIXTURE'])",
      'if isinstance(res, tuple) and len(res) >= 1 and isinstance(res[0], dict):',
      '    res = res[0]',
      'print(json.dumps(res))',
    ].join('\n')
    const r = spawnSync('python', ['-c', pyCode], {
      cwd: BACKEND,
      encoding: 'utf8',
      env: { ...process.env, R218_SCRIPTS: SCRIPTS, R218_FIXTURE: fixtureDir },
    })
    if (r.error || r.status !== 0) {
      extractionError = 'python exec failed: ' + (r.error ? r.error.message : (r.stderr ? r.stderr.trim() : 'nonzero'))
      console.error(extractionError)
      return
    }
    extracted = JSON.parse(r.stdout.trim())
  } catch (e) {
    extractionError = e instanceof Error ? e.message : String(e)
    console.error(extractionError)
  }
})

afterAll(() => { if (fixtureDir) rmSync(fixtureDir, { recursive: true, force: true }) })

const keys = (): string[] => Object.keys(extracted)
const pathOf = (h: string): string => String(JSON.stringify(extracted[h] ?? ''))

describe('R218 契约面：&fmt/format! 动态路由不得被生成器静默丢弃', () => {
  it('A extract_routes 必须表达式解析 &fmt/format! 动态首参', () => {
    expect(extractionError, extractionError || 'generator call should succeed').toBe('')
    expect(keys(), '动态 &fmt handler 须被提取，实得 ' + JSON.stringify(extracted)).toContain('u2_attachment_get')
    expect(keys(), '动态 format! handler 须被提取，实得 ' + JSON.stringify(extracted)).toContain('plain_handler')
    expect(pathOf('u2_attachment_get'), '&fmt 首参须解析为 attachment/{id}').toContain('attachment')
    expect(pathOf('plain_handler'), 'format! 首参须解析为 x/{} 形态').toContain('x/')
  })
  it('B tests_generated.rs 三条误判 SKIPPED 须清零且有 route-presence probe', () => {
    const g = read(TESTS_GENERATED)
    for (const name of ['u2_attachment_get', 'get_forum', 'forum_view_all']) {
      expect(g.includes('    // SKIPPED: ' + name + ' not accessible'), name + ' 不得误判不可达').toBe(false)
      expect(g.includes('async fn test_' + name), name + ' 须生成 probe').toBe(true)
    }
  })
  it('C check 脚本须含 &fmt/format! 动态路由识别判据', () => {
    const c = read(CHECK_SCRIPT)
    expect(/&fmt|format!|resolve_route_path/.test(c), 'check 脚本须含动态路由判据').toBe(true)
    expect(c.includes('extract_routes'), 'check 脚本须对 extract_routes 判据自检').toBe(true)
  })
  it('CAS1 受保护：R215 crate:: 前缀与 R217 跨行单字面量不退化', () => {
    expect(extractionError, extractionError || 'generator call should succeed').toBe('')
    expect(keys(), 'crate:: 单字面量 handler 须提取').toContain('plain_literal')
    expect(keys(), '跨行单字面量 handler 须提取').toContain('multiline_handler')
    expect(keys(), '不得混入伪 handler key crate').not.toContain('crate')
  })
  it('CAS2 受保护：权威脚本 resolve_route_path 定义不回退', () => {
    const mcp = read(MCP_SCRIPT)
    const op = read(OPENAPI_SCRIPT)
    expect(mcp.includes('def resolve_route_path('), 'gen_mcp_tools 须保留 resolve_route_path').toBe(true)
    expect(/&fmt|format!/.test(mcp), 'gen_mcp_tools resolve 须含 &fmt/format! 分支').toBe(true)
    expect(op.includes('def resolve_route_path('), 'gen_openapi_paths 须保留 resolve_route_path').toBe(true)
    expect(/&fmt|format!/.test(op), 'gen_openapi_paths resolve 须含 &fmt/format! 分支').toBe(true)
  })
  it('CAS3 受保护：被测源码/probe 不含真值连接串与真值环境变量', () => {
    const g = read(TESTS_GENERATED)
    const c = read(CHECK_SCRIPT)
    const conn = /postgres:\/\/[^'\"\s]+:[^'\"\s]+@/
    const truthEnv = /process\.env\.(DATABASE_URL|DB_[A-Z_]+|PASSWORD|SECRET|TOKEN|PRIVATE_KEY)/
    expect(conn.test(g) || conn.test(c), '源码不得含带口令连接串').toBe(false)
    expect(truthEnv.test(g) || truthEnv.test(c), '源码不得读真值环境变量').toBe(false)
  })
  it('CAS4 受保护：&fmt 隔离——字面量路由首参按原样解析', () => {
    expect(extractionError, extractionError || 'generator call should succeed').toBe('')
    expect(pathOf('plain_literal'), '字面量路由 path 须原样为 /api/single').toContain('/api/single')
    expect(pathOf('plain_literal'), '字面量路由不得被当动态解析').not.toContain('fmt')
  })
})
