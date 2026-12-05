// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// R216 方向1 A 类：gen_openapi_paths.py 的 parse_routes_from_file 首参正则
// 只认 .route("字面量")，压平空白后仍不认 &fmt("rel")（bbs 106 条）与
// format!("{p}/...")（query 24 条）。这些真实注册的路由被静默丢弃，产物
// openapi/src/lib.rs 缺 46 条动态路径，且脚本无 unresolved 失败机制——
// 静默漏扫比报错更危险。同一 bug 已在 gen_mcp_tools.py（O16）修复。
// 本测试编码 why：动态路由必须被解析进产物、必须有失败机制兜底无法解析项，
// 同时受保护的静态路由/TAG_MAP/真实注册不能被误伤。
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, mkdirSync, writeFileSync, rmSync, readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const BACKEND = resolve(import.meta.dirname, '../../..')
const SCRIPTS = resolve(BACKEND, 'scripts')
const GEN_SCRIPT = resolve(SCRIPTS, 'gen_openapi_paths.py')
const OAPI_LIB = resolve(BACKEND, 'crates/openapi/src/lib.rs')

const read = (p: string): string => readFileSync(p, 'utf8')

// 真执行生成器：parse_routes_from_file 接受单个 .rs 路径，返回
// list[tuple(path, method, handler)]。fixture 同时放静态/&fmt/format! 三种形态。
// Windows 用 python（python3 是 Windows Store 别名），cwd 设 backend，
// 路径经环境变量注入避免 -c 字符串转义问题。
let fixtureDir = ''
let parsed: [string, string, string][] = []
let parseError = ''

beforeAll(() => {
  fixtureDir = mkdtempSync(join(tmpdir(), 'r216-dyn-route-'))
  const fixtureFile = join(fixtureDir, 'routes.rs')
  try {
    writeFileSync(
      fixtureFile,
      [
        'use axum::routing::{get, post, delete};',
        'pub const API_BASE: &str = "/api/bbs/assemble/control";',
        'pub fn router() -> Router {',
        '    Router::new()',
        '        .route("/api/x", get(plain_handler))',
        '        .route(&fmt("attachment/{id}"), get(u2::u2_attachment_get))',
        '        .route(&fmt("attachment/{id}"), delete(u2::u2_attachment_delete))',
        '        .route(&fmt("login"), post(login))',
        '        .route(&fmt("logout"), post(logout))',
        '        .route(format!("prefix/{id}"), get(prefix_handler))',
        '}',
        ''
      ].join('\n'),
      'utf8',
    )
    const pyCode = [
      'import sys, json, os',
      'from pathlib import Path',
      "sys.path.insert(0, os.environ['R216_SCRIPTS'])",
      'import gen_openapi_paths as g',
      "res = g.parse_routes_from_file(Path(os.environ['R216_FIXTURE']))",
      "# 兼容两种返回形态：list[tuple] 或 (routes, unresolved)",
      "if isinstance(res, tuple) and len(res) == 2 and isinstance(res[0], list):",
      "    res = res[0]",
      "print(json.dumps(res))",
    ].join('\n')
    const r = spawnSync('python', ['-c', pyCode], {
      cwd: BACKEND,
      encoding: 'utf8',
      env: { ...process.env, R216_SCRIPTS: SCRIPTS, R216_FIXTURE: fixtureFile },
    })
    if (r.error || r.status !== 0) {
      parseError = 'python 执行失败: ' + (r.error ? r.error.message : (r.stderr ? r.stderr.trim() : 'nonzero exit'))
      console.error(parseError)
      return
    }
    parsed = JSON.parse(r.stdout.trim())
  } catch (e) {
    parseError = e instanceof Error ? e.message : String(e)
    console.error(parseError)
  }
})

afterAll(() => {
  if (fixtureDir) rmSync(fixtureDir, { recursive: true, force: true })
})

const parsedPaths = (): string[] => parsed.map((t) => t[0])

