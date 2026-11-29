# R650 AttendanceApp 考勤状态英文值域兼容真修复（P2，沿用 R648a 判级）

## 一、结论

考勤明细页每行「状态」列恒显「—」、统计卡「实际出勤/迟到/请假」恒 0 的根因已消除：前端 statusTxt/statusClass/deriveAttendanceStats 三函数原只认数字串 1/2/3，与后端权威英文值域 normal/late/init/nonesign 交集为空；后端 filter/list 端点只返四键（无 checkInTime/isLate），回退路径永不触发。本次 surgical 修复在三函数中兼容后端英文值域，同时保留数字串 1/2/3 兼容（R300 既有 stats 契约继续全绿）。判级沿用 R648a 甄别 P2，非新判级。

## 二、修复方案（仅三函数，surgical）

- oa4rust/frontend/apps/desktop/src/views/AttendanceApp.vue:400-406 statusTxt：normal/1→正常、late/2→迟到、init→初始化、nonesign→未签到，未知→「—」。
- AttendanceApp.vue:407-412 statusClass：normal/1→normal、late/2→late、init/nonesign→pending，未知→空串。CSS 类据实选取：源码 :1870 .badge.normal、:1871 .badge.late、:1871 .badge.pending 均已存在，无 .badge.init，故 init/nonesign 复用语义最接近的 pending 样式类，未臆造新类。
- AttendanceApp.vue:352-354 deriveAttendanceStats：actual 增认 normal/late（保留 1/2 与 checkInTime 回退），late 增认 late（保留 2 与 isLate 回退），leave 仅保留数字 3。
- ★不臆造请假：后端英文值域无明确「请假」对应值（请假走 appeal 申诉流程，非 x_attendance_detail.status），init/nonesign 分别译为「初始化/未签到」且不计入请假，与队长数据面裁决一致。
- 未改：模板、其余函数、后端 crates、既有 AttendanceApp.stats.contract.test.ts。

## 三、后端权威值域铁证（复核 R648a，零改）

- attendance_assemble_control/src/lib.rs:4934 payload.get("status").unwrap_or("normal") —— 默认英文 normal。
- lib.rs:1623 WHERE status = 'nonesign' —— 英文串字面查询。
- lib.rs:7998-7999 INSERT INTO x_attendance_detail (...) VALUES (..., 'init', ...) —— 硬编码 init。
- lib.rs:1296-1345 filter/list：map 只产 id/personId/date/status 四键，无 checkInTime/checkOutTime/isLate，deriveAttendanceStats 回退路径在生产数据上不可达。
- 结论：后端补返 checkInTime/isLate 方案不可行（表无此列），正解为前端兼容英文值域。

## 四、真测试：RED → GREEN

- 新契约 oa4rust/frontend/apps/desktop/src/views/AttendanceApp.status-values.contract.test.ts（tracked）：node:fs 读源码 + ts.transpileModule + new Function 真实提取并执行三函数（非静态文本断言）。7 用例：三函数可执行 / statusTxt 英文文案 / statusClass 已存在 CSS 类 / 数字串兼容 / 后端四键形状统计 / leave 仅认 3 不臆造 / 未知值回退。
- RED（真父 HEAD:83ee557f2928495eb8e9e6bf7282aa7aeafee24e 的 AttendanceApp.vue 覆盖）：npx vitest run 新契约 → 3 failed | 4 passed，真实退出码 1（RED_EXIT=1；本环境 vitest 失败退出码为 1 而非任务描述的 101，据实记录）。失败三项正是英文文案、英文样式类、统计恒 0。
- GREEN（恢复修复版）：同一命令 7/7 passed 退出码 0；双契约（新契约 + 既有 stats 契约）12/12 passed 退出码 0。
- 严格复核：真父覆盖→RED_EXIT=1、恢复→GREEN_EXIT=0，恢复后源文件 SHA 与修复版一致（见五）。临时文件置于 gitignored 目录并已清理。

## 五、Verify 三道（据实）

- V1 定点双契约：oa4rust 下 npx vitest run 两文件 → 2 Test Files / 12 Tests 全绿，EXIT=0。
- V2a typecheck：oa4rust/frontend/apps/desktop 下 npx tsc --noEmit → EXIT=0（.vue 为 tsc 盲区，据实披露：类型检查不覆盖本修复文件）。
- V2b biome 测试文件：npx biome check 新契约 → 初次 format EXIT=1，经 biome check --write 修复后复检 EXIT=0（仅剩 any 类 info 建议，无 error）。
- V2c biome Vue（Fail Loud）：npx biome check AttendanceApp.vue → EXIT=1 Found 2 errors；根目录临时文件导出真父基线版对比同为 Found 2 errors，且 diff 全在基线既有写操作行（如 :853/:854/:900 等），本次改动三函数所在行为未改动上下文、零新增错误。属基线既有，按契约勿修无关行，据实披露未清零。
- V3 RED→GREEN 复核成立（见四）。

## 六、SHA 分列（口径声明）

- docSha 口径：本文件除本 docSha 行外全部正文按 LF 连接、去尾部换行后取 sha256，可复算。
- docSha: f438dd88901b2fe2492680de3779b8c6a3d7cf857713339d5ca2a9ca10a2442d
- runnerSha（新契约测试文件全文 sha256，据 meta 分列，不可由 docSha 复算）：bc1b17653d251a596ad4f4f93095af3ac0294b93519732525b420d9d9adb922f
- sourceSha（修复后 AttendanceApp.vue 全文 sha256，据 meta 分列）：af4dee8e553c06ded206b39f3639cc9962412c3c519786f3be795a807e6cb344
- 基线 HEAD：83ee557f2928495eb8e9e6bf7282aa7aeafee24e（真父旧版 Vue sha256=938c0839b705345ed41039f9794bfbd833b868320b735176e9bb452e5d017d21）

## 七、脱敏声明

- 零真值：文档与测试不含真域名/IP/口令/私钥/个人路径；比对用 ID 均为占位（如 p1、a/b/c）；上述均为 hash 或提交号，非环境真值。LEAK=0。