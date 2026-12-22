// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R124 专精树节点三态文字标签契约（test-first RED）。
 * 真实 fs.readFileSync 读 mastery.vue + tokens.css + 既有契约，禁内嵌实现副本。
 * 权威 AI_VISUAL_SYSTEM.md:218：每态必须带文字标签「未解锁/可选/已点亮/AI 推荐」，不得只换颜色。
 * 现状：节点仅 ✓/+ 角标 + class 底色，无文字标签；注释里的「已点亮/可选」须剥离后再断言。
 * 定位按 nodesInLayer(layer) 锚点 + <view 深度计数取整个节点块，不依赖行号。
 */
import { describe, it, expect } from "vitest"
import { readFileSync } from "node:fs"
import { join } from "node:path"

const srcRoot = join(__dirname, "..")
const read = (p: string): string => readFileSync(join(srcRoot, p), "utf8")
const BS = String.fromCharCode(92)

const SRC = read("subPackages/extra/pages/mastery/mastery.vue")
const TPL = SRC.slice(0, SRC.lastIndexOf("</template>"))
const stripComments = (s: string): string => s.replace(new RegExp("<!--[" + BS + "s" + BS + "S]*?-->", "g"), "")

function nodeBlock(tpl: string): string {
  const ai = tpl.indexOf("nodesInLayer(layer)")
  if (ai < 0) return ""
  const start = tpl.lastIndexOf("<view", ai)
  if (start < 0) return ""
  let depth = 0
  let i = start
  while (i < tpl.length) {
    const no = tpl.indexOf("<view", i)
    const nc = tpl.indexOf("</view>", i)
    if (nc < 0) break
    if (no >= 0 && no < nc) { depth += 1; i = no + 5 }
    else { depth -= 1; i = nc + 7; if (depth === 0) return tpl.slice(start, i) }
  }
  return ""
}

function textRegions(s: string): string[] {
  const out: string[] = []
  const mustache = new RegExp(BS + "{" + BS + "{([" + BS + "s" + BS + "S]*?)" + BS + "}" + BS + "}", "g")
  const gt = new RegExp(">([^<]*)<", "g")
  let m: RegExpExecArray | null
  while ((m = mustache.exec(s))) out.push(m[1])
  while ((m = gt.exec(s))) if (m[1].trim()) out.push(m[1])
  return out
}

const NB = stripComments(nodeBlock(TPL))
const REGIONS = textRegions(NB)

describe("R124 专精树节点三态文字标签契约", () => {
  // ===== 6 缺口 it（RED 必失败）=====
  it("缺口1 已点亮：节点块文字区须有字面「已点亮」", () => {
    expect(NB, "须按 nodesInLayer(layer) 锚点定位 class=node 节点块").not.toBe("")
    expect(REGIONS.some((r: string) => r.includes("已点亮")), "已点亮 须在文字节点/插值内，非注释").toBe(true)
  })
  it("缺口2 未解锁：节点块文字区须有字面「未解锁」", () => {
    expect(REGIONS.some((r: string) => r.includes("未解锁")), "未解锁 须在文字节点/插值内，非注释").toBe(true)
  })
  it("缺口3 可选：节点块文字区须有字面「可选」", () => {
    expect(REGIONS.some((r: string) => r.includes("可选")), "可选 须在文字节点/插值内，非注释").toBe(true)
  })
  it("缺口4 已点亮须与 selected.includes(n.id) 同值共现", () => {
    expect(REGIONS.some((r: string) => r.includes("已点亮") && r.includes("selected.includes(n.id)")), "已点亮 须与选中态表达式共现，禁静态写死").toBe(true)
  })
  it("缺口5 未解锁须与 isLocked(n) 同值共现", () => {
    expect(REGIONS.some((r: string) => r.includes("未解锁") && r.includes("isLocked(n)")), "未解锁 须与锁定态表达式共现").toBe(true)
  })
  it("缺口6 可选须绑定状态且三态非静态写死", () => {
    const r = REGIONS.find((x: string) => x.includes("可选")) ?? ""
    expect(r, "可选 须与状态表达式共现").toMatch(new RegExp("selected|isLocked|selectable"))
    expect(REGIONS.some((x: string) => new RegExp("selected[" + BS + "s" + BS + "S]{0,60}isLocked").test(x)), "三态须同一条件链派生，禁三处静态字面").toBe(true)
  })

  // ===== 6 不变量 it（RED 全通过）=====
  it("不变量1 令牌三锚点未漂移", () => {
    const t = read("styles/tokens.css")
    expect(t).toMatch(new RegExp("--lyp-token-version" + BS + "s*:" + BS + "s*lyp-tokens-v1"))
    expect(t).toMatch(new RegExp("--lyp-r3-version" + BS + "s*:" + BS + "s*lyp-tokens-v3-r3"))
    expect(t).toMatch(new RegExp("--lyp-r6-version" + BS + "s*:" + BS + "s*lyp-tokens-r6"))
  })
  it("不变量2 mastery.vue 与 tokens.css 零 --r124-", () => {
    expect(SRC).not.toContain("--r124-")
    expect(read("styles/tokens.css")).not.toContain("--r124-")
  })
  it("不变量3 R15 node-check ✓ 与 R43 node-plus + 角标保留", () => {
    const b = nodeBlock(TPL)
    expect(b, "R15 已点亮 ✓ 角标须保留").toContain(">✓</view>")
    expect(b, "R43 可选 + 脉冲角标须保留").toContain(">+</text>")
  })
  it("不变量4 isLocked 与 toggle 逻辑不动", () => {
    expect(SRC).toContain("function isLocked(n: MasteryNode): boolean")
    expect(SRC).toContain("if (n.layer > 1 && pickedInLayer(n.layer - 1) === 0) return true")
    expect(SRC).toContain("if (pickedInLayer(n.layer) >= 2) return true")
    expect(SRC).toContain("本层已选满 2 个")
    expect(SRC).toContain("请先点亮上一层")
  })
  it("不变量5 r3SecondaryPages 契约不弱化", () => {
    const r3 = read("styles/r3SecondaryPages.contract.test.ts")
    expect(r3.length).toBeGreaterThan(100)
    expect(r3).toContain("r3AiMastery")
    expect(r3).toContain("专精/宝石的 ProgressTree")
  })
  it("不变量6 R15/R97/R100/R101/R104/R120/R121/R122 既有契约不破", () => {
    for (const p of [
      "styles/r15ReactionTimeline.contract.test.ts",
      "styles/r97CopyFailure.contract.test.ts",
      "styles/r100ClickableView.contract.test.ts",
      "styles/r101SemanticA11y.contract.test.ts",
      "styles/r104LoadingA11y.contract.test.ts",
      "styles/r120FilterChipKeyboard.contract.test.ts",
      "styles/r121ResultCountLive.contract.test.ts",
      "styles/r122FilterChipRemnant.contract.test.ts",
    ]) expect(read(p).length, p + " 须存在且非空").toBeGreaterThan(100)
  })
})
