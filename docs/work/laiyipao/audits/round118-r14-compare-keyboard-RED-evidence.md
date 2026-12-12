# ROUND118 RED 证据摘要

## 1. 命令与环境

命令：cd laiyipao/miniapp && npx vitest run src/styles/r118R14CompareKeyboard.contract.test.ts --reporter=verbose（未指定 vite.config.ts）。
Runner：vitest v4.1.12；基线 HEAD=112852e91da7b0ed75a6a91b2c4c4c36669ce2db（全程未改 tracked）。
契约：laiyipao/miniapp/src/styles/r118R14CompareKeyboard.contract.test.ts（184 行/9534B，18 it = 12 缺口 + 6 不变量）。
逐字日志：docs/laiyipao/specs/round118-r14-compare-keyboard/RED-raw.log（复跑版）。

## 2. RED 结果（两次一致）

第一次：Start at 02:06:43，Duration 280ms，VITEST_RC=1，12 failed | 6 passed (18)。
第二次（取证）：Start at 02:07:04，Duration 289ms，VITEST_RC=1，12 failed | 6 passed (18)。
Test Files 1 failed (1)；无 PARSE_ERROR。

## 3. 12 个失败全为真实缺口（非假红）

- battles G1：mask 须有 role=dialog（开标签无语义）。
- battles G2：r14CompareRef 须以 ref(null) 声明 expected false to be true。
- battles G3：须记录 document.activeElement，实际 open 体仅设 r14CompareOpen.value=true。
- battles G4：closeR14Compare 必须存在 expected "" not to be ""。
- battles G5：遮罩/取消/完成至少 3 处引用 closeR14Compare expected 0 to be >= 3。
- battles G6：trapR14CompareTab 必须存在 expected "" not to be ""。
- reactions G1：须有 role=dialog，实际收到 <view v-if="r14CompareOpen" class="r7-compare-mask" @click="r14CompareOpen = false">。
- reactions G2：r14CompareRef 须以 ref(null) 声明 expected false to be true。
- reactions G3：须记录 document.activeElement，实际 open(a) 体仅设 r14CompareOpen.value=true。
- reactions G4：closeR14Compare 必须存在 expected "" not to be ""。
- reactions G5：模板不得残留内联关闭 expected 5 to be +0（实际 5 处 r14CompareOpen = false）。
- reactions G6：trapR14CompareTab 必须存在 expected "" not to be ""。

## 4. 6 个不变量全绿（改前通过）

I1 两步确认、I2 写入失败保留原配置+请重试、I3 令牌三锚点+零 --r118-、I4 R112/R73/R103 闭环不动、I5 mask v-if 与内层 @click.stop 保留、I6 CTA id=r14-advice-action-btn 与 data-r14-source=battle|reactions 保留——全部 ✓。

## 5. 独立复核要点

- 契约真实 fs.readFileSync 读 battles.vue / reactions.vue / tokens.css / r112R7CompareKeyboard.contract.test.ts / battle.vue / skills.vue / equipment.vue，无内嵌实现副本。
- const BS=String.fromCharCode(92) 单次拼接（规避 R112 双写 BS 拼出字面 \s 的坑）；hasRef 正则 new RegExp(n+BS+'s*='+BS+'s*ref')。
- 所有箭头函数参数显式类型标注（(p: string)、(s: string, n: string)），规避 vue-tsc TS7006。
- tagBefore 按 class="r7-compare-mask" 锚点、blockAfter 按函数名括号配对，均不依赖行号。
- 焦点边界已写入 SPEC §3 与契约头注释：CTA 为 UNI-TEXT focus() 不生效，移入 focus 弹层根 view（r14CompareRef.value），归还落 BODY 按 R103 静态守源码，QA 不冒充真浏览器 PASS；dialog/ESC/Tab 属 DOM 层须真浏览器坐实。

## 6. hygiene

HEAD 未变；tracked diff=0；业务 vue/令牌/既有契约/.gitignore/admin 零改动；零真值；产出全 UNTRACKED。
