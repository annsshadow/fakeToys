# ROUND120 RED 证据摘要

## 1. 命令与环境

命令：cd laiyipao/miniapp && npx vitest run src/styles/r120FilterChipKeyboard.contract.test.ts（未指定 vite.config.ts）。Runner：vitest v4.1.12；基线 HEAD=5c0475b3de5a8194a0ddaae8ca9251d33d21cb6a（全程未改 tracked）。契约：laiyipao/miniapp/src/styles/r120FilterChipKeyboard.contract.test.ts（141 行/8472B，23 it = 16 缺口 + 7 不变量）。逐字日志：docs/laiyipao/specs/round120-filter-chip-keyboard/RED-raw.log（363 行）。

## 2. RED 结果（两次一致）

第一次：Duration 393ms，VITEST_RC=1，16 failed | 7 passed (23)。第二次（取证）：Duration 296ms，VITEST_RC=1，16 failed | 7 passed (23)，PIPE_RC=1。Test Files 1 failed (1)；16 failed 全为缺口 it，7 passed 全为不变量 it；无 PARSE_ERROR。

## 3. 16 个失败全为真实缺口（非假红）

16 个缺口 it 逐一对应 SPEC §2 的 16 组 chip（rank/bag/enemies×2/equipment×2/reactions×2/shop×2/skills×2/skins×2/battles/mastery）。断言详情显示 chipBlock 双锚点成功定位真实开标签（Received 逐字回显 <view class="tab r3-chip" :class="{ active: curType === t.key }" @click="switchTab(t.key)"> 等），首个断言 role="button" 即失败——证实 role/tabindex/@keydown.enter/:aria-pressed 四属性确实缺失，非定位失败或死变量造红。

## 4. 7 个不变量全绿（改前通过）

I1 R81 容器 aria-label；I2 令牌三锚点；I3 10 页零 --r120-；I4 chip 选中态表达式原样+禁静态 aria-pressed；I5 R111 --accent-ink 与活动态消费点不动；I6 R81/R99/R110/R111 既有契约仍在；I7 16 组原 @click 与 class 保留——全部 ✓。

## 5. 独立复核要点

- 契约真实 fs.readFileSync 读 10 页 vue + tokens.css + common.css + 4 既有契约，无内嵌实现副本。
- chipBlock 以 class + @click 双锚点，lastIndexOf 取 <text>/<view> 起始、indexOf(>) 取闭合，不依赖行号，容忍 battles 多模板分支。
- const BS=String.fromCharCode(92) 单次拼接正则反斜杠；箭头参数显式类型标注。
- vue-tsc --noEmit：TSC_RC=0、零 error TS、零 r120FilterChipKeyboard 错误，契约类型检查通过。
- 队长裁定 aria-pressed 已纳入缺口断言（非仅建议）；敌人页元素克制行 .chip-row .chip 经语义核验为可点击切换控件纳入第 4 case，SPEC §3 已说明。

## 6. hygiene

HEAD 未变；tracked diff=0；业务 vue/令牌/既有契约/.gitignore/admin 零改动；零真值；产出全 UNTRACKED。