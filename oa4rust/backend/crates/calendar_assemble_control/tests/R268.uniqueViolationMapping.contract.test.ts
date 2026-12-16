// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, it, expect } from "vitest";
import fs from "node:fs";
import path from "node:path";

// R268 RED 契约：calendar setting_create 重复 code 触发 23505，不得静默映射为 500。
// 编码 why：唯一索引 uq_cal_setting_code 使重复 code 成为数据冲突（请求缺陷），
// 必须在 handler 内转成 4xx/业务错误；裸 internal_with_source 把 23505 变成 HTTP 500，
// 既误导调用方重试，也掩盖了「code 已存在」这一可操作信息。

function src(rel: string): string {
  return fs.readFileSync(path.resolve(__dirname, rel), "utf8");
}

function fnBody(source: string, sig: string): string {
  const at = source.indexOf(sig);
  if (at < 0) return "";
  const rest = source.slice(at + sig.length);
  const stop = rest.search(/\n\s*(?:#\[|pub async fn |pub fn )/);
  return stop < 0 ? rest : rest.slice(0, stop);
}

function stripComments(s: string): string {
  return s.split("\n").map((l) => l.replace(/\/\/.*$/, "")).join("\n");
}

describe("R268 calendar setting_create 重复 code 约束违反映射", () => {
  it("A(RED): 重复 code 冲突须显式检测并返回 4xx，不得裸 internal_with_source", () => {
    const body = fnBody(src("../src/u2.rs"), "pub async fn setting_create(");
    expect(body.length).toBeGreaterThan(0);
    const code = stripComments(body);
    const atomic = /ON\s+CONFLICT\s*\(\s*"?code"?\s*\)\s+DO\s+NOTHING/i.test(code);
    const precheck = /SELECT[\s\S]{0,200}FROM\s+cal_setting[\s\S]{0,200}WHERE[\s\S]{0,80}code/i.test(code);
    const sqlstate = /(code\(\)\.code\(\)|SqlState|db_error)[\s\S]{0,120}23505|23505[\s\S]{0,120}(BadRequest|duplicate|unique)/i.test(code);
    const dupMap = /contains\(\s*["'](?:duplicate|unique)["']\s*\)/.test(code);
    const handled = atomic || precheck || sqlstate || dupMap;
    const errorReply = /AppError::BadRequest|ActionResult::error/.test(code);
    expect(handled && errorReply).toBe(true);
  });

  it("B(权威约束): uq_cal_setting_code 唯一索引且 23505 被定性为不可重试 500", () => {
    const mig = src("../../../migrations/074_u2_small_modules.sql");
    expect(/CREATE\s+UNIQUE\s+INDEX\s+IF\s+NOT\s+EXISTS\s+"uq_cal_setting_code"\s+ON\s+"cal_setting"\s*\(\s*"code"\s*\)/i.test(mig)).toBe(true);
    // C7 拆分后 db 模块在 shared_db（shared 只剩 facade）。
    const db = src("../../../crates/shared_db/src/db/mod.rs");
    expect(/23505\s+唯一冲突/.test(db)).toBe(true);
    expect(/23505/.test(fnBody(db, "fn sqlstate_is_retryable("))).toBe(false);
    expect(/AppError::Internal/.test(fnBody(db, "pub fn classify_query_error("))).toBe(true);
  });

  it("C(权威参照): 重复键→BadRequest 与 inserted==0 兜底两种范式均在", () => {
    const reg = src("../../../crates/personal/src/regist.rs");
    expect(/msg\.contains\("unique"\)\s*\|\|\s*msg\.contains\("duplicate"\)/.test(reg)).toBe(true);
    expect(/AppError::BadRequest\("username already exists"/.test(reg)).toBe(true);
    const cms = src("../../../crates/cms_assemble_control/src/lib.rs");
    expect(/if\s+inserted\s*==\s*0\s*\{[\s\S]{0,160}ActionResult::error/.test(cms)).toBe(true);
  });

  it("CAS1(路由保留): setting_create 路由未被移除或改路径", () => {
    const routes = src("../src/routes.rs");
    expect(routes.includes('"/calendar_assemble_control/setting"')).toBe(true);
    expect(/post\(crate::u2::setting_create\)/.test(routes)).toBe(true);
  });

  it("CAS2(核心语义保留): 空串校验、id 生成、INSERT 列与绑定均未回退", () => {
    const body = fnBody(src("../src/u2.rs"), "pub async fn setting_create(");
    expect(/if\s+code\.is_empty\(\)/.test(body)).toBe(true);
    expect(/AppError::BadRequest\("code 必填"/.test(body)).toBe(true);
    expect(/uuid::Uuid::new_v4\(\)/.test(body)).toBe(true);
    expect(/INSERT INTO cal_setting \(id, code,/.test(body)).toBe(true);
    expect(/&\[&id, &code,/.test(body)).toBe(true);
  });

  it("CAS3(既往 A 类修复不回退): 九处锚点逐字仍在", () => {
    const root = "../../../crates/";
    const cms = src(root + "cms_assemble_control/src/lib.rs");
    expect(/ON CONFLICT \(id\) DO UPDATE/.test(cms)).toBe(true);
    expect(/seen\.insert\(pid\.clone\(\)\)/.test(cms)).toBe(true);
    expect(/WHERE NOT EXISTS \(SELECT 1 FROM x_cms_surface_appdict/.test(cms)).toBe(true);
    expect(/escape_like\(&original_name\)/.test(cms)).toBe(true);
    const ctrl = src(root + "control/src/person.rs");
    expect(/if !\(6\.\.=64\)\.contains\(&pw_len\)/.test(ctrl)).toBe(true);
    const att = src(root + "attendance_assemble_control/src/lib.rs");
    expect(/escape_like\(&filter_name\)/.test(att)).toBe(true);
    const msg = src(root + "message_assemble_communicate/src/lib.rs");
    expect(/id_list\.len\(\) > MAX_BATCH_IDS/.test(msg)).toBe(true);
    const file = src(root + "file_assemble_control/src/lib.rs");
    expect(/ext\.len\(\) > 50/.test(file)).toBe(true);
    // Fail Loud: 队长锚点列旧缺陷形态 as_bool().unwrap_or(true)，实测当前 HEAD 已是 R265 GREEN 后的 match 守卫，据实断言修复形态。
    expect(/let enabled = match body\.get\("enabled"\) \{[\s\S]{0,200}AppError::BadRequest\("enabled must be a boolean"/.test(file)).toBe(true);
  });

  it("CAS4(测试自身无真值): 不含连接串/密钥/真实域名", () => {
    const self = fs.readFileSync(__filename, "utf8");
    const secret = /(postgres:\/\/[^"'\s]+:[^"'\s]+@|Bearer\s+[A-Za-z0-9._-]{10,}|BEGIN\s+(?:RSA |EC |OPENSSH )?PRIVATE KEY|https?:\/\/(?!127\.0\.0\.1|localhost)[^\s"')]+\.[a-z]{2,})/i;
    expect(secret.test(self)).toBe(false);
  });
});
