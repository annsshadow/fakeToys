// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 两端共享品牌语义层 + PC 专属 GLASS 亮暗层契约守卫（AI_VISUAL_SYSTEM.md §8.1 / §8.3，
 * docs/design/unified-pc-shell-contract.md §3.3 / §5.3 / §7.5）。
 *
 * 这块测试是「令牌唯一真源」的执法者：两端 tokens.css 的版本、五元素色值、
 * 文本四阶对比度、on-soft 派生 ink、玻璃文本、动效令牌必须与规范一致；
 * 同时扫描真实 CSS 规则块，防止 soft 叠 panel-3 这类已实测不达标的组合回潮。
 * 判据全部按 WCAG sRGB 相对亮度实算，不是「文件里出现了颜色字样」。
 */
import { describe, expect, it } from "vitest";
import { readFileSync, existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const adminRoot = join(dirname(fileURLToPath(import.meta.url)), "..");
const laiyipaoRoot = join(adminRoot, "..");
const miniRoot = join(laiyipaoRoot, "miniapp");
const sharedRoot = join(laiyipaoRoot, "..", "packages", "shared-pc-theme");
const files = {
  adminTokens: join(adminRoot, "src", "styles", "tokens.css"),
  miniTokens: join(miniRoot, "src", "styles", "tokens.css"),
  adminCss: join(adminRoot, "src", "styles", "main.css"),
  miniCss: join(miniRoot, "src", "styles", "common.css"),
  sharedPctTokens: join(sharedRoot, "tokens", "tokens.css"),
  sharedH5Tokens: join(sharedRoot, "tokens", "tokens.h5.css"),
  sharedPctEffects: join(sharedRoot, "effects", "effects.css"),
  sharedPcGlass: join(sharedRoot, "effects", "pc-glass.css"),
  adminLight: join(adminRoot, "src", "styles", "pct-light.css"),
  miniLight: join(miniRoot, "src", "styles", "pct-h5-light.css"),
  adminMain: join(adminRoot, "src", "main.ts"),
  miniMain: join(miniRoot, "src", "main.ts"),
  adminHtml: join(adminRoot, "index.html"),
};
for (const [name, path] of Object.entries(files)) {
  if (!existsSync(path)) throw new Error("令牌契约缺少文件 " + name + "：" + path);
}
function read(path: string): string { return readFileSync(path, "utf8"); }
function vars(css: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const m of css.matchAll(/(--[a-zA-Z0-9-]+)\s*:\s*([^;]+);/g)) out[m[1]] = m[2].trim();
  return out;
}
const A = vars(read(files.adminTokens));
const M = vars(read(files.miniTokens));
const adminCss = read(files.adminCss);
const miniCss = read(files.miniCss);

function hex(name: string, map: Record<string, string>): string {
  const value = map[name];
  if (!value) throw new Error("缺少令牌 " + name);
  if (!/^#[0-9a-fA-F]{6}$/.test(value)) throw new Error("令牌 " + name + " 不是 6 位 hex：" + value);
  return value.toLowerCase();
}
function rgb(value: string): [number, number, number] {
  const h = value.replace("#", "");
  return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16)) as [number, number, number];
}
function lum(value: string): number {
  const c = rgb(value).map((v) => { const x = v / 255; return x <= 0.03928 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4); });
  return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
}
function contrast(fg: string, bg: string): number {
  const [hi, lo] = [lum(fg), lum(bg)].sort((a, b) => b - a);
  return (hi + 0.05) / (lo + 0.05);
}
function blend(fg: string, bg: string, alpha: number): string {
  const f = rgb(fg), b = rgb(bg);
  return "#" + f.map((v, i) => Math.round(v * alpha + b[i] * (1 - alpha)).toString(16).padStart(2, "0")).join("");
}

