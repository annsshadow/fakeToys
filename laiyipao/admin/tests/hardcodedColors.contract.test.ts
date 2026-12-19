// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 未锁定硬编码色收敛守卫（t455，承接 t452 audit note 038）。
 *
 * 背景：tokens.css 是 admin 视觉唯一真源；ELEMENT_TAG / ELEMENT_COLOR /
 * resistColor 等映射色被 designTokens.contract.test.ts 与 WikiView.test.ts
 * 锁定为设计映射，不得改动。本守卫针对的是「既未被契约锁定、又被散落在
 * <style> 段的颜色字面量」：它们绕过了令牌唯一真源，改主题时会漏改。
 *
 * 判据：扫描 src 目录下所有 .vue 文件的 <style> 段，剥离注释与 var(--x, fallback)
 * 兜底（兜底是既有惯例，见 BattlesView / RetentionView）后，不得再出现
 * hex / rgb() / hsl() 颜色字面量。JS 常量位于 <script> 段，天然不在此
 * 扫描范围，契约锁定的映射色不受影响。
 */
import { describe, expect, it } from "vitest";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const adminRoot = join(dirname(fileURLToPath(import.meta.url)), "..");
const srcRoot = join(adminRoot, "src");

function walk(dir: string): string[] {
  const out: string[] = [];
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) out.push(...walk(p));
    else if (name.endsWith(".vue")) out.push(p);
  }
  return out;
}

/** 只取 <style> 段（含 scoped 等属性），JS 常量所在的 <script> 段不进入。 */
function styleSegments(vue: string): string[] {
  return [...vue.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)].map((m) => m[1]);
}

/** 剥离块注释与 var(--x, fallback) 的兜底值，只保留 var(--x) 形态。 */
function stripAllowed(raw: string): string {
  return raw
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/var\(\s*--[a-zA-Z0-9-]+\s*,[^)]*\)/g, "var(--stripped)");
}

const COLOR_LITERAL = /#[0-9a-fA-F]{3,8}\b|rgba?\([0-9]|hsla?\([0-9]/g;

describe("admin 未锁定硬编码色收敛（t455）", () => {
  it("src 目录下 .vue 的 <style> 段无未锁定颜色字面量（注释 / var 兜底除外）", () => {
    const offenders: string[] = [];
    for (const file of walk(srcRoot)) {
      for (const seg of styleSegments(readFileSync(file, "utf8"))) {
        const cleaned = stripAllowed(seg);
        for (const m of cleaned.matchAll(COLOR_LITERAL)) {
          offenders.push(file.replace(adminRoot, "") + " → " + m[0]);
        }
      }
    }
    expect(offenders, "未收敛硬编码色：" + offenders.join("; ")).toEqual([]);
  });
});
