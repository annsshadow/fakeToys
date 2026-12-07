// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, it, expect } from "vitest";
import fs from "node:fs";
import path from "node:path";

// R269 RED 契约：bbs 投票须一人一票。同一 person 对同一 topic 重复提交，
// 不得重复插入投票记录、更不得让 vote_count 重复 +1。
// 编码 why：设计意图在 tests_u2.rs 明示「应恰有一条本人投票记录」，且同项目已有
// (实体, person) UNIQUE INDEX 惯例；缺唯一约束 + 裸 INSERT/无条件累加会让同一人
// 反复刷高票数，破坏投票公信力。缺陷是「插入不幂等且计数无守卫」，不是路由缺失。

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

function migrations(): string {
  const dir = path.resolve(__dirname, "../../../migrations");
  return fs.readdirSync(dir)
    .filter((f) => f.endsWith(".sql"))
    .map((f) => fs.readFileSync(path.join(dir, f), "utf8"))
    .join("\n");
}

describe("R269 bbs 投票幂等（一人一票）契约", () => {
  it("A(RED): 投票须 ON CONFLICT(topic_id,person) DO NOTHING 且累加受 inserted 守卫", () => {
    const body = fnBody(src("../src/u2.rs"), "pub async fn u2_vote_submit(");
    expect(body.length).toBeGreaterThan(0);
    const code = stripComments(body);
    const conflict = /ON\s+CONFLICT\s*\(\s*topic_id\s*,\s*person\s*\)\s+DO\s+NOTHING/i.test(code);
    const hasInserted = /\binserted\b/.test(code);
    const guarded = /if\s*\(?\s*inserted\b/i.test(code) && /vote_count\s*=\s*vote_count\s*\+\s*1/i.test(code);
    expect(conflict && hasInserted && guarded).toBe(true);
  });

  it("B(RED): migrations 须存在 x_bbs_vote_record 上 (topic_id, person) 唯一索引", () => {
    const all = migrations();
    const uniq = /CREATE\s+UNIQUE\s+INDEX[\s\S]{0,160}?x_bbs_vote_record[\s\S]{0,160}?\(\s*"?topic_id"?\s*,\s*"?person"?\s*\)/i.test(all);
    expect(uniq).toBe(true);
  });

  it("C(权威意图): tests_u2.rs 明示一人一票 + mig085 已有 (实体,person) 唯一索引惯例", () => {
    const tu2 = src("../src/tests_u2.rs");
    expect(tu2).toContain("应恰有一条本人投票记录");
    const m = migrations();
    expect(/\buq_cal_calendar_follow\b[\s\S]{0,160}\(\s*"?calendar_id"?\s*,\s*"?person"?\s*\)/.test(m)).toBe(true);
    expect(/\buq_x_mind_share\b[\s\S]{0,160}\(\s*"?mind_id"?\s*,\s*"?person"?\s*\)/.test(m)).toBe(true);
  });

  it("CAS1: 生产路由 user/subject/vote/submit → u2_vote_submit 保留", () => {
    const routes = src("../src/routes.rs");
    expect(/user\/subject\/vote\/submit[\s\S]{0,80}put\(u2::u2_vote_submit\)/.test(routes)).toBe(true);
  });

  it("CAS2: 同事务结构 + 五列绑定 + vote_count+1 字面量保留", () => {
    const body = stripComments(fnBody(src("../src/u2.rs"), "pub async fn u2_vote_submit("));
    expect(/let\s+tx\s*=\s*client\.transaction\(\)/.test(body)).toBe(true);
    expect(/tx\.commit\(\)/.test(body)).toBe(true);
    expect(/INSERT\s+INTO\s+x_bbs_vote_record\s*\(id,\s*topic_id,\s*person,\s*option_id,\s*option_name\)/i.test(body)).toBe(true);
    expect(/&\[&record_id,\s*&topic_id,\s*&person,\s*&option_id,\s*&option_name\]/.test(body)).toBe(true);
    expect(/UPDATE\s+x_bbs_topic\s+SET\s+vote_count\s*=\s*vote_count\s*\+\s*1/i.test(body)).toBe(true);
  });

  it("CAS3: 既往 A 类修复不回退", () => {
    const cms = src("../../cms_assemble_control/src/lib.rs");
    const cal = src("../../calendar_assemble_control/src/u2.rs");
    const file = src("../../file_assemble_control/src/lib.rs");
    const ctrl = src("../../control/src/person.rs");
    const msg = src("../../message_assemble_communicate/src/lib.rs");
    const att = src("../../attendance_assemble_control/src/lib.rs");
    expect(/ON CONFLICT \(id\) DO UPDATE/.test(cms)).toBe(true);
    expect(cms).toContain("retain(|pid| seen.insert(pid.clone()))");
    expect(/WHERE NOT EXISTS \(SELECT 1 FROM x_cms_surface_appdict/.test(cms)).toBe(true);
    expect(/ON CONFLICT \(code\) DO NOTHING/.test(cal)).toBe(true);
    expect(/if ext\.len\(\) > 50/.test(file)).toBe(true);
    expect(file).toContain("enabled must be a boolean");
    expect(ctrl).toContain("if !(6..=64).contains(&pw_len)");
    expect(msg).toContain("if id_list.len() > MAX_BATCH_IDS {");
    expect(att).toContain("escape_like(&filter_name)");
  });

  it("CAS4: 测试自身不含真值", () => {
    const me = fs.readFileSync(__filename, "utf8");
    expect(/postgres:\/\/[^"'\s]+:[^"'\s]+@/.test(me)).toBe(false);
    expect(/Bearer\s+[A-Za-z0-9._-]{20,}/.test(me)).toBe(false);
    expect(/(BEGIN (RSA |EC |OPENSSH )?PRIVATE KEY)/.test(me)).toBe(false);
    expect(/https?:\/\/(?!localhost|127\.0\.0\.1)[A-Za-z0-9.-]+\.(com|cn|net|org)/i.test(me)).toBe(false);
  });
});
