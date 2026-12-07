// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// R233 A 类：attendance v2 group/shift list 的 name 过滤把用户输入直接拼进
// ILIKE ('%' || $1 || '%')。用户输入里的 % / _ 不被转义时，模糊检索变成
// 通配注入：搜 "%" 命中全表、搜 "_" 命中任意单字符，既是语义错误也是全表
// 扫描风险。共享层已有 shared::db::escape_like（对齐 o2server
// StringTools.escapeSqlLikeKey），bbs/search 也是先转义再 format!("%{}%")。
// 本测试编码 why：两处 filter_name 必须经过 escape_like 才能进入 pattern；
// 静态 LIKE 字面量（b21 前缀、checkin_type 上下、参与人逗号边界）与已参数化
// 等值 LIKE $2 不得被误改；canonical 定义与调用点不得退化；真值不得入库。
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const LIB = resolve(import.meta.dirname, '../src/lib.rs')
const SHARED_DB = resolve(import.meta.dirname, '../../shared/src/db/mod.rs')
const BBS_SUBJECT = resolve(import.meta.dirname, '../../bbs/src/subject.rs')
const read = (p: string): string => readFileSync(p, 'utf8')
const lib = read(LIB)

// 按 pub async fn <name>( 起切片到下一个 pub async fn 或文件尾；函数体文本
// 足以判定 filter_name 是否经过转义，无需连库。
function fnBody(src: string, name: string): string {
  const start = src.indexOf('pub async fn ' + name + '(')
  if (start < 0) return ''
  const next = src.indexOf('pub async fn ', start + 1)
  return src.slice(start, next < 0 ? src.length : next)
}

describe('R233 attendance v2 模糊检索 LIKE 通配符转义', () => {
  it('A: v2_group_list_page_size 的 filter_name 须经 escape_like 转义', () => {
    const body = fnBody(lib, 'v2_group_list_page_size')
    // 缺陷形态：直接 .to_string() 后绑定进 ILIKE pattern；正整数页/尺寸无关。
    const escaped = /let\s+filter_name[\s\S]*?shared::db::escape_like\s*\(\s*&?\w+\s*\)/.test(body)
    expect(
      escaped,
      'group 模糊检索的 name 必须经 shared::db::escape_like 才进入 ILIKE 模式（当前未转义→RED）',
    ).toBe(true)
  })

  it('B: v2_shift_list_page_size 的 filter_name 须经 escape_like 转义', () => {
    const body = fnBody(lib, 'v2_shift_list_page_size')
    const escaped = /let\s+filter_name[\s\S]*?shared::db::escape_like\s*\(\s*&?\w+\s*\)/.test(body)
    expect(
      escaped,
      'shift 模糊检索的 name 必须经 shared::db::escape_like 才进入 ILIKE 模式（当前未转义→RED）',
    ).toBe(true)
  })

  it('C: attendance crate 内至少两处 escape_like 调用（group/shift 各一）', () => {
    const all = read(LIB)
    const matches = all.match(/shared::db::escape_like\s*\(/g) ?? []
    expect(
      matches.length >= 2,
      'attendance crate 应有 >=2 处 shared::db::escape_like 调用（当前 ' + matches.length + ' 处→RED）',
    ).toBe(true)
  })

  it('CAS1: 静态 LIKE 字面量保留（上下班 / 参与人逗号边界）', () => {
    // 队长锚点 b21 前缀 341/544 在权威 lib.rs 中并非 LIKE 行（341=UPDATE SET enabled、
    // 544=Ok(Json)），全 crate 及全仓 .rs "b21" 0 命中，故不作保留判据；
    // 改用源码真实存在的静态 LIKE：checkin_type 上/下 4 处 + 逗号边界 3 处。
    // 用 split 子串计数避开正则中 $1 被当行尾锚点的陷阱。
    const up = lib.split("d.checkin_type LIKE '%上%'").length - 1
    const down = lib.split("d.checkin_type LIKE '%下%'").length - 1
    const boundary = lib.split("LIKE ('%,' || $1 || ',%')").length - 1
    expect(up >= 2, 'checkin_type 上 静态 LIKE 字面量须保留两处').toBe(true)
    expect(down >= 2, 'checkin_type 下 静态 LIKE 字面量须保留两处').toBe(true)
    expect(boundary >= 2, '参与人/助理逗号边界 LIKE 须保留两处').toBe(true)
  })

  it('CAS2: 已参数化的等值 LIKE $2 保留', () => {
    const probes = [
      'date LIKE $2',
      'create_time LIKE $2',
      'check_in_time LIKE $2',
      'record_date_string LIKE $2',
    ]
    for (const probe of probes) {
      expect(lib.includes(probe), '已参数化模式不得被误改: ' + probe).toBe(true)
    }
  })

  it('CAS3: canonical escape_like 定义与 bbs/search 调用点未退化', () => {
    const db = read(SHARED_DB)
    expect(db.includes('pub fn escape_like(input: &str) -> String'),
      'canonical escape_like 定义须保留').toBe(true)
    for (const frag of ['\\\\', '\\%', '\\_']) {
      expect(db.includes(frag), 'escape_like 三段替换须保留: ' + frag).toBe(true)
    }
    const subject = read(BBS_SUBJECT)
    expect(subject.includes('format!("%{}%", shared::db::escape_like(&keyword))'),
      'bbs/search 先转义再 format! 的参照调用点须保留').toBe(true)
  })

  it('CAS4: 测试与实现无真值泄露', () => {
    const self = read(resolve(import.meta.dirname, 'R233.likeWildcardInjection.contract.test.ts'))
    const secretish = /(postgres|mysql|mongodb):\/\/[^\s']+:[^\s']+@|Bearer\s+[A-Za-z0-9._-]{20,}|(password|secret|token)\s*[=:]\s*['"]?[A-Za-z0-9]{12,}/
    expect(secretish.test(self), '测试文件不得含真值连接串/口令/token').toBe(false)
    expect(secretish.test(lib), '实现文件不得含真值连接串/口令/token').toBe(false)
  })
})