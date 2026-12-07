// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// R217 A 类：generate_handler_tests.py 首参正则 .route(" 要求 .route( 后紧跟
// 双引号，匹配不到跨行写法 .route( 换行 "path" 换行 delete(handler)。
// 真实注册的 delete_control_rule 因此被误判 not-accessible，产物落入 SKIPPED。
// 本测试编码 why：跨行注册的 handler 必须被提取、产物不得误判不可达、
// 守卫必须钉住判据；R215 crate:: 前缀支持不得回退，&fmt 动态路由不在本轮范围。
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, mkdirSync, writeFileSync, rmSync, readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const BACKEND = resolve(import.meta.dirname, '../../..')
const SCRIPTS = resolve(BACKEND, 'scripts')
const TESTS_GENERATED = resolve(BACKEND, 'crates/attendance_assemble_control/src/tests_generated.rs')
const ROUTES_RS = resolve(BACKEND, 'crates/attendance_assemble_control/src/routes.rs')
const CHECK_SCRIPT = resolve(SCRIPTS, 'check_generated_tests_up_to_date.py')
const read = (p: string): string => readFileSync(p, 'utf8')

// 真执行生成器 extract_routes(crate_dir)；该函数扫 crate_dir 下所有 .rs，
// 故 fixture 按约定建 src/ 子目录。Windows 用 python（python3 是商店别名）。
let fixtureDir = ''
let extracted: Record<string, [string, string]> = {}
let extractionError = ''

beforeAll(() => {
  fixtureDir = mkdtempSync(join(tmpdir(), 'r217-multiline-'))
  try {
    mkdirSync(join(fixtureDir, 'src'))
    writeFileSync(join(fixtureDir, 'src', 'routes.rs'), [
      'use axum::routing::{get, delete};',
      'pub fn router() -> Router {',
      '    Router::new()',
      '        .route(',
      '            "/api/multiline/rule/{id}",',
      '            delete(crate::delete_control_rule),',
      '        )',
      '        .route("/api/single", get(crate::plain_handler))',
      '}',
      ''
    ].join('\n'), 'utf8')
    const pyCode = [
      'import sys, json, os',
      "sys.path.insert(0, os.environ['R217_SCRIPTS'])",
      'import generate_handler_tests as g',
      "print(json.dumps(g.extract_routes(os.environ['R217_FIXTURE'])))",
    ].join('\n')
    const r = spawnSync('python', ['-c', pyCode], {
      cwd: BACKEND,
      encoding: 'utf8',
      env: { ...process.env, R217_SCRIPTS: SCRIPTS, R217_FIXTURE: fixtureDir },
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

describe('R217 契约面：跨行 route 注册不得被生成器静默丢弃', () => {
  it('A extract_routes 必须提取跨行注册的 delete_control_rule', () => {
    expect(extractionError, extractionError || 'generator call should succeed').toBe('')
    expect(keys(), '跨行 delete_control_rule 须被提取，实得 ' + JSON.stringify(extracted)).toContain('delete_control_rule')
    expect(keys(), '不得混入伪 handler key crate').not.toContain('crate')
  })
  it('B tests_generated.rs 不得有 delete_control_rule 的 SKIPPED，须有 route-presence probe', () => {
    const g = read(TESTS_GENERATED)
    expect(g.includes('    // SKIPPED: delete_control_rule not accessible'), '跨行注册端点不得被误判不可达').toBe(false)
    expect(g.includes('async fn test_delete_control_rule'), '跨行端点须生成 route-presence probe').toBe(true)
  })
  it('C check 脚本须含跨行 route 识别判据', () => {
    const c = read(CHECK_SCRIPT)
    expect(/multiline|cross.?line|跨行/.test(c), 'check 脚本须含跨行 route 判据').toBe(true)
    expect(c.includes('extract_routes'), 'check 脚本须对 extract_routes 判据自检').toBe(true)
  })
  it('CAS1 受保护：标准单行 route 解析不退化', () => {
    expect(extractionError, extractionError || 'generator call should succeed').toBe('')
    expect(keys(), '单行 route 解析不得退化，实得 ' + JSON.stringify(extracted)).toContain('plain_handler')
  })
  it('CAS2 受保护：R215 crate:: 前缀不退化（提取纯 handler 名）', () => {
    expect(extractionError, extractionError || 'generator call should succeed').toBe('')
    expect(keys(), 'crate:: 前缀须被剥离为纯 handler 名').toContain('plain_handler')
    expect(keys(), '不得回退到只捕获 crate').not.toContain('crate')
  })
  it('CAS3 受保护：本测试不写真值、不读环境真值、不连库', () => {
    const self = read(resolve(import.meta.dirname, 'R217.multilineRouteExtraction.contract.test.ts'))
    expect(self.includes('postgres' + '://'), '不得写连接串').toBe(false)
    expect(self.includes('DATABASE' + '_URL'), '不得写环境变量真值名').toBe(false)
    expect(/process\.env\.(DATABASE|DB_|PASSWORD|SECRET|TOKEN|PRIVATE)/.test(self), '不得读真值类环境变量').toBe(false)
  })
  it('CAS4 受保护：范围隔离——&fmt 动态路由不在本轮判据内', () => {
    const self = read(resolve(import.meta.dirname, 'R217.multilineRouteExtraction.contract.test.ts'))
    expect(self.includes('/api/bbs/' + 'attachment'), '本轮不得引入 bbs 动态产物判据（留后续轮次）').toBe(false)
    expect(read(ROUTES_RS).includes('delete(crate::delete_control_rule)'), '跨行路由真实注册须保留不被误删').toBe(true)
  })
})
