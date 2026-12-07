// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

// R237 契约：message 两个批量 idList 端点必须有 len 上限，否则 N+1 往返耗尽资源
// 只做静态源码判定（无 DB 连接、无真值）；GREEN 修法=在 id_list 之后/for 之前插入 BadRequest 上限

const HERE = import.meta.dirname;
const LIB = resolve(HERE, '../src/lib.rs');
const ROUTES = resolve(HERE, '../src/routes.rs');
const ATT_LIB = resolve(HERE, '../../attendance_assemble_control/src/lib.rs');
const EXPRESS = resolve(HERE, '../../express/src/batch_query.rs');
const ORG = resolve(HERE, '../../organization_assemble_control/src/u2_helpers.rs');
const CMS_LIB = resolve(HERE, '../../cms_assemble_control/src/lib.rs');

const lib = readFileSync(LIB, 'utf8');
const routes = readFileSync(ROUTES, 'utf8');
const attLib = readFileSync(ATT_LIB, 'utf8');
const express = readFileSync(EXPRESS, 'utf8');
const org = readFileSync(ORG, 'utf8');
const cmsLib = readFileSync(CMS_LIB, 'utf8');

// 从目标 pub async fn 起点切到下一个 pub async fn，避免全文件计数导致恒真
function sliceFn(text, fnName) {
  const start = text.indexOf('pub async fn ' + fnName + '(');
  if (start < 0) return '';
  const rest = text.slice(start);
  const next = rest.indexOf('pub async fn ', 5);
  return next > 0 ? rest.slice(0, next) : rest;
}

// id_list 定义之后、for 循环之前必须存在 len 上限校验（.len() 比较 + AppError::BadRequest）
function hasBatchLimit(slice) {
  const forIdx = slice.indexOf('for id in &id_list');
  const beforeFor = forIdx >= 0 ? slice.slice(0, forIdx) : slice;
  const defIdx = beforeFor.indexOf('unwrap_or_default()');
  const zone = defIdx >= 0 ? beforeFor.slice(defIdx) : beforeFor;
  const hasLenCompare = /if\s+[^\n]*\.len\(\)\s*>/.test(zone);
  const hasBadRequest = zone.includes('AppError::BadRequest');
  return hasLenCompare && hasBadRequest;
}

describe('R237 batch idList limit contract', () => {
  it('A consume_type_type_mockputtopost 必须有 idList 上限校验', () => {
    const slice = sliceFn(lib, 'consume_type_type_mockputtopost');
    expect(slice.length > 0, '端点1 函数切片须存在').toBe(true);
    expect(hasBatchLimit(slice), '端点1 id_list 之后/for 之前须有 .len() 上限 + AppError::BadRequest（当前无上限→RED）').toBe(true);
  });

  it('B instant_currentperson_consumed_mockputtopost 必须有 idList 上限校验', () => {
    const slice = sliceFn(lib, 'instant_currentperson_consumed_mockputtopost');
    expect(slice.length > 0, '端点2 函数切片须存在').toBe(true);
    expect(hasBatchLimit(slice), '端点2 id_list 之后/for 之前须有 .len() 上限 + AppError::BadRequest（当前无上限→RED）').toBe(true);
  });

  it('C 跨 crate 权威参照三处逐字存在（据实判定为恒过，非 RED）', () => {
    expect(attLib.includes('const MAX_BATCH_IDS: usize = 200;')).toBe(true);
    expect(attLib.includes('if ids.len() > MAX_BATCH_IDS')).toBe(true);
    expect(express.includes('const ID_COUNT_LIMIT: usize = 100;')).toBe(true);
    expect(express.includes('fn validate_id_list(ids: &[String])')).toBe(true);
    expect(express.includes('if ids.len() > ID_COUNT_LIMIT')).toBe(true);
    expect(org.includes('pub const MAX_BATCH_IDS: usize = 100;')).toBe(true);
    expect(org.includes('pub fn check_batch_len(len: usize)')).toBe(true);
    expect(org.includes('if len > MAX_BATCH_IDS')).toBe(true);
  });

  it('CAS1 生产路由注册保留', () => {
    expect(routes.includes('put(consume_type_type_mockputtopost)')).toBe(true);
    expect(routes.includes('post(consume_type_type_mockputtopost)')).toBe(true);
    expect(routes.includes('post(instant_currentperson_consumed_mockputtopost)')).toBe(true);
  });

  it('CAS2 关键 SQL 与授权语义字面量保留', () => {
    expect(lib.includes('UPDATE x_message SET consumed = true WHERE id = ANY($1)')).toBe(true);
    expect(lib.includes('UPDATE x_message_instant SET consumed = true WHERE id = ANY($1)')).toBe(true);
    expect(lib.includes("SELECT coalesce(nullif(trim(sender), ''), '') AS owner FROM x_message WHERE id = $1")).toBe(true);
    expect(lib.includes("SELECT coalesce(nullif(trim(person), ''), '') AS owner FROM x_message_instant WHERE id = $1")).toBe(true);
  });

  it('CAS3 R233/R234 escape_like 修复不回退', () => {
    const shadow = 'let filter_name = shared::db::escape_like(&filter_name);';
    expect(attLib.split(shadow).length - 1 >= 2, 'attendance 两处 group/shift shadow 须保留').toBe(true);
    expect(cmsLib.includes('let original_name = shared::db::escape_like(&original_name);'), 'cms shadow 须保留').toBe(true);
  });

  it('CAS4 测试自身无真值', () => {
    const self = readFileSync(resolve(HERE, 'R237.batchIdListLimit.contract.test.ts'), 'utf8');
    const secretish = /(postgres(ql)?:\/\/|Bearer\s+[A-Za-z0-9._-]{8,}|-----BEGIN [A-Z ]*PRIVATE KEY-----|\b(?:\d{1,3}\.){3}\d{1,3}\b)/i;
    expect(secretish.test(self), '测试文件不得含真值').toBe(false);
  });
});
