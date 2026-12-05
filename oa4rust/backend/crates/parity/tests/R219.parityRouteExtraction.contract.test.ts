// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// R219 A 类：generate_parity_tests.py 的 ROUTE_RE 第 3 捕获组 (\w+) 遇 crate::
// 只截到 crate（伪 handler），首参强制双引号字面量又不认 &fmt/format! 动态路由，
// 致真实端点生成 parity__...__crate 截断测试、&fmt 端点整条漏测。
// 本测试编码 why：提取须落真实 handler 名、产物须清截断名、守卫须钉住判据；
// 静态路由与 R215-R218 已修口径不得回退。
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, mkdirSync, writeFileSync, rmSync, readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const BACKEND = resolve(import.meta.dirname, '../../..')
const SCRIPTS = resolve(BACKEND, 'scripts')
const GEN_SCRIPT = resolve(SCRIPTS, 'generate_parity_tests.py')
const CHECK_SCRIPT = resolve(SCRIPTS, 'check_generated_artifacts_up_to_date.py')
const GEN_TESTS = resolve(BACKEND, 'crates/parity/src/generated_tests.rs')
const MCP_SCRIPT = resolve(SCRIPTS, 'gen_mcp_tools.py')
const OPENAPI_SCRIPT = resolve(SCRIPTS, 'gen_openapi_paths.py')
const HANDLER_SCRIPT = resolve(SCRIPTS, 'generate_handler_tests.py')
const SELF = resolve(import.meta.dirname, 'R219.parityRouteExtraction.contract.test.ts')
const read = (p: string): string => readFileSync(p, 'utf8')
const sha = (s: string): string => createHash('sha256').update(s).digest('hex')

let fixtureDir = ''
let fixtureText = ''
let extracted: string[][] = []
let extractionError = ''
const before: Record<string, string> = {}

beforeAll(() => {
  for (const p of [GEN_SCRIPT, CHECK_SCRIPT, GEN_TESTS]) before[p] = sha(read(p))
  fixtureDir = mkdtempSync(join(tmpdir(), 'r219-parity-'))
  mkdirSync(join(fixtureDir, 'src'))
  fixtureText = [
    'use axum::routing::{get, post};',
    'pub fn r() -> Router {',
    '    Router::new()',
    '        .route(',
    '            "/api/a/{id}",',
    '            post(crate::delete_forum_body),',
    '        )',
    '        .route(&fmt("attachment/{id}"), get(u2::u2_attachment_get))',
    '        .route("/api/plain", get(plain_handler))',
    '}',
    '',
  ].join('\n')
  writeFileSync(join(fixtureDir, 'src', 'routes.rs'), fixtureText, 'utf8')
  const pyCode = [
    'import sys, json, os',
    "sys.path.insert(0, os.environ['R219_SCRIPTS'])",
    'import generate_parity_tests as g',
    "res = g.extract_routes_from_crate(__import__('pathlib').Path(os.environ['R219_FIXTURE']))",
    'if isinstance(res, tuple) and len(res) >= 1:',
    '    res = res[0]',
    'if isinstance(res, dict):',
    '    res = [[h, v[0], v[1]] for h, v in res.items()]',
    'out = []',
    'for item in res:',
    '    if isinstance(item, (list, tuple)) and len(item) == 3:',
    '        a, b, c = item[0], item[1], item[2]',
    '        if isinstance(a, str) and a.startswith("/"):',
    '            out.append([c, b, a])',
    '        else:',
    '            out.append([a, b, c])',
    'print(json.dumps(out))',
  ].join('\n')
  const r = spawnSync('python', ['-c', pyCode], {
    cwd: BACKEND,
    encoding: 'utf8',
    env: { ...process.env, R219_SCRIPTS: SCRIPTS, R219_FIXTURE: fixtureDir },
  })
  if (r.error || r.status !== 0) {
    extractionError = 'python exec failed: ' + (r.error ? r.error.message : (r.stderr ? r.stderr.trim() : 'nonzero'))
    console.error(extractionError)
    return
  }
  try {
    extracted = JSON.parse(r.stdout.trim())
  } catch (e) {
    extractionError = e instanceof Error ? e.message : String(e)
  }
})

