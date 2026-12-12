# R120 筛选胶囊键盘可达 · 生产构建 postdeploy 复查报告

## 1 范围与方法

- 复查对象：R120「筛选胶囊 role=button/tabindex=0/@keydown.enter/:aria-pressed 四件套」在生产构建（非 dev server）下的真实表现，覆盖排行榜（rank）与技能图鉴（skills）两页。
- 生产 bundle：`assets/index-yRUh_b-h.js`，sha256 `78aca5827582ab077cdf95d5168c6dba17c520cf6e5d39ad10a3e7e31ee18079`（`laiyipao/miniapp/dist/build/h5/index.html` 引用；产物路径 `laiyipao/miniapp/dist/build/h5`）。构建提交见 git log。
- 方法：本地静态服务托管生产 H5 产物，真 Chromium（agent-browser 0.41.1）以 init-script 在**网络层**注入（XHR.open/send 双 patch + fetch patch + localStorage 写配置缓存），使两页胶囊自然渲染；不依赖 Vue setupState，无需 dev server（同 R106/R107/R109/R118 口径）。注入令牌 `r120-qa-placeholder-token`（exp 2099）仅内存占位，零真值。
- 三视口：414×896、820×1180、1440×900。每组合采集 DOM 四件套探针、AX snapshot、BEFORE 截图、真 Tab 序列、Enter 翻转、AFTER 截图；截图在导航/翻转前拍。

## 2 逐视口逐页证据

| 页面 | 视口 | chip 数 | role=button | tabindex=0 | :aria-pressed | 零横溢 | 非登录页 | AX button | 判定 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| rank | 414×896 | 3 | 3/3 | 3/3 | 3/3 | cw=sw=414 | true | 4（战力榜/关卡榜/效率榜/去冲榜关卡） | PASS |
| rank | 820×1180 | 3 | 3/3 | 3/3 | 3/3 | cw=sw=820 | true | 4 | PASS |
| rank | 1440×900 | 3 | 3/3 | 3/3 | 3/3 | cw=sw=1440 | true | 4 | PASS |
| skills | 414×896 | 6 | 6/6 | 6/6 | 6/6 | cw=sw=414 | true | 7（全部1/焰/冰/电/毒/动能/去背包查看解锁） | PASS |
| skills | 820×1180 | 6 | 6/6 | 6/6 | 6/6 | cw=sw=820 | true | 7 | PASS |
| skills | 1440×900 | 6 | 6/6 | 6/6 | 6/6 | cw=sw=1440 | true | 7 | PASS |

解析汇总 `data/pd-summary.json`：ALL_OK=True，COUNT=6，六组逐项 PASS。DOM 探针按 hash 选 selector（rank=`.r4-filter .r3-chip`；skills=`.r3-filter .r3-chip,.filter-chip`），逐胶囊读 role/tabindex/aria-pressed/active。

## 3 真 Tab 与 Enter 翻转

- 每组合用 `agent-browser press Tab` 真键盘推进：TAB1 命中初始选中胶囊（ACTIVE=true/AP=true），TAB2 命中未选中胶囊并按判据停下（ACTIVE=false/AP=false/INCHIP=true）。
- 随即 `press Enter`：焦点胶囊翻转为 ACTIVE=true/AP=true；DOM_AFTER 复核整组 aria-pressed 状态同步翻转（如 rank 战力榜 true→false、关卡榜 false→true；skills 全部1 true→false、焰 false→true）。六组全部坐实。
- 焦点环探针（跨 eval window 不共享）本轮未作独立证据，与 QA 口径一致。

## 4 门禁与 Go

- QA 门禁 G1-G7 全 RC0：契约 23/23 + 回归 50 + 全量 vitest + vue-tsc + build:h5 + git diff --check；实施/QA/终审三轮已验证，发布轮 H5 重建 RC0（见 git log）。
- Go（workdir `laiyipao/server`）：`TestNoInfraIdentifiersInRepo` PASS 8.22s（cached）；`TestNoRealSecretsInRepo` SKIP 非 PASS（读不到 `.local.keys`，真值扫描守卫未执行，如实标注）。本轮为纯 miniapp 前端改动，Go 守卫仅作仓库级旁证。

## 5 截图 sha256 表

| 截图 | sha256 |
| --- | --- |
| pd120-rank-414.png | 390789ba7a28e892c1d97a55d7fd8270a6819f3f36a76eee648f48d91c975ce0 |
| pd120-rank-414-enter.png | 4c8108e003333a9e18383e66cdc566c16d9d2fd349320849e039b6bd533a4170 |
| pd120-rank-820.png | c0fca6e356fadf00b0a206d715322cf0481e92d446ef6f7f47db1a34d6d205ca |
| pd120-rank-820-enter.png | 362052cdecc2f66affaf9be5a4545b82e9f720ca27d47db66f220d045c1f0a6b |
| pd120-rank-1440.png | bd3ba73c4ad7d55a8aa5a86e16cd9677faa6debe568805ac855a5489c1062af6 |
| pd120-rank-1440-enter.png | e96ad4955f61df1f5604fda64505b73ce6b522427d04d161d144af59e6abd9bb |
| pd120-skills-414.png | c36fc218267a9f2cc21ec1c933f13bad721bd3369a2b09c1f819d91a69d25ea0 |
| pd120-skills-414-enter.png | 3e45da079eaa01fa982e1f5696315075e7eec642f37960144450441ee5341abf |
| pd120-skills-820.png | 00d76ca68d2b8a74798b180c55d62f316801407667d052e816b2cc07bb0f4b55 |
| pd120-skills-820-enter.png | 765e7b409448939f6ff611b7378b0bf0ae58d772d86ee39d8aded5899fb1d34f |
| pd120-skills-1440.png | 374598c8d678edd6593bbad5c66f7754876e15cffb964aeeab01191df4c6e211 |
| pd120-skills-1440-enter.png | be8246b588f67d9208e84f08f7396fa255b036888e9fd3cb21a20dedbc2008d1 |

12 图 sha256sum 实测 UNIQUE 12/12，与 QA 34 图交集 0（comm -12 计 0）。亲读 2 张非登录页：`pd120-rank-414.png`（排行榜三胶囊，战力榜选中红框）、`pd120-skills-1440.png`（技能图鉴六胶囊，全部1选中），均真实渲染非空壳，sha 与工具 attachmentId 一致。

## 6 诚实边界

- 后端 8080 未起：全部数据由 init-script 网络层合成，占位令牌仅内存、零真值；非真实后端联调。
- 真键盘仅覆盖 rank/skills 两页（六组），其余八页由 QA 阶段 DOM 四件套静态覆盖，本轮 postdeploy 未逐页真键盘复查。
- 焦点环探针跨 eval window 不共享，未作独立证据；改前基线引用 recon，未重做 A/B。
- Enter 由 `press Enter` 真键盘触发，坐实焦点胶囊 aria-pressed 翻转；翻转后列表内容变化未逐项核对（本轮聚焦胶囊语义与键盘可达）。
- 截图亲读 2/12；Go `TestNoRealSecretsInRepo` 为 SKIP 非 PASS；全量测试含 2 skipped，既有 stderr（build.attacker 缺失 / Failed to resolve directive aria-native）非本轮引入。

## 7 结论与 hygiene

- 结论：R120 筛选胶囊四件套在生产构建三视口真浏览器复查全绿，rank/skills 真 Tab + Enter 翻转坐实，零横溢、非登录页、AX button 完整，PASS。
- hygiene：auth 敏感路径全 ABSENT；本轮 `data/`（driver 输出与合成脚本，由 `.gitignore` 规则拦）tracked 数 0，仅报告与 screenshots 入库；`.gitignore` 715 行（R120 三 data 规则 713-715）；工作树 clean，git diff --check RC0。
