// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// R273 A 类：v2_shift_create 用 SELECT COALESCE(MAX(serial_no),0)+1 分配班次序号，
// 读-改-写三步都在非事务 client 上，无 FOR UPDATE / advisory lock / UNIQUE 兜底。
// 两并发管理员创建读到同一 MAX → 两条不同 uuid 的行拿到相同 serial_no，班次编号错乱。
// 项目自身在 pp tests.rs:1020 已定性该缺陷，并给出事务内串行化范式。
// 本测试编码 why：序号分配必须在事务内、且有锁或唯一冲突串行化；
// INSERT 列名/绑定、require_admin、shiftName 校验、路由、返回体不得被误改；真值不得入库。
import { describe, expect, it } from 'vitest'
import { readFileSync, readdirSync } from 'node:fs'
import { resolve } from 'node:path'

const read = (p: string): string => readFileSync(p, 'utf8')
const LIB = resolve(import.meta.dirname, '../src/lib.rs')
const ROUTES = resolve(import.meta.dirname, '../src/routes.rs')
const LIB061 = resolve(import.meta.dirname, '../../../migrations/061_attendance_v2_tables.sql')
const MIGRATIONS = resolve(import.meta.dirname, '../../../migrations')
const PP_TESTS = resolve(import.meta.dirname, '../../processplatform_service_processing/src/tests.rs')
const PP_U2 = resolve(import.meta.dirname, '../../processplatform_service_processing/src/u2.rs')
const PORTAL_U2_SCRIPT = resolve(import.meta.dirname, '../../portal_assemble_designer/src/u2_script.rs')

// 从 pub async fn <name>( 起切片到下一个 pub async fn / #[...，避免全文件计数恒真。
function fnBody(src: string, name: string): string {
  const start = src.indexOf('pub async fn ' + name + '(')
  if (start < 0) return ''
  const tail = src.slice(start + 1)
  const nextFn = tail.indexOf('pub async fn ')
  const nextAttr = tail.indexOf('#[')
  const cuts = [nextFn, nextAttr].filter((n) => n >= 0)
  const end = cuts.length ? Math.min(...cuts) : tail.length
  return src.slice(start, start + 1 + end)
}

