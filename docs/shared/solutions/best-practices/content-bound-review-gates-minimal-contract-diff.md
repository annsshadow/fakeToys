---
title: "内容绑定型 review 门禁与契约最小 diff 模式"
date: 2026-12-11
category: best-practices
module: general
problem_type: best_practice
component: testing_framework
severity: medium
applies_when:
  - "为关键页面或模块写契约测试：既要锁住真实内容，又不能在合理改动时误报"
  - "review 门禁需要机器可校验的通过/驳回判据"
  - "改动必须最小化，只动断言真正要求的那一处"
related_components:
  - "vitest 契约测试"
  - "SFC 源码锚点断言"
  - "运行时抽取执行（new Function / vm）"
tags: [contract-testing, review-gate, minimal-diff, mutation-counter-proof, line-anchor]
---

# 内容绑定型 review 门禁与契约最小 diff 模式

## Problem

源码字符串断言很容易滑向两个极端：**空转**（断言写得太宽，改坏实现也照样绿）或**脆断**（绑定绝对行号、整文件快照，任何无关改动都红）。两者都会让 review 门禁失去意义：前者批不了真问题，后者逼人不断放宽断言。与此同时，修复一个缺陷时最危险的动作是「顺手改一大片」，把真正要锁的事实淹没在 diff 里。

## Guidance

1. **绑定内容与行为，不绑定绝对行号。** 必须定位时，把行号集中到一处 TARGETS 表，并优先用锚点推导边界（如 `lines.indexOf('<template>') + 1`），而不是硬编码数字。
2. **每条新契约至少配一条反证。** 对真源做最小变异（把正确写法改回缺陷写法），断言谓词失守；反证要先断言「变异确实改变了原文」（`expect(mutated).not.toBe(original)`），避免变异不生效导致的假反证。
3. **优先真执行，而不是静态 grep。** 用 esbuild/vm 或 `new Function` 执行从源码抽出的函数，断言真实输入输出；跨 realm 抛出的 Error 不满足 `instanceof Error`，要在目标 realm 里造错再断言。
4. **最小 diff 原则。** 只改锁住的那一个事实。若既有契约锁的是旧缺陷（例如未本地化的枚举原文），修复缺陷后必须把断言同步为正向断言，并在报告里说明「锁缺陷的断言已改正」，不得为了让旧断言继续绿而保留缺陷。
5. **信封/裸数组双兼容。** 服务层方法可能返回裸数组，也可能返回 `{ data: [...] }` 信封；契约测试要覆盖两种形状，否则真机上空列表会以「安静的空」形式出现。
6. **门禁诚实。** changedPaths 只放任务 inScope 的路径；范围外的必要改动写进 output/evidence 并说明原因，绝不伪造路径归属。
7. **review 判据 = 可引用的证据。** 每条 acceptance 对一条证据：命令与退出码、用例计数、变异反证结果、截图/DOM 快照位置。没有证据的「已修复」不算通过。
8. **当绝对行号契约不允许被修改时**，可以让代码行数保持稳定：脚本逻辑放到模板之后（不影响 `<template>` 起始行），模板节点插到最后一个被锚定的元素之后；并在注释里写明这样做是为了不让行号漂移。能改行号时优先同步行号（断言零改），而不是维持这种结构。

## Why This Matters

内容绑定 + 反证让每条门禁都能回答两个问题：「它锁的是哪个真实行为？」「实现变坏时它真的会红吗？」最小 diff 让 review 只需要看一处，也让历史提交保持可读。三者合起来，才是可审计的门禁。

## Examples

- 反证：把 `navigateTo('/page?draft=' + encodeURIComponent(id))` 改回 `navigateTo('/page')`，断言必须从 true 变 false，且真执行时捕获的 URL 不含 query。
- 双形状：同一列表函数分别喂裸数组与 `{ data: [...] }`，断言都得到同样的行。
- 行号稳定：模板契约锁 290/296/323 时，新增脚本放到模板之后，模板插入点选在 323 之后，使三个锚点全部不动。

## Related

- `../testing/behavior-compare-tolerance-and-evidence-discipline.md`
- `../best-practices/verdict-narrowing-and-failure-honesty.md`