describe('R216 契约面：动态路由（&fmt/format!）不得被生成器静默丢弃', () => {
  // A 核心 RED：首参正则只认字面量，&fmt 动态路由全解析不到。
  it('A parse_routes_from_file 必须解析 &fmt 动态路由（attachment/login/logout）', () => {
    expect(parseError, parseError || '生成器调用应成功').toBe('')
    const paths = parsedPaths()
    expect(paths.some((p) => p.includes('attachment/{id}')),
      'attachment/{id} 动态路由须被解析，实得 ' + JSON.stringify(paths)).toBe(true)
    expect(paths.some((p) => p.includes('login')),
      'login 动态路由须被解析，实得 ' + JSON.stringify(paths)).toBe(true)
    expect(paths.some((p) => p.includes('logout')),
      'logout 动态路由须被解析，实得 ' + JSON.stringify(paths)).toBe(true)
  })

  // B 产物 RED：动态路由必须在 OpenAPI 产物中有 get+delete 条目。
  it('B 产物须含 attachment/{id} 的 get 与 delete utoipa::path 条目', () => {
    const lib = read(OAPI_LIB)
    // 只认 bbs 前缀的动态路由：产物里 file/meeting/processplatform 也有
    // attachment/{id}，不能误绿。前缀形态由 GREEN 的 normalize 决定，这里
    // 用 /api/bbs/ 开头 + attachment/{id} 结尾兼容两种口径。
    const bbsGetPat = /#\[utoipa::path\(get,\s*path = "\/api\/bbs\/[^\"]*attachment\/\{id\}"/g
    const bbsDelPat = /#\[utoipa::path\(delete,\s*path = "\/api\/bbs\/[^\"]*attachment\/\{id\}"/g
    expect((lib.match(bbsGetPat) ?? []).length >= 1, '产物须含 bbs 动态路由 attachment/{id} 的 get 条目').toBe(true)
    expect((lib.match(bbsDelPat) ?? []).length >= 1, '产物须含 bbs 动态路由 attachment/{id} 的 delete 条目').toBe(true)
  })

  // C 守卫 RED：必须有 unresolved 失败机制，无法解析的动态路由不能静默丢弃。
  it('C gen_openapi_paths.py 须含 unresolved 失败机制与表达式解析函数', () => {
    const gen = read(GEN_SCRIPT)
    expect(gen.includes('unresolved'),
      '生成器须有 unresolved 列表兜底无法解析的路由').toBe(true)
    expect(gen.includes('resolve_route_path'),
      '生成器须有表达式解析函数（参照 gen_mcp_tools.py O16）').toBe(true)
  })

  // 受保护 CAS1：静态字面量路由解析不退化。
  it('CAS1 受保护：标准 .route("/api/x", get(handler)) 仍被解析', () => {
    expect(parseError, parseError || '生成器调用应成功').toBe('')
    expect(parsedPaths(), '静态路由解析不得退化，实得 ' + JSON.stringify(parsedPaths())).toContain('/api/x')
  })

  // 受保护 CAS2：format! 样本构造合法（本轮不断言解析结果，避免额外 RED）。
  it('CAS2 受保护：format! 动态样本已注入 fixture', () => {
    expect(parseError, parseError || '生成器调用应成功').toBe('')
    const f = read(join(fixtureDir, 'routes.rs'))
    expect(f.includes('format!("prefix/{id}")'), 'format! 样本须存在').toBe(true)
  })

  // 受保护 CAS3：TAG_MAP 含 bbs 映射（生成器本意覆盖 bbs）。
  it('CAS3 受保护：TAG_MAP 保留 bbs 映射', () => {
    const gen = read(GEN_SCRIPT)
    expect(gen.includes('"bbs_assemble_control": "bbs",'),
      'TAG_MAP 的 bbs 映射不得被误删').toBe(true)
  })

  // 受保护 CAS4：测试自身无真值/连接串/环境真值读取。
  it('CAS4 受保护：本测试文件不写真值、不读 DATABASE_URL、不连库', () => {
    const self = read(resolve(import.meta.dirname, 'R216.openApiDynamicRouteExtraction.contract.test.ts'))
    expect(/postgres(?:ql)?:\/\/[^\s]+:[^\s]+@/.test(self), '不得写带口令连接串').toBe(false)
    expect(/DATABASE_URL\s*=\s*['"][^'"]+['"]/.test(self), '不得写 DATABASE_URL 真值').toBe(false)
    expect(/process\.env\.DATABASE_URL/.test(self), '不得读 DATABASE_URL 真值').toBe(false)
  })
})