describe('R273 v2_shift_create 班次序号并发重复（MAX+1 无锁）', () => {
  it('A: 序号分配须在事务内且有串行化机制（当前裸 client MAX+1 → RED）', () => {
    const body = fnBody(read(LIB), 'v2_shift_create')
    expect(body.length > 0, '须定位 v2_shift_create 函数体').toBe(true)
    const inTx = /\.transaction\(\)\.await/.test(body) && /\btx\b/.test(body)
    const serialized = /pg_advisory_xact_lock/.test(body) || /ON\s+CONFLICT/.test(body) || /FOR\s+UPDATE/.test(body)
    expect(
      inTx && serialized,
      'v2_shift_create 的 MAX+1 必须在事务内并配合锁/唯一冲突串行化（当前裸 client.query_one + client.execute 无锁→RED）',
    ).toBe(true)
  })

  it('B: 权威参照与项目定性存在（pp 轮59 + FOR UPDATE MAX+1 + portal &Transaction 算号）', () => {
    const ppt = read(PP_TESTS)
    expect(ppt.includes('轮59 回归：MAX(version)+1 无锁时两并发创建读到相同 MAX 而重复版本号'),
      'pp tests.rs 轮59 并发回归注释须保留').toBe(true)
    expect(ppt.includes('父 work 行 FOR UPDATE 串行化后必须互异'),
      'pp tests.rs 串行化定性须保留').toBe(true)
    const ppu = read(PP_U2)
    expect(ppu.includes('FOR UPDATE') && ppu.includes('COALESCE(MAX(version), 0) + 1'),
      'pp u2.rs 事务内 FOR UPDATE + MAX+1 参照须保留').toBe(true)
    const portal = read(PORTAL_U2_SCRIPT)
    expect(portal.includes('async fn next_version(') && portal.includes("Transaction<'_>") && portal.includes('MAX(CAST(version'),
      'portal next_version 接收 &Transaction 事务内算号参照须保留').toBe(true)
    expect(portal.includes('client.transaction().await?'), 'portal create 事务须保留').toBe(true)
  })

  it('C: 无 serial_no UNIQUE 兜底，串行化不可省（061 建表 + 全 migrations 无 unique）', () => {
    const m = read(LIB061)
    const at = m.indexOf('CREATE TABLE IF NOT EXISTS "x_attendance_v2_shift"')
    expect(at >= 0, '061 须含 x_attendance_v2_shift 建表').toBe(true)
    const seg = m.slice(at)
    const end = seg.indexOf(');')
    const tbl = seg.slice(0, end < 0 ? seg.length : end)
    expect(tbl.includes('"serial_no" BIGINT DEFAULT 0'), 'serial_no BIGINT DEFAULT 0 须保留').toBe(true)
    expect(/UNIQUE/i.test(tbl), 'serial_no 无 UNIQUE 兜底（若有则须更新契约）').toBe(false)
    let anyUnique = false
    for (const f of readdirSync(MIGRATIONS).filter((x) => x.endsWith('.sql'))) {
      for (const line of read(resolve(MIGRATIONS, f)).split('\n')) {
        if (/serial_no/i.test(line) && /UNIQUE/i.test(line)) anyUnique = true
      }
    }
    expect(anyUnique, '全 migrations 无 serial_no UNIQUE 约束').toBe(false)
  })

  it('CAS1: 路由保留', () => {
    expect(read(ROUTES).includes('.route("/api/attendance/assemble/control/v2/shift/create", post(crate::v2_shift_create))'),
      'v2/shift/create 路由须保留').toBe(true)
  })

  it('CAS2: require_admin / shiftName 校验 / INSERT 列与 &serial_no 绑定 / Uuid / serialNo 返回体保留', () => {
    const body = fnBody(read(LIB), 'v2_shift_create')
    expect(body.includes('require_admin(&pool, &session).await?'), '管理员门禁须保留').toBe(true)
    expect(body.includes('shiftName is required'), 'shiftName 非空校验须保留').toBe(true)
    expect(body.includes('INSERT INTO x_attendance_v2_shift ('), 'INSERT 表名与列须保留').toBe(true)
    expect(body.includes('&serial_no'), '&serial_no 绑定须保留').toBe(true)
    expect(body.includes('Uuid::new_v4()'), 'Uuid::new_v4() 须保留').toBe(true)
    expect(body.includes('"serialNo".to_string()'), '返回体 serialNo 字段须保留').toBe(true)
  })

  it('CAS3: 既往 A 类修复不回退', () => {
    const cms = read(resolve(import.meta.dirname, '../../cms_assemble_control/src/lib.rs'))
    expect(cms.includes('ON CONFLICT (id)'), 'cms ON CONFLICT(id) 须保留').toBe(true)
    expect(cms.includes('retain(|pid| seen.insert(pid.clone()))'), 'cms personIds 去重须保留').toBe(true)
    expect(/WHERE NOT EXISTS \(SELECT 1 FROM x_cms_surface_appdict/.test(cms), 'cms appdict 查重须保留').toBe(true)
    const bbs = read(resolve(import.meta.dirname, '../../bbs_assemble_control/src/u2.rs'))
    expect(bbs.includes('ON CONFLICT (topic_id, person) DO NOTHING'), 'bbs 投票幂等须保留').toBe(true)
    const cal = read(resolve(import.meta.dirname, '../../calendar_assemble_control/src/u2.rs'))
    expect(cal.includes('ON CONFLICT (code) DO NOTHING'), 'calendar code 幂等须保留').toBe(true)
    const file = read(resolve(import.meta.dirname, '../../file_assemble_control/src/lib.rs'))
    expect(file.includes('if ext.len() > 50'), 'file extension 长度守卫须保留').toBe(true)
    expect(file.includes('enabled must be a boolean'), 'file enabled bool 守卫须保留').toBe(true)
    const ctrl = read(resolve(import.meta.dirname, '../../control/src/person.rs'))
    expect(ctrl.includes('if !(6..=64).contains(&pw_len)'), 'control 密码强度须保留').toBe(true)
    const att = read(LIB)
    expect(att.includes('escape_like(&filter_name)'), 'attendance escape_like 须保留').toBe(true)
    const msg = read(resolve(import.meta.dirname, '../../message_assemble_communicate/src/lib.rs'))
    expect(msg.includes('if id_list.len() > MAX_BATCH_IDS {'), 'message idList 上限须保留').toBe(true)
  })

  it('CAS4: 测试自身无真值', () => {
    const self = read(resolve(import.meta.dirname, 'R273.serialNoRace.contract.test.ts'))
    const secretish = /(postgres|mysql|mongodb):\/\/[^\s']+:[^\s']+@|Bearer\s+[A-Za-z0-9._-]{20,}|(password|secret|token)\s*[=:]\s*['"]?[A-Za-z0-9]{12,}/
    expect(secretish.test(self), '测试文件不得含真值连接串/口令/token').toBe(false)
  })
})
