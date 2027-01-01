// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t12：H5 共享构件皮肤契约守卫。
 * 仅 H5 语义/几何/动效子集，不引入 PC 玻璃/FX/UI chunk；
 * 全色值/阴影/圆角/过渡只能引用 tokens.h5.css 的 --pct-* 令牌。
 */
import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const miniSrc = join(here, "..");
const shared = join(miniSrc, "..", "..", "..", "packages", "shared-pc-theme");
const read = (p: string) => readFileSync(p, "utf8");

const main = read(join(miniSrc, "main.ts"));
const h5Skin = read(join(here, "pct-h5-components.css"));
const h5Tokens = read(join(shared, "tokens", "tokens.h5.css"));
const sharedComponents = read(join(shared, "components", "pct.css"));

describe("H5 共享构件皮肤（t12）", () => {
  it("仅引入 H5 子集与共享构件层，不引入 PC 玻璃/FX/UI", () => {
    const h5Block = main.match(/\/\/ #ifdef H5([\s\S]*?)\/\/ #endif/)?.[1] ?? "";
    for (const layer of [
      "tokens/tokens.h5.css",
      "components/pct.css",
      "adapters/h5/theme.css",
      "./styles/pct-h5-light.css",
      "./styles/pct-h5-components.css",
    ]) {
      expect(h5Block, layer).toContain(layer);
    }
    for (const forbidden of [
      "effects/effects.css",
      "effects/pc-glass.css",
      "fx/loader.js",
      "fx/pct-fx.css",
      "fx/pct-ui.css",
    ]) {
      expect(h5Block, forbidden).not.toContain(forbidden);
    }
  });

  it("皮肤层色值/阴影/圆角/过渡全部引用 tokens.h5.css 已定义 --pct-* 令牌", () => {
    const uses = [...h5Skin.matchAll(/var\((--pct-[a-z0-9-]+)\)/g)].map((m) => m[1]);
    expect(uses.length).toBeGreaterThan(20);
    for (const token of uses) {
      expect(h5Tokens, token).toMatch(new RegExp(`${token}\\s*:`));
    }
    expect(h5Skin).not.toMatch(/#[0-9a-fA-F]{3,8}\b|rgba?\([^)]*\)/);
  });

  it("禁用 PC 专属玻璃/渐变特效/无限动画与档位降级属性", () => {
    const rules = h5Skin.replace(/\/\*[\s\S]*?\*\//g, "");
    for (const forbidden of [
      "backdrop-filter",
      "color-mix",
      "@property",
      "mask-image",
      "clip-path",
      "canvas",
      /animation\s*:/,
      /data-pct-(tier|material|motion|degrade)/,
      /L[0-3]\b/,
    ]) {
      expect(rules).not.toMatch(forbidden);
    }
  });

  it("覆盖共有构件与原生控件，触控目标 ≥44px", () => {
    for (const cls of [
      ".card",
      ".pct-card",
      ".btn",
      ".pct-btn",
      ".tag",
      ".pct-tag",
      ".pct-pill",
      ".pct-badge",
      ".tab",
      ".chip",
      "input",
      "textarea",
      "switch",
      ".pct-input",
      ".pct-switch",
      ".ai-insight-card",
      ".ai-cta",
      ".ai-badge",
      ".ai-empty",
      ".skeleton-bar",
    ]) {
      expect(h5Skin, cls).toContain(cls);
    }
    expect(h5Skin).toMatch(/min-height:\s*44px/);
    expect(sharedComponents).toContain(".pct-card");
    expect(sharedComponents).toContain(".pct-empty");
  });

  it("SkinBadge / LoadErrorCard 叠加共享 .pct-* 类与令牌", () => {
    const badge = read(join(miniSrc, "components", "SkinBadge.vue"));
    const errorCard = read(join(miniSrc, "components", "LoadErrorCard.vue"));
    expect(badge).toContain("skin-badge pct-badge");
    expect(badge).toContain("var(--pct-surface)");
    expect(errorCard).toContain("pct-card pct-empty");
    expect(errorCard).toContain("var(--pct-accent-soft)");
    expect(errorCard).toMatch(/min-height:\s*44px/);
  });
});
