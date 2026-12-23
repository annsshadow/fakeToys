# oa4rust t421 idor-register 台账同步：IDOR-10/11、P2-12 状态与行号归位

- 任务：t421 按 t402 非阻塞遗留同步 `docs/ops/2026-12-23-oa4rust-idor-register.md`
- 执行主体：sec-doc-audit-magpie
- 日期：2026-12-23
- 核对基线：`0360b6fe9`（`git rev-parse HEAD`，读时点）
- 改动范围：仅 1 份文档（无代码、无测试改动）
- 判定：完成（待 captain 复核）

## 依据

- t402（oa-verifier）独立验收 t395 判 **PASS**，遗留项之一即本台账仍把 IDOR-10/11 与 P2-12 标为「待办」，且三条目的代码行号取自 t254/t257 时代，早已漂移（登记时 11971-12030 / 12375 / 12173）。
- t395 台账（`docs/ops/2026-12-23-oa4rust-t395-cms-content-read-gates.md`）记录代码提交 `d618687be`、`4c3636b67`（父 `a80b4fbc1`），RED 13 条断言失败 → GREEN 1 passed；cms 集成 8 passed；clippy exit 0。
- 口径约束：只同步**可证**的事实——状态以 t402 的 PASS 判定为准，行号以读时点 HEAD 实测为准，不改动任何未复现的数字（如 P2/P3 族计数）。

## 改动

- `docs/ops/2026-12-23-oa4rust-idor-register.md`
  - §1 IDOR-10（:37）：行号重钉 `cms_assemble_control/src/lib.rs:11971-12030` → `:12085-12169`；门描述由「无 Session；全表 LIMIT 50」改为「`require_session`；空 `docIds` 只回 published/creator/author/admin（仍 LIMIT 50），指定 id 不可读 403」；状态「待办」→「已修 t395」；来源补 t395/t402。
  - §1 IDOR-11（:38）：行号 `:12375` → `:12515-12578`；门描述改为「`require_session` + 脚本 `creator`／`x_cms_appinfo.manager`／admin，非属主 403」；状态同上。
  - §2 IDOR-P2-12（:61）：行号 `:12173` → `:12306-12350`；门描述改为「`require_session` + `cms_gate_fileinfo_read`，越权统一 404（不区分存在性）」；状态「待办」→「已修 t395」。
  - §5 计数表：P1「已修 12 … 待办 2 = IDOR-10/11」→「已修 14（+ IDOR-10/11（t395））… 待办 0」；P2「0 条完整收口」→「已完整收口 1 = P2-12（t395），其余待办」。
  - §8 计数核对：标题口径 t285→t352→t395，补 t395 已修 IDOR-10/11 + P2-12 且 t402 PASS，「现待办 2」→「现待办 0」。
  - §8 来源索引：补 t395、t402 两条。
- 新增本台账。

## 验证

- `git diff --check -- docs/ops/2026-12-23-oa4rust-idor-register.md` → exit 0（无空白/冲突标记问题）。
- 行号与门存在性机械断言（读时点 HEAD `0360b6fe9`，脚本逐区间校验「首行=签名、末行=`}`、区间内出现 `require_session(session)?`」）：
  - `document_list_document_data_u3` 12085-12169 head_ok=True tail_ok=True require_session=True
  - `fileinfo_binary_base64_u3` 12306-12350 head_ok=True tail_ok=True require_session=True
  - `script_load_u3` 12515-12578 head_ok=True tail_ok=True require_session=True
  - 汇总 `RANGES_ALL_OK`。
- 引用提交存在性：`d618687be`、`4c3636b67`、`2904ee872`、`a80b4fbc1` 均 `git cat-file -t` = commit。
- 台账内反引号 repo 路径存在性扫描：41 条候选路径全部命中（`REFS_OK`）。
- 旧计数残留扫描：`待办 2` / `已修 12 =` / `0 条完整收口` 均无命中。
- 未跑项（不是通过）：本机无 `markdownlint`/`markdownlint-cli2` 可执行，未做 markdown 规则 lint；门禁仅 `git diff --check` + 引用存在性 + 上述断言。

## 结果

- 台账与代码现状一致：IDOR-10/11、P2-12 三条为「已修 t395」且行号可在读时点 HEAD 复核；P1 待办由 2 归零，P2 首次出现「完整收口 1」。
- 未新增/未改动任何未复现数字，P2/P3 族计数保持 t285 原推导口径。

## 遗留风险

- 行号属读时点快照，后续提交（如 t397 `security_gate_tests.rs` 合入）会再次漂移；台账内已按历史惯例保留「已修 t395」而非「现行行号」的强承诺。
- 本次未处理 t402 的其他非阻塞遗留（`fileinfo_list_filter` 死代码、匿名 `anonymous_fileinfo_list_document_documentId` 通道口径），按队列另办。

## 元数据 6 项

| 项 | 值 |
|---|---|
| 任务与尝试 | t421 / attempt 2 `3d15a66e-b3e3-4010-820b-1f3da3593ad7` |
| 范围 | 仅 `oa4rust/docs/ops/`（未触碰代码与其他子项目） |
| 红绿证据 | 不适用（纯文档同步）；以机械断言替代：区间断言 `RANGES_ALL_OK`、引用 `REFS_OK` |
| 定向验证计数 | diff --check exit 0；3/3 区间断言通过；4/4 提交存在；41/41 引用路径存在；旧计数残留 0 |
| 提交分组 | 文档一组：`docs/ops/2026-12-23-oa4rust-idor-register.md` + 本台账 |
| 未解决项 | markdownlint 未安装；行号随 HEAD 漂移；t402 其余非阻塞遗留 |