const ELEMENTS = ["fire", "ice", "lightning", "corrosion", "kinetic"] as const;
const ELEM_HEX: Record<string, string> = {
  fire: "#ff6b35", ice: "#58a6ff", lightning: "#ffd33d", corrosion: "#7ee787", kinetic: "#c9a7ff",
};
const ends = [
  { name: "miniapp", map: M, base: (k: string) => "--" + k, elem: (k: string) => "--" + k },
  { name: "admin", map: A, base: (k: string) => "--lyp-" + k, elem: (k: string) => "--el-" + k },
];
function cssBlocks(css: string): string[] {
  return css.split("}").map((b) => b.slice(b.lastIndexOf("{") + 1)).filter((b) => b.includes("background"));
}

describe("双端设计令牌契约（AI_VISUAL_SYSTEM §8.1）", () => {
  it("两端令牌版本一致，防止单边漂移", () => {
    expect(M["--lyp-token-version"]).toBe("lyp-tokens-v1");
    expect(A["--lyp-token-version"]).toBe("lyp-tokens-v1");
  });

  it("五元素主色两端同值且等于规范 §2.2", () => {
    for (const key of ELEMENTS) {
      expect(M["--" + key], "miniapp " + key).toBe(ELEM_HEX[key]);
      expect(A["--el-" + key], "admin " + key).toBe(ELEM_HEX[key]);
    }
  });

  it("文本四阶对四种表面均 ≥4.5:1，且亮度递减", () => {
    for (const end of ends) {
      for (const key of ["text-2", "muted", "dim"]) {
        for (const surface of ["bg", "panel", "panel-2", "panel-3"]) {
          expect(contrast(hex(end.base(key), end.map), hex(end.base(surface), end.map)), end.name + " " + key + " on " + surface).toBeGreaterThanOrEqual(4.5);
        }
      }
      const levels = ["text", "text-2", "muted", "dim"].map((k) => lum(hex(end.base(k), end.map)));
      for (let i = 1; i < levels.length; i++) expect(levels[i - 1], end.name + " 文本层级 " + i).toBeGreaterThan(levels[i]);
    }
  });

  it("元素 on-soft ink 令牌齐全，叠自身 18% soft + panel-3 仍 ≥4.5:1", () => {
    for (const key of ELEMENTS) {
      expect(M["--" + key + "-ink"], "miniapp " + key + "-ink").toBeTruthy();
      expect(A["--el-" + key + "-ink"], "admin " + key + "-ink").toBeTruthy();
    }
    for (const end of ends) {
      const p3 = hex(end.base("panel-3"), end.map);
      for (const key of ELEMENTS) {
        const softBg = blend(hex(end.elem(key), end.map), p3, 0.18);
        expect(contrast(hex(end.elem(key + "-ink"), end.map), softBg), end.name + " " + key + "-ink on soft+panel-3").toBeGreaterThanOrEqual(4.5);
      }
    }
  });

  it("玻璃浮层令牌以 panel 为底、文本对最坏玻璃底 ≥4.5:1", () => {
    for (const end of ends) {
      const glass = end.map[end.base("glass-bg")] ?? "";
      expect(glass, end.name + " glass-bg").toMatch(/rgba\(/);
      expect(glass.toLowerCase(), end.name + " 玻璃底不得用 panel-3").not.toMatch(/34,\s*44,\s*61|33,\s*43,\s*55/);
      const p3 = hex(end.base("panel-3"), end.map);
      const worst = blend("#ffffff", p3, 0.08);
      for (const key of ["glass-text-muted", "glass-text-dim"]) {
        expect(contrast(hex(end.base(key), end.map), worst), end.name + " " + key).toBeGreaterThanOrEqual(4.5);
      }
    }
    expect(M["--glass-text-muted"]).toBe(A["--lyp-glass-text-muted"]);
    expect(M["--glass-text-dim"]).toBe(A["--lyp-glass-text-dim"]);
  });

  it("动效令牌双端同名同值（rpx 与 px 仅几何不同）", () => {
    for (const key of ["motion-fast", "motion-base", "motion-slow", "motion-ease"]) {
      expect(M["--" + key], key).toBeTruthy();
      expect(A["--lyp-" + key], key).toBe(M["--" + key]);
    }
  });

  it("两端全局键盘焦点环覆盖全部交互元素、用令牌且带偏移", () => {
    const rule = /:where\(a,\s*button,\s*input,\s*textarea,\s*select,\s*\[tabindex\]\):focus-visible\s*\{[^}]*\}/;
    const mini = miniCss.match(rule)?.[0] ?? "";
    const admin = adminCss.match(rule)?.[0] ?? "";
    expect(mini, "miniapp 焦点环").toMatch(/outline:\s*3rpx\s+solid\s+var\(--[a-z0-9-]+\)/);
    expect(mini, "miniapp 焦点偏移").toMatch(/outline-offset:\s*2rpx/);
    expect(admin, "admin 焦点环").toMatch(/outline:\s*2px\s+solid\s+var\(--lyp-[a-z0-9-]+\)/);
  });

  it("禁止模式扫描：18% 元素 soft 不得与 panel-3 在同一背景规则块共现", () => {
    for (const [name, css] of [["miniapp", miniCss], ["admin", adminCss], ["miniapp tokens", read(files.miniTokens)], ["admin tokens", read(files.adminTokens)]] as const) {
      for (const block of cssBlocks(css)) {
        const backgrounds = [...block.matchAll(/background(?:-color)?\s*:\s*([^;]+);/g)].map((m) => m[1]);
        const hasSoft = backgrounds.some((v) => /-soft\b|0\.18\)/.test(v));
        const hasP3 = backgrounds.some((v) => /panel-3|#222c3d|#212b37/i.test(v));
        expect(!(hasSoft && hasP3), name + " 出现 soft+panel-3 禁止组合：" + block.trim().slice(0, 120)).toBe(true);
      }
    }
  });

  it("miniapp .dim 工具类必须走 --dim 令牌，不得回退到 --muted", () => {
    expect(miniCss).toMatch(/\.dim\s*\{\s*color:\s*var\(--dim\)/);
    expect(miniCss).not.toMatch(/\.dim\s*\{\s*color:\s*var\(--muted\)/);
  });
});

describe("两端共享品牌语义层 + PC 专属 GLASS 亮暗层", () => {
  const shared = read(files.sharedPctTokens);
  const sharedH5 = read(files.sharedH5Tokens);
  const adminLight = read(files.adminLight);
  const miniLight = read(files.miniLight);
  const adminMain = read(files.adminMain);
  const miniMain = read(files.miniMain);

  function blockFor(css: string, selector: string): string {
    const i = css.indexOf(selector);
    if (i < 0) return "";
    const open = css.indexOf("{", i);
    const close = css.indexOf("}", open);
    return open < 0 || close < 0 ? "" : css.slice(open + 1, close);
  }

  it("亮色映射层全部引用共享 --pct-*，不写硬编码色", () => {
    for (const [name, css] of [["admin", adminLight], ["miniapp", miniLight]] as const) {
      expect(css, name + " 亮色层须绑定 data-pct-theme=light").toMatch(/:root\[data-pct-theme="light"\]/);
      // 所有颜色与效果必须引用共享 --pct-*，禁止在亮色映射层出现裸 hex/rgb()（rgba(...,0) 渐变透明位除外）
      const bare = css.match(/#[0-9a-fA-F]{3,8}\b|\brgba?\s*\(/g) ?? [];
      expect(bare, name + " 亮色层出现硬编码色").toEqual([]);
      const values = Object.values(vars(css));
      expect(values.length, name + " 亮色层缺少映射").toBeGreaterThan(20);
      for (const value of values) {
        if (value === "none") continue;
        expect(value, name + " 亮色映射须引用 --pct-*" + "：" + value).toMatch(/var\(--pct-[a-z0-9-]+/);
      }
    }
  });

  it("PC 专属 GLASS 亮暗层只挂管理后台，H5 仅注入语义/几何/动效子集", () => {
    expect(adminMain).toMatch(/packages\/shared-pc-theme\/tokens\/tokens\.css/);
    expect(adminMain).toMatch(/packages\/shared-pc-theme\/effects\/effects\.css/);
    expect(adminMain).toMatch(/packages\/shared-pc-theme\/adapters\/laiyipao\/theme\.css/);
    expect(adminMain).toMatch(/styles\/pct-light\.css/);
    expect(adminMain).toMatch(/theme\/pctTheme/);
    expect(adminMain.replace(/\/\/[^\n]*/g, "")).not.toMatch(/app\.use\(ElementPlus\)/);

    expect(miniMain).toMatch(/#ifdef H5/);
    expect(miniMain).toMatch(/packages\/shared-pc-theme\/tokens\/tokens\.h5\.css/);
    expect(miniMain).toMatch(/packages\/shared-pc-theme\/adapters\/h5\/theme\.css/);
    expect(miniMain).toMatch(/styles\/pct-h5-light\.css/);
    expect(miniMain).toMatch(/theme\/pctH5/);
    expect(miniMain).not.toMatch(/effects\/effects\.css|effects\/pc-glass\.css|adapters\/laiyipao/);

    expect(shared).toMatch(/--pct-glass-/);
    expect(read(files.sharedPctEffects)).toMatch(/--pct-glow-accent|@property/);
    expect(read(files.sharedPcGlass)).toMatch(/--pct-glass-|backdrop-filter/);
    expect(sharedH5).not.toMatch(/--pct-glass-|backdrop-filter|color-mix|@property|mask-image|clip-path/);
    expect(miniLight).not.toMatch(/--pct-glass-|backdrop-filter/);
  });

  it("共享 --pct-* 亮色文本四阶对亮色四表面 ≥4.5:1，暗色文本四阶对暗色四表面 ≥4.5:1", () => {
    for (const mode of ["dark", "light"] as const) {
      const v = vars(blockFor(shared, `:root[data-pct-theme="${mode}"]`));
      const surfaces = ["--pct-bg-base", "--pct-bg-subtle", "--pct-bg-elevated", "--pct-surface"];
      for (const key of ["--pct-text-primary", "--pct-text-secondary", "--pct-text-tertiary"]) {
        expect(hex(key, v), mode + " " + key).toMatch(/^#[0-9a-f]{6}$/);
        for (const surface of surfaces) {
          expect(contrast(hex(key, v), hex(surface, v)), mode + " " + key + " on " + surface)
            .toBeGreaterThanOrEqual(4.5);
        }
      }
      const levels = ["--pct-text-primary", "--pct-text-secondary", "--pct-text-tertiary"]
        .map((k) => lum(hex(k, v)));
      for (let i = 1; i < levels.length; i++) {
        if (mode === "dark") expect(levels[i - 1], mode + " 文本层级 " + i).toBeGreaterThan(levels[i]);
        else expect(levels[i - 1], mode + " 文本层级 " + i).toBeLessThan(levels[i]);
      }
    }
  });

  it("共享层令牌一致性：H5 子集与 PC 层同名的语义/几何/动效变量取值一致", () => {
    const pcVars = vars(shared);
    const h5Vars = vars(sharedH5);
    const sharedSemantics = [
      "--pct-bg-base", "--pct-surface", "--pct-bg-elevated",
      "--pct-text-primary", "--pct-text-secondary", "--pct-text-tertiary",
      "--pct-success", "--pct-warning-fill", "--pct-danger", "--pct-info-fill",
      "--pct-element-fire", "--pct-element-ice", "--pct-element-lightning",
      "--pct-element-corrosion", "--pct-element-kinetic",
      "--pct-radius-md", "--pct-dur-fast", "--pct-grid-unit",
    ];
    for (const key of sharedSemantics) {
      expect(h5Vars[key], "H5 子集缺少 " + key).toBeTruthy();
      expect(h5Vars[key], "H5 子集与 PC 层不一致：" + key).toBe(pcVars[key]);
    }
  });

  it("首帧属性与 CSP 锚定：admin 保留 html.dark 与 CSP，并同步写入 data-pct-*", () => {
    const html = read(files.adminHtml);
    expect(html).toMatch(/<html lang="zh-CN" class="dark" data-pct-theme="dark" data-pct-scene="game">/);
    expect(html).toMatch(/Content-Security-Policy/);
  });
});