afterAll(() => { if (fixtureDir) rmSync(fixtureDir, { recursive: true, force: true }) })

const keys = (): string[] => extracted.map((x) => String(x[0]))
const pathOf = (h: string): string => { const row = extracted.find((x) => String(x[0]) === h); return row ? String(row[2]) : '' }

describe('R219 契约面：parity 生成器 crate:: 截断与 &fmt 漏提取须修复', () => {
  it('A 提取结果须为真 handler 名（无伪 key crate）', () => {
    expect(extractionError, extractionError || 'generator call should succeed').toBe('')
    expect(keys(), 'crate:: 全限定 handler 须提取为 delete_forum_body，实得 ' + JSON.stringify(keys())).toContain('delete_forum_body')
    expect(keys(), '&fmt 动态 handler 须提取为 u2_attachment_get，实得 ' + JSON.stringify(keys())).toContain('u2_attachment_get')
    expect(keys(), '不得混入伪 handler key crate').not.toContain('crate')
  })
  it('B generated_tests.rs 截断测试名须清零且补真实 parity probe', () => {
    const g = read(GEN_TESTS)
    expect(g.includes('async fn parity__bbs_assemble_control__crate()'), '截断测试名须清零').toBe(false)
    expect(g.includes('async fn parity__bbs_assemble_control__delete_forum_body('), 'delete_forum_body probe 须生成').toBe(true)
    expect(g.includes('async fn parity__bbs_assemble_control__u2_attachment_get('), 'u2_attachment_get probe 须生成').toBe(true)
  })
  it('C check 守卫须含 parity 生成器判据而非仅字节快照', () => {
    const c = read(CHECK_SCRIPT)
    const hasCriteria = /resolve_route_path|parse_routes_from_file/.test(c) || (/crate::/.test(c) && /&fmt|format!/.test(c))
    expect(hasCriteria, 'check 脚本须含 crate::/&fmt 或权威解析判据').toBe(true)
  })
  it('CAS1 受保护：静态单字面量路由不退化', () => {
    expect(extractionError, extractionError || 'generator call should succeed').toBe('')
    expect(keys(), '静态 plain_handler 须仍被提取').toContain('plain_handler')
    expect(pathOf('plain_handler'), '静态 path 须原样 /api/plain').toBe('/api/plain')
  })
  it('CAS2 受保护：R215-R218 已修口径（权威解析）不回退', () => {
    const mcp = read(MCP_SCRIPT)
    const op = read(OPENAPI_SCRIPT)
    const hg = read(HANDLER_SCRIPT)
    for (const [name, text] of [['gen_mcp_tools', mcp], ['gen_openapi_paths', op], ['generate_handler_tests', hg]] as [string, string][]) {
      expect(text.includes('def resolve_route_path('), name + ' 须保留 resolve_route_path').toBe(true)
      expect(/&fmt|format!/.test(text), name + ' 须保留动态解析分支').toBe(true)
    }
  })
  it('CAS3 受保护：测试与 fixture 无真值连接串/真值环境变量', () => {
    const conn = /postgres:\/\/[^'"\s]+:[^'"\s]+@/
    const truthEnv = /process\.env\.(DATABASE_URL|DB_[A-Z_]+|PASSWORD|SECRET|TOKEN|PRIVATE_KEY)/
    const self = read(SELF)
    expect(conn.test(self) || conn.test(fixtureText), '不得含带口令连接串').toBe(false)
    expect(truthEnv.test(fixtureText), 'fixture 不得读真值环境变量').toBe(false)
    expect(/DATABASE|PASSWORD|SECRET|PRIVATE_KEY/.test(fixtureText), 'fixture 仅占位不写真值名').toBe(false)
  })
  it('CAS4 受保护：不触碰禁区（out-of-scope 源文件字节不变）', () => {
    for (const p of [GEN_SCRIPT, CHECK_SCRIPT, GEN_TESTS]) {
      expect(sha(read(p)), p + ' 内容须未被测试改动').toBe(before[p])
    }
    expect(fixtureDir.startsWith(tmpdir()), 'fixture 须落在系统临时目录而非仓库').toBe(true)
  })
})
