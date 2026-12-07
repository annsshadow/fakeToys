// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// R215 / A 类：生成器 extract_routes 正则 (\w+) 遇 get(crate::foo) 只捕获 crate，
// handler 名被截断，无法与 lib.rs pub fn 对上，产物落入
// "// SKIPPED: foo not accessible"。这些端点实际已注册且有真实实现，非不可达。
// 本测试编码 why：注册路由的 handler 必须能被提取为真实函数名，产物不得被
// 误判为不可达，守卫脚本必须钉住这一判据；同时反向保护真实路由/实现不被误删。
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, mkdirSync, writeFileSync, rmSync, readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const BACKEND = resolve(import.meta.dirname, '../../..')
const SCRIPTS = resolve(BACKEND, 'scripts')
const ROUTES_RS = resolve(BACKEND, 'crates/attendance_assemble_control/src/routes.rs')
const LIB_RS = resolve(BACKEND, 'crates/attendance_assemble_control/src/lib.rs')
const TESTS_GENERATED = resolve(BACKEND, 'crates/attendance_assemble_control/src/tests_generated.rs')
const CHECK_SCRIPT = resolve(SCRIPTS, 'check_generated_tests_up_to_date.py')

const read = (p: string): string => readFileSync(p, 'utf8')

// 真执行生成器：临时 fixture 目录按 find_all_rs_files 约定建 src/ 子目录。
// Windows 用 python（python3 是 Windows Store 别名），cwd 设 backend 根，
// 路径经环境变量注入避免 -c 字符串转义问题。
let fixtureDir = ''
let extracted = {}
let extractionError = ''

beforeAll(() => {
  fixtureDir = mkdtempSync(join(tmpdir(), 'r215-crate-prefix-'))
  try {
    mkdirSync(join(fixtureDir, 'src'))
    writeFileSync(
      join(fixtureDir, 'src', 'routes.rs'),
      [
        'pub fn fixture_routes() -> Router {',
        '    Router::new()',
        '        .route("/api/x", get(crate::list_control_rules))',
        '        .route("/api/y", post(crate::attendanceadmin_list_all))',
        '        .route("/api/z", get(plain_handler))',
        '}',
        ''
      ].join('\n'),
      'utf8',
    )
    const pyCode = [
      'import sys, json, os',
      "sys.path.insert(0, os.environ['R215_SCRIPTS'])",
      'import generate_handler_tests as g',
      "print(json.dumps(g.extract_routes(os.environ['R215_FIXTURE'])))",
    ].join('\n')
    const r = spawnSync('python', ['-c', pyCode], {
      cwd: BACKEND,
      encoding: 'utf8',
      env: { ...process.env, R215_SCRIPTS: SCRIPTS, R215_FIXTURE: fixtureDir },
    })
    if (r.error || r.status !== 0) {
      extractionError = 'python 执行失败: ' + (r.error ? r.error.message : (r.stderr ? r.stderr.trim() : 'nonzero exit'))
      console.error(extractionError)
      return
    }
    extracted = JSON.parse(r.stdout.trim())
  } catch (e) {
    extractionError = e instanceof Error ? e.message : String(e)
    console.error(extractionError)
  }
})

afterAll(() => {
  if (fixtureDir) rmSync(fixtureDir, { recursive: true, force: true })
})

describe('R215 契约面：crate:: 前缀路由提取不得截断 handler 名', () => {
  // A 核心 RED：当前正则只捕获 crate，真实 handler 名缺失且混入伪 key crate。
  it('A 生成器 extract_routes 必须提取真实 handler 名而非 crate 伪 key', () => {
    expect(extractionError, extractionError || '生成器调用应成功').toBe('')
    const keys = Object.keys(extracted)
    expect(keys, 'extract_routes 应含 list_control_rules，实得 ' + JSON.stringify(extracted)).toContain('list_control_rules')
    expect(keys, 'extract_routes 应含 attendanceadmin_list_all，实得 ' + JSON.stringify(extracted)).toContain('attendanceadmin_list_all')
    expect(keys, 'extract_routes 不应含伪 key crate，实得 ' + JSON.stringify(extracted)).not.toContain('crate')
  })

  // B 产物 RED：已注册端点不得被写成 not accessible SKIPPED。
  it('B tests_generated.rs 不得含 list_control_rules / attendanceadmin_list_all 的 SKIPPED', () => {
    const g = read(TESTS_GENERATED)
    expect(g.includes('// SKIPPED: list_control_rules not accessible'),
      '已注册端点不得被误判不可达（list_control_rules）').toBe(false)
    expect(g.includes('// SKIPPED: attendanceadmin_list_all not accessible'),
      '已注册端点不得被误判不可达（attendanceadmin_list_all）').toBe(false)
  })

  // C 守卫 RED：check 脚本必须钉住 crate:: 前缀回归判据，防止只重生成盖症状。
  it('C 门禁脚本须含 crate:: 前缀识别回归判据', () => {
    const c = read(CHECK_SCRIPT)
    expect(c.includes('crate::'),
      'check 脚本须含 crate:: 前缀字面量作为回归判据').toBe(true)
    expect(c.includes('extract_routes'),
      'check 脚本须对 extract_routes 判据做自检').toBe(true)
  })

  // 受保护 CAS1：真实端点注册不被误删。
  it('CAS1 受保护：routes.rs 仍注册 get(crate::list_control_rules)', () => {
    expect(read(ROUTES_RS).includes('get(crate::list_control_rules)'),
      '端点注册必须保留，修复提取正则不得删路由').toBe(true)
  })

  // 受保护 CAS2：真实 handler 仍以 Pool 实现（无需真值 Session）。
  it('CAS2 受保护：lib.rs 仍含 pub async fn list_control_rules( 与 pool: Extension<Pool>', () => {
    const lib = read(LIB_RS)
    expect(lib.includes('pub async fn list_control_rules('), 'handler 实现必须保留').toBe(true)
    expect(lib.includes('pool: Extension<Pool>,'), 'handler 的 Pool 参数形态必须保留').toBe(true)
  })

  // 受保护 CAS3：普通无前缀路由提取不退化（同一 fixture 结果）。
  it('CAS3 受保护：无 crate:: 前缀的普通路由提取不退化', () => {
    expect(extractionError, extractionError || '生成器调用应成功').toBe('')
    expect(Object.keys(extracted),
      '普通 handler 仍须被提取，实得 ' + JSON.stringify(extracted)).toContain('plain_handler')
  })

  // 受保护 CAS4：测试文件自身无真值/连接串（字符串自检）。
  it('CAS4 受保护：本测试文件不写入 DATABASE_URL 真值或任何连接串', () => {
    const self = read(resolve(import.meta.dirname, 'R215.cratePrefixRouteExtraction.contract.test.ts'))
    expect(/postgres(?:ql)?:\/\/[^\s]+:[^\s]+@/.test(self),
      '不得写入带口令的 postgres 连接串').toBe(false)
    expect(/DATABASE_URL\s*=\s*['"][^'"]+['"]/.test(self),
      '不得写入 DATABASE_URL 真值赋值').toBe(false)
    expect(/Authorization\s*:/.test(self), '不得写入 Authorization 头真值').toBe(false)
  })
})
