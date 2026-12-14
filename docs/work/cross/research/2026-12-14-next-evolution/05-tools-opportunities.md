# 工具类子项目演进机会：augmentor / auto-checkin / llm-lab

> 审计日期：2026-12-14
> 范围：`augmentor`、`auto-checkin`、`llm-lab` 三个工具类子项目 + 跨项目共性。
> 方法：只读代码与文档，不跑全量测试/构建；行号以当前工作区为准。
> 说明：本文刻意不看覆盖率数字本身，而是问「覆盖率之外，用户真正得不到的是什么」。
> 优先级是初判（高 / 中高 / 中 / 中低 / 低），供后续排期，不是承诺。

---

## 1. augmentor（Python/FastAPI + React 数据平台）

### A1 把「语义」从哈希 n-gram 换成真实嵌入，并让去重接上语义候选

- **证据**：`augmentor/augmentor/semantic.py:17-21`；`augmentor/augmentor/dedup.py:107-152`；`augmentor/augmentor/quality.py:107-119`
- **现状与问题**：`semantic.py` 用 `zlib.crc32` 的字符二元组哈希当嵌入，注释写明理由是 `sentence-transformers` 在 CI 与本机都没装；去重在模型缺失时回退 n-gram Jaccard；质量评分的 cross-encoder 缺失时只打一行 warning 就降级。于是所有叫「语义相似」「语义去重」的能力，实际口径是词面重叠：改写句、同义表达、换语序都读不出来，阈值 0.9 的语义也与用户预期不同。
- **建议动作**：把嵌入后端做成显式策略（`hash` 默认零依赖，`sentence-transformers` 为可选真值臂），并在 API 响应里回显「实际后端 + 是否降级」；去重增加 MinHash/SimHash 近重复候选 + 可选语义聚类；CI 增加一条装了可选依赖的作业，真正跑到模型臂（维度冲突仍按 `semantic.py:21` 的既定决定拒绝）。
- **预期收益**：这是能力面的真实提升，不是覆盖率数字；同时消除「分数名不副实」的误解。
- **成本与风险**：可选依赖体积大（torch + 权重）、CI 时间与缓存成本高；模型版本变化会改变分数，需要把「口径版本」写进结果，并保留 hash 后端做稳定对照。
- **与现有计划重叠**：`semantic.py:21` 已记录真模型臂因维度冲突被定为「拒配置」，本项是它的后续，不推翻那条决定。
- **优先级初判**：高

### A2 模型调用的 token / 费用账本

- **证据**：`augmentor/augmentor/models/base.py:562-575`（只有请求/错误/重试/耗时计数）；`augmentor/web/src/pages/DataManagement.tsx:502`（翻译是「按 token 计费」的路径）；`augmentor/web/src/types/api.ts:769`（同一措辞）
- **现状与问题**：五个模型后端（baidu/openai/ollama/claude/gemini）都没有采集 token 用量，后端统计只有 `request_count` / `error_count` / `retry_count` / `retry_wait_seconds` / `total_generate_seconds`；而 Web 端明确提示「按 token 计费」，却无法告诉用户花了多少。用户只能事后看供应商账单。
- **建议动作**：在 `BaseModelBackend` 增加 token 账本（prompt / completion / cached），从各后端响应的 usage 字段采集，缺失时用字符数估算并标记 `estimated`；按「一次增强任务 / 一次 API 请求」聚合；把花费估算放进任务结果与页面；写入实验记录。
- **预期收益**：成本可见后可设预算、可比较模型与提示词、可按任务估算；对部署方是直接的运营价值。
- **成本与风险**：各后端 usage 形状不同，ollama 可能没有字段；估算与真实账单必有偏差，必须标注；计价单价属环境信息，只能从配置/环境读，不能入库。
- **与现有计划重叠**：与既有「按 token 计费需用户确认」的 UI 闸互补（`DataManagement.tsx:502-511`）。
- **优先级初判**：高

### A3 原生异步的收尾与并发上限

- **证据**：`augmentor/augmentor/models/base.py:468-479`（默认 `asyncio.to_thread`）；`augmentor/augmentor/models/claude.py:109`、`ernie.py:182`、`gemini.py:111`、`ollama.py:101`、`openai_model.py:108`（各自覆写）；`augmentor/docker/Dockerfile:73`（单个 uvicorn 进程）
- **现状与问题**：五个内置后端都已覆写原生异步，看似齐了；但基类默认仍是线程池，任何新后端或自定义后端都会默默退化。同时单进程没有显式 worker/并发上限，CPU 密集的质量评分与去重会阻塞事件循环。
- **建议动作**：把「默认线程池」写进后端能力自述，并在启动日志/健康端点回显每个后端是原生异步还是线程池；CPU 密集操作统一走线程池或进程池，并给并发上限配置；把压测读数写进文档。
- **预期收益**：并发下延迟与内存更可预测；新后端不会静默退化。
- **成本与风险**：改并发模型需要压测与回归，可能引入 GIL 或进程间序列化成本。
- **与现有计划重叠**：`base.py:484-498` 的注释显示 AU-P1 异步化已完成大半，本项是收尾。
- **优先级初判**：中高

### A4 部署形态：单副本是架构事实，而不是部署选择

- **证据**：`augmentor/docker/docker-compose.yml:52-54`（`replicas: 1`，因为断点/版本/向量库都是本地文件）；`augmentor/docker/Dockerfile:73`（单 uvicorn 进程）
- **现状与问题**：断点、版本、向量库、实验记录全部落在本地文件系统，因此只能单副本；这直接限制了吞吐、高可用与滚动升级，也让多用户/多任务只能排队。
- **建议动作**：先把状态面抽象成接口（checkpoint / version / vector 已有模块边界），提供 `file`（默认）与 `postgres + 对象存储`（可选）两种实现；增强任务用 SQLite 队列起步即可，支持多 worker；文档写清「单副本是默认，不是唯一」。
- **预期收益**：可水平扩展、滚动升级不丢任务、多用户隔离。
- **成本与风险**：三项目里最大的一笔工程；会碰写入语义（单副本本来就是为了避免写竞争），必须先有并发测试与迁移方案。
- **与现有计划重叠**：compose 注释是明确的架构决定，本项是把「唯一形态」变成「默认形态」，不推翻默认。
- **优先级初判**：高（长期；短期先做 SQLite 任务队列）

### A5 Web 端 key 存放与只读面暴露

- **证据**：`augmentor/web/src/services/api.ts:188-202`（localStorage 明文，注释自承「不是保密措施」）；`augmentor/api/main.py:81-88`（读操作与 `/api/health` 不受 key 影响）；`augmentor/api/deps.py:45-62`
- **现状与问题**：写操作有 `X-API-Key`，读操作（数据、版本、实验、可视化）完全不需要；浏览器把 key 明文放 localStorage，任何同源脚本或 XSS 都能读。面板一旦绑定非回环地址，读面就是开放的数据面。
- **建议动作**：短期给只读面也加可选鉴权（同一 key 或只读 token），UI 显示当前鉴权状态；中期改成服务端会话（HttpOnly cookie + CSRF）或至少 sessionStorage 并提示风险；CORS 默认收紧并文档化。
- **预期收益**：不再只靠「绑回环」一条保命；XSS 后果降低。
- **成本与风险**：会话/CSRF 是一整套改动；只读鉴权会让现有匿名页面失效，需要迁移开关。
- **与现有计划重叠**：`api.ts:180-190` 的注释明确说「要更强的存放位置就得配后端会话/CSRF 那一整套，超出这一格的范围」——本项就是那一步。
- **优先级初判**：中高（取决于是否真的要离开本机）

### A6 质量评分的降级口径不可见

- **证据**：`augmentor/augmentor/quality.py:107-119`（ImportError → warning + `"fallback"`）；`augmentor/augmentor/dedup.py:107-110`
- **现状与问题**：没有 cross-encoder 时只打一行日志，分数照旧返回；调用方无法区分「模型口径」与「简化口径」，拿降级分做基线对比会得出错误结论。
- **建议动作**：在 `QualityScore` 增加 `backend` / `degraded` 字段（照抄已有 `semantic_evaluated` 的先例），API、Web、CLI 同步展示。
- **预期收益**：用户能判断分数可比性，避免误用。
- **成本与风险**：响应契约变更，需要同步全部契约测试。
- **与现有计划重叠**：`quality.py:52-56` 已有 `semantic_evaluated` 先例，属同型扩展。
- **优先级初判**：中

### A7 配置项「只校验、无消费方」

- **证据**：`augmentor/augmentor/config.py:464`（sampler.dimensions）、`config.py:480`（expander.strategies）、`config.py:496`（tracker.metrics）——三处注释自述「今天没有产品消费方」
- **现状与问题**：三节配置有判据、有文档、无读者；用户改了不生效，属于「假能力面」。
- **建议动作**：逐键决定「接线或删除」：`tracker.metrics` 接进实验记录；sampler/expander 要么接进 pipeline，要么标 deprecated 并在加载时警告。
- **预期收益**：配置面与能力面一致，减少误导。
- **成本与风险**：删除会破坏已有配置文件，需要 deprecation 周期。
- **与现有计划重叠**：与项目正在做的「零读者收口」直接重叠（注释提到 L154/B224）。
- **优先级初判**：中

### A8 仓库根部的示例数据卫生

- **证据**：`augmentor/身份证、工作证明`、`augmentor/选房、签约、付款`（git 已跟踪，无扩展名，约 400/300 字节的 ShareGPT 片段）
- **现状与问题**：示例数据裸放在项目根，无扩展名，命名像真实业务材料；既不好找，也容易被误当真实数据，与仓库的隐私治理精神不一致。
- **建议动作**：移到 `examples/` 并加 `.json` 后缀，README 指路；或直接删除。
- **预期收益**：根目录清晰，示例可发现。
- **成本与风险**：极低；移动会改测试/文档引用。
- **与现有计划重叠**：无
- **优先级初判**：低

**augmentor Top 3**：A1（真实语义）、A2（成本账本）、A4（部署形态）。
**augmentor 别做**：继续堆 REST 端点或页面。81 个端点、11 个页面已经是宽面；在语义口径、成本可见性与单副本限制没解决前，新增端点只会继续摊薄每个端点的真实价值。把预算放在 A1/A2/A4。

---

## 2. auto-checkin（Node / Playwright / Express 签到面板）

### B1 固定 sleep → 事件驱动等待 + 统一超时预算

- **证据**：`auto-checkin/src/sites/vyceai.ts:138`、`:146`；`auto-checkin/src/sites/newapi-client.ts:314`、`:324`、`:361`、`:580`；`auto-checkin/src/sites/agentrouter.ts:53`、`:113`
- **现状与问题**：适配器里大量 `waitForTimeout(1500/2000/3000/4500)`。总时长随站点数与页面步骤线性膨胀；站点慢时仍可能不够，站点快时纯浪费。失败时也很难归因：是「没等到」还是「选择器变了」。
- **建议动作**：抽一个 `waitForAny(locator/text/url, deadline)` 工具，优先 `waitForSelector` / `waitForURL` / `expect.poll`；每个适配器声明一个从 `config.browser.timeoutMs` 派生的总预算；每步耗时写进日志与结果。
- **预期收益**：运行更快更稳，失败可归因。
- **成本与风险**：三站点都要改，必须在真实站点回归（CI 替代不了）；反爬页可能故意延迟，事件等待要保留退避。
- **与现有计划重叠**：现有重试（`runner.ts:74-98`）只在整站失败后重跑，不解决站内等待。
- **优先级初判**：高

### B2 结构化失败原因与分层重试

- **证据**：`auto-checkin/src/types.ts:47-66`（status 四态 + message 自由文本）；`auto-checkin/src/runner.ts:64-98`（异常统一收敛为 failed，重试默认关闭）
- **现状与问题**：所有失败都压成 `failed` + 一句话，面板无法区分「登录失效 / WAF 拦截 / 网络超时 / 选择器变更 / 站点维护」；重试对全部 failed 一视同仁，而人机验证类失败重试只会再撞一次。
- **建议动作**：`CheckinResult` 增加 `reason` 枚举（auth_expired、challenge_required、network、selector_drift、site_error、unknown）与 `retryable` 布尔；适配器显式返回；runner 只对 retryable 重试；面板按 reason 分组与告警。
- **预期收益**：可运维性大幅提升，减少无效重试与人工排查。
- **成本与风险**：契约变更（落库记录需兼容旧数据）；reason 的判定分散在三个站点里，需要测试钉住。
- **与现有计划重叠**：第 60 轮重试已存在，本项是「有判据的重试」。
- **优先级初判**：高

### B3 反爬脆弱性：把「检测到挑战」变成一等状态

- **证据**：`auto-checkin/src/sites/agentrouter.ts:36-45`、`:119-148`（阿里云 WAF 滑块，人工拖）；`auto-checkin/src/sites/newapi-client.ts:403-411`（Turnstile token 轮询）
- **现状与问题**：挑战页靠「余额读不到」间接推断，等待逻辑散落在适配器里；无头模式无人可拖时只能失败退出；没有每站的成功率/挑战率统计，站点恶化只能靠人感觉。
- **建议动作**：统一 `ChallengeDetected` 结果（站点、类型 turnstile/waf、是否需要人工）；有头模式才等人工，无头模式快速失败并给明确提示；记录每站最近 N 次结果，面板显示挑战率与平均耗时。
- **预期收益**：失败更快更清楚；能看出哪个站点在恶化。
- **成本与风险**：站点页面会变，检测本身也脆弱；人工等待必须有上限，避免任务挂死。
- **与现有计划重叠**：`DEPLOY.md:40-50` 已说明人工过滑块流程，本项是把它产品化。
- **优先级初判**：中高

### B4 站点接入：适配器接口太薄，登录逻辑重复

- **证据**：`auto-checkin/src/types.ts:69-105`（`SiteAdapter` 只有 id/name/baseUrl/authType/checkin）；`auto-checkin/src/sites/index.ts:10-14`（手写数组注册）；`auto-checkin/src/sites/newapi-client.ts`（约 24 KB，登录/表单/Turnstile/OAuth 全在一起）
- **现状与问题**：新增一个 new-api 系站点要复制大段登录流程；接口没有「站点能力」（密码/OAuth、PoW、Turnstile）、没有版本或健康自述；注册靠手改数组。
- **建议动作**：定义组合式能力（`AuthStrategy`、`ChallengeStrategy`、`QuotaReader`），把 new-api 系抽成共享基类；适配器声明 capabilities；注册改为清单/目录扫描；为第二家同系站点写一个「只配置不写代码」的接入示例与测试夹具。
- **预期收益**：接入成本从「复制 24 KB」变成「声明配置」，也更可测。
- **成本与风险**：重构会碰三个已验证站点，必须保持行为等价；抽象过度会伤害可读性，建议在第二个同系站点出现时再抽。
- **与现有计划重叠**：现有三站点已稳定，属结构性投资。
- **优先级初判**：中高（若计划继续加站点则为高）

### B5 面板隐私边界：截图与持久会话

- **证据**：`auto-checkin/src/server.ts:146-167`（token 只护 `/api/`，`/screenshots` 静态直出）；`auto-checkin/src/browser.ts:50-67`（每站持久化 userDataDir，含 cookie；启动参数含 `--no-sandbox`）
- **现状与问题**：失败截图可能含账号、余额、邮箱；任何能访问面板端口的人都能拿 `/screenshots` 下的图（默认绑回环，但改 host 就暴露）。会话目录是长期凭据，无加密、无清理策略；`--no-sandbox` 降低浏览器隔离。
- **建议动作**：截图静态路径也走同一 token 中间件（或签名 URL）；截图默认只留最近 N 张并按 TTL 清理；文档强调面板必须绑回环或放在反代后；评估去掉 `--no-sandbox` 或至少注释说明代价；会话目录加权限提示与「清空会话」按钮。
- **预期收益**：隐私边界与 AGENTS.md 一致，泄露面缩小。
- **成本与风险**：token 护静态资源需要前端改法（`img` 标签带不了 header，需受控路由或签名 URL）；清理策略可能删掉排查证据。
- **与现有计划重叠**：`.gitignore` 已排除 sessions/screenshots，本项补的是运行时暴露面。
- **优先级初判**：高

### B6 覆盖率棘轮只盯少数文件，缺口最大的恰在 runner

- **证据**：`auto-checkin/coverage-baseline.json:2-11`（runner 87.18、scheduler 91.16、login 36.76）；`auto-checkin/scripts/coverage-ratchet.mjs:61-78`（只按 baseline 的键校验）
- **现状与问题**：棘轮机制本身是好的，但地板来自「现量校准」而非目标；runner 是并发/重试/锁的关键路径，87% 意味着失败与竞态分支没测；login 的 36.76 被归为「CLI 结构不可测」。
- **建议动作**：把 runner 的重试/锁/并发分支补成可注入依赖的测试（时钟、适配器桩），目标 95；login 把主流程抽成可测函数，CLI 只留参数解析；棘轮增加历史地板表，防止「校准」变成「下调」。
- **预期收益**：关键路径敢改；覆盖率从数字变成风险图。
- **成本与风险**：需要重构可测性，可能改动运行时代码；不能为了数字写假测试。
- **与现有计划重叠**：B1/B2 的改动本身就需要这些测试。
- **优先级初判**：中

### B7 部署形态仍是 Windows 计划任务 + 本地面板

- **证据**：`auto-checkin/DEPLOY.md:1-18`（换机器复刻计划任务）；`auto-checkin/run-once.bat`；`auto-checkin/src/server.ts:329-331`（本地监听）
- **现状与问题**：部署强绑定 Windows；没有容器、systemd、健康检查或进程监督；面板与签到进程同生共死。
- **建议动作**：提供 Dockerfile/compose（含 Playwright 依赖）或 Linux systemd 单元；面板与 runner 拆成两个进程（共享 data 目录与锁）；加 `/healthz`。
- **预期收益**：可部署到 NAS/服务器，跨平台，重启不丢面板。
- **成本与风险**：Playwright 有头模式在容器里需要 Xvfb/远程显示，人工过验证要额外方案；跨进程锁需复核。
- **与现有计划重叠**：`proper-lockfile` 锁已经为多进程准备了基础。
- **优先级初判**：中

### B8 部署文档里出现实机主机名

- **证据**：`auto-checkin/DEPLOY.md:5`
- **现状与问题**：文档写入了实机主机名。根 AGENTS.md 明确「个人与环境信息一律不入库」；主机名不是凭据，但属环境定位信息，不应出现在公开仓库。
- **建议动作**：替换为 `<DEPLOY_HOST>` 之类的占位符，并全仓 grep 同类模式。
- **预期收益**：合规，减少环境指纹。
- **成本与风险**：零；纯文档改动。
- **与现有计划重叠**：与仓库既有 secrets 守卫同一治理目标，但该守卫不覆盖子项目文档，说明守卫覆盖范围也值得扩。
- **优先级初判**：中（低成本、规则明确）

**auto-checkin Top 3**：B1（等待策略）、B2（失败分类）、B5（隐私边界）。
**auto-checkin 别做**：自动绕过人机验证或反爬。`DEPLOY.md:47-50` 已明确「反爬绕过不在本项目范围」；法律与维护成本都高，而且 B3 的「挑战检测 + 人工流程」已能显著改善体验。

---

## 3. llm-lab（NumPy / PyTorch 教学项目）

### C1 讲义与代码不同步：02 讲 RoPE，代码用学习式绝对位置

- **证据**：`docs/projects/llm-lab/README.md:23`（02 讲关键词含 RoPE）；`llm-lab/minigrad/nn.py:204-221`（`wte + wpe`，学习式绝对位置）
- **现状与问题**：讲义讲 RoPE，代码轨用的是学习式绝对位置；学生会以为代码演示了讲义内容。位置编码是现代 LLM 的核心概念，也能与 KV cache 的位置偏移联动讲清楚。
- **建议动作**：在 minigrad 实现 RoPE 并做成可切换配置（learned/rope），配一个测试证明两者都能训练；讲义直接引用代码行；或明确写「概念讲解，代码留作练习」。
- **预期收益**：教学一致性，且 RoPE 是现役模型的关键概念。
- **成本与风险**：RoPE 与 KV cache 的交互要小心（`torchgpt/model.py:142` 已有 `pos_offset`），测试需覆盖增量解码。
- **与现有计划重叠**：无
- **优先级初判**：高

### C2 可视化只有注意力热图

- **证据**：`llm-lab/minigrad/visualize.py:26-85`（`attention_maps` / `to_html` / `demo`）
- **现状与问题**：只有注意力热力图 HTML；没有 loss 曲线、学习率、梯度范数、采样分布或 KV cache 加速比。学生看得到「注意力」，看不到「训练发生了什么」。
- **建议动作**：加训练历史（loss/lr/grad norm）落盘与静态图、采样分布与温度/top-k 对比图、KV cache 加速比对比；统一一个 `make viz` 或 `python -m minigrad.visualize`。
- **预期收益**：从「看代码」到「看见行为」，是教学项目最高杠杆的体验改进。
- **成本与风险**：matplotlib 是新增依赖，可改为零依赖 SVG/HTML；不要做成 dashboard 大工程。
- **与现有计划重叠**：无
- **优先级初判**：中高

### C3 llm-lab 没有 CI

- **证据**：`.github/workflows/`（9 个 workflow，无 llm-lab）；`llm-lab/pyproject.toml:11-13`（pytest 配置）
- **现状与问题**：95 个用例只在本地跑；没有 ruff/pytest 门禁，也没有「无 torch 62 passed / 10 skipped」的矩阵；改代码不会自动红。它是三个工具项目里唯一没有 CI 的。
- **建议动作**：加 `llm-lab-ci.yml`：ruff check + pytest（NumPy 轨）作为必过；torch 轨作为可选 job（缓存 wheel）；断言 skipped 数量不增加。
- **预期收益**：教学代码也保持可信，防止示例腐烂。
- **成本与风险**：torch job 慢且体积大，可只跑 CPU、限定 paths。
- **与现有计划重叠**：augmentor 与 auto-checkin 已有 CI，llm-lab 是唯一缺口。
- **优先级初判**：高（低成本）

### C4 缺少「练习」与交互式入口

- **证据**：`llm-lab/tests/`（16 个测试文件，验证性质）；`docs/projects/llm-lab/` 的 10 讲讲义；仓库内未见 `.ipynb`
- **现状与问题**：讲义 + 可运行代码 + 测试，但没有填空式练习、notebook 或「改一个超参看结果」的引导；学习者容易变成读者。
- **建议动作**：每讲加一个 exercise（TODO 函数 + 对应测试，默认 skip 或 xfail），或提供 marimo/Jupyter notebook；给一个 `make lab` 入口。
- **预期收益**：主动学习，留存率高。
- **成本与风险**：维护成本翻倍（练习也要测）；notebook diff 难读，建议 marimo 或 py 脚本 + 文档。
- **与现有计划重叠**：与 `docs/projects/llm-lab/00-学习路线.md` 的建议顺序相关。
- **优先级初判**：中

### C5 与现代 LLM 教学的差距：架构与推理优化只停在概念

- **证据**：`llm-lab/minigrad/nn.py:91-101`（LayerNorm）、`:174`（GELU MLP）、`:201-208`（MHA + 学习位置）；`llm-lab/torchgpt/model.py:23-43`（标准 MHA）；`docs/projects/llm-lab/10-推理优化.md`（讲义有 KV cache / 量化 / 投机解码）
- **现状与问题**：代码覆盖的是 GPT-2 式架构；讲义讲了现代概念，但代码里没有 GQA/MQA、RMSNorm、SwiGLU、RoPE、FlashAttention、量化或投机解码的可运行实现。学生学完与现代开源模型（Llama 系）之间有断层。
- **建议动作**：加一条「现代块」可选轨（RMSNorm + RoPE + SwiGLU + GQA），用同一份教学数据对比参数量/速度/困惑度；量化与投机解码至少给最小实现与测试。
- **预期收益**：与现役模型对齐，是教学价值最大的一步。
- **成本与风险**：范围容易膨胀；建议一次只加一个组件，并配「为什么」的讲义。
- **与现有计划重叠**：与 C1 的 RoPE 共享一部分工作。
- **优先级初判**：中高

### C6 两条轨的可运行门槛与可复现性

- **证据**：`llm-lab/requirements.txt`、`llm-lab/requirements-torch.txt`；`llm-lab/pyproject.toml:7-9`（解释 torch 为何不锁版本）；`llm-lab/README.md`（无 torch 时 10 skipped）
- **现状与问题**：torch 不锁版本是有意为之，但没有记录「当时验证过的版本组合」；skip 只是一个数字，学生不知道自己缺什么、跳过的是哪几讲。
- **建议动作**：在 README/CI 记录验证过的 Python + torch 组合；pytest 的 skip 原因带讲义编号；提供一行安装指引。
- **预期收益**：降低上手失败率。
- **成本与风险**：低。
- **与现有计划重叠**：C3 的 torch job 会顺带给出组合。
- **优先级初判**：中低

### C7 工作区混入 __pycache__、.coverage 等运行产物

- **证据**：`llm-lab/__pycache__/`、`llm-lab/tests/__pycache__/`、`llm-lab/.coverage`、`llm-lab/.pytest_cache/`
- **现状与问题**：虽然多半被 `.gitignore` 拦住，但污染目录、干扰搜索（本次 glob 前 100 条几乎全是 `.pyc`）。
- **建议动作**：确认 `.gitignore` 覆盖并清理工作区；文档加一条「提交前清理」；CI 用干净环境。
- **预期收益**：目录可读，搜索更快。
- **成本与风险**：零。
- **与现有计划重叠**：无
- **优先级初判**：低

**llm-lab Top 3**：C1（讲义与代码一致）、C3（CI）、C5（现代架构轨）。
**llm-lab 别做**：把它打包成可发布的 pip 库。`llm-lab/pyproject.toml:3-5` 已明确「只放工具配置，不做打包」；教学仓库的价值在讲义与练习，不在分发，打包会把维护重心从内容转到兼容性。

---

## 4. 三者共性机会

### D1 可观测性：三个工具都只有文本日志

- **证据**：`augmentor/api/main.py:169-175`（RequestLogging/RequestTrace，无 `/metrics`）；`auto-checkin/src/logger.ts`（文本日志）；`llm-lab/minigrad/train.py`（打印式进度）
- **现状与问题**：没有统一的结构化字段、没有指标端点、没有运行产物（每次运行的 JSON 结果）。跨项目无法回答「跑了多久、失败在哪、花了多少」。
- **建议动作**：定义一份共享的 run record schema（JSONL：project、version、started_at、duration、status、counters）；augmentor 暴露 `/metrics`（Prometheus 文本即可）；auto-checkin 面板读取同一 schema；llm-lab 写 `experiments/runs`。
- **预期收益**：三项目统一观察，也为 A2/B2 提供落点。
- **成本与风险**：schema 要克制，避免过度设计；augmentor 已有 RequestTrace 可复用。
- **与现有计划重叠**：A2、B2。
- **优先级初判**：高

### D2 版本来源单一化：三种形态，没有一份发布说明

- **证据**：`augmentor` 无 `pyproject.toml`（只有 requirements + `cli.py`）；`auto-checkin/package.json:5`（private，1.0.0）；`llm-lab/pyproject.toml:3-5`（明确不做打包）；`augmentor/docker/docker-compose.yml:20`（镜像 tag 3.0.0）与 `augmentor/web/package.json:3`（3.0.0）靠人手同步
- **现状与问题**：三种有意不同的形态，但都没有 CHANGELOG 或版本标签；augmentor 的 Web 与镜像版本已经靠手抄，迟早漂移。
- **建议动作**：不强行统一打包，改为统一「版本来源单一」：每个项目一个权威版本文件，Docker tag 与文档从它读；加 CHANGELOG.md 与 `vX.Y.Z` tag 约定。
- **预期收益**：发布可追溯，镜像与前端版本不再漂移。
- **成本与风险**：需要一次性对齐现有版本号，并写一个小脚本。
- **与现有计划重叠**：无
- **优先级初判**：中

### D3 依赖治理：可选重依赖散落在各项目

- **证据**：`augmentor/requirements.txt` 与 `requirements-core.txt`（可选：sentence-transformers / faiss / 多模态）；`auto-checkin/package.json:21-28`（Playwright 精确锁定）；`llm-lab/requirements-torch.txt`（torch 不锁）
- **现状与问题**：三项目各自管依赖，没有一份「最小 / 可选 / 重」矩阵；augmentor 的 Docker 用 `INSTALL_OPTIONAL` 开关（`Dockerfile:28-29`、`:54-56`），auto-checkin 钉死 Playwright，llm-lab 故意不锁 torch。新人不知道「装什么才能跑什么」。
- **建议动作**：在 docs 写跨项目依赖矩阵（用途 / 是否必需 / 版本策略 / CI 是否安装）；每项目提供 `requirements-min` 与 `requirements-optional`；升级记录走同一份文档。
- **预期收益**：上手路径清楚，CI 也能按矩阵跑。
- **成本与风险**：低；主要是文档与一次整理。
- **与现有计划重叠**：A1（sentence-transformers 就在可选集）。
- **优先级初判**：中高

### D4 上手成本：三种入口，没有统一 quickstart

- **证据**：augmentor（`uvicorn api.main:app` / `npm run dev`）；auto-checkin（`npm start`、`npm run login`、面板 `127.0.0.1:8787`）；llm-lab（`pytest`、`python -m minigrad.train`）
- **现状与问题**：各自 README 完整，但没有「从仓库根一次跑起来」的路径；新手要读三份文档才知道先装什么。
- **建议动作**：根目录加 QUICKSTART.md 与统一任务入口（Makefile/justfile：`make augmentor`、`make checkin`、`make lab`）；可选 devcontainer 把 Node 22 + Python 3.12 + Playwright 依赖装好。
- **预期收益**：降低首公里成本，也给自动化一个统一入口。
- **成本与风险**：devcontainer 体积大；Makefile 在 Windows 需要说明。
- **与现有计划重叠**：D3。
- **优先级初判**：中

### D5 文档归属：项目文档与过程文档两套目录

- **证据**：`docs/projects/{augmentor,llm-lab}/`（已发布）；`docs/work/augmentor/README.md:3-7`（过程留痕六类子目录）；`docs/STRUCTURE.md`
- **现状与问题**：规则清楚，但三项目文档数量不均（augmentor 有大量站点文档；llm-lab 有 10 讲；auto-checkin 只有 README/DEPLOY）。过程文档与发布文档的边界对新人仍不直观。
- **建议动作**：每个子项目 README 顶部加固定导航块（已发布文档 → `docs/projects/...`；过程文档 → `docs/work/...`）；`docs/STRUCTURE.md` 补一个三项目例子。
- **预期收益**：找文档从「猜」变成「按规则走」。
- **成本与风险**：低。
- **与现有计划重叠**：无
- **优先级初判**：低

### D6 密钥与环境治理不一致

- **证据**：`auto-checkin/DEPLOY.md:5`（主机名）；`augmentor/身份证、工作证明` 等示例文件；根 `AGENTS.md` 的 Secrets & Environment Data 节
- **现状与问题**：三项目都有 `.env.example` 的好习惯，但仍有一处主机名和一批命名像真实材料的示例数据；现有 secrets 守卫只覆盖 laiyipao 的 Go 服务，子项目文档不在扫描范围。
- **建议动作**：把 secrets 守卫扩成仓库级脚本（扫描所有子项目文档与示例文件），在 CI 里跑；DEPLOY.md 改占位符。
- **预期收益**：规则从「文档要求」变成「门禁」。
- **成本与风险**：误报需要 allowlist；扫描要避免读取真值文件本身。
- **与现有计划重叠**：B8。
- **优先级初判**：中高

**跨项目推荐顺序**：D1（可观测性）→ D3（依赖矩阵）→ D6（治理门禁）→ D4（quickstart）→ D2/D5。
**跨项目别做**：为了「统一」而统一技术栈。三项目分别用 Python/React、Node/Playwright、NumPy/PyTorch 是有教学与场景理由的；统一只会增加迁移成本，不增加价值。要统一的是约定（版本来源、run record、依赖矩阵），不是技术。

---

## 附：一句话结论

- augmentor 的下一跃迁是「语义真实 + 成本可见 + 可横向扩展」，不是更多端点。
- auto-checkin 的下一跃迁是「可归因的等待与失败 + 隐私边界」，不是更多站点。
- llm-lab 的下一跃迁是「讲义与代码一致 + 现代架构轨 + CI」，不是打包分发。

---

## 补充核验与深化（attempt 5）

> 本节由 attempt 5 追加，不改写上文。分两部分：① 对原文关键论断做独立抽查（只读，不跑测试）；② 深挖跨项目 D1「可观测性 / run record」，给出可落地的最小方案。

### 一、关键论断抽查（8 条，全部 PASS）

抽查口径：逐条读代码/配置原文，带行号；未跑全量测试。

| # | 原文论断 | 结论 | 证据 |
|---|---|---|---|
| 1 | augmentor `semantic.py` 用 crc32 字符二元组哈希伪装「语义」，真模型臂因未装依赖被定为拒配置 | PASS | `augmentor/augmentor/semantic.py:17-21`（注释自承 sentence-transformers 在 CI 与本机都没装、用字符二元组哈希零依赖，真模型臂 L340/A268 定「拒配置」）；`:90`（`crc32 而非 hash()`，因后者每进程随机化）；`:92`（`rows[i, zlib.crc32(ngram.encode("utf-8")) % dimension] += 1.0`） |
| 2 | `base.py` 无 token 账本，但 Web 端明确提示翻译「按 token 计费」 | PASS | `augmentor/augmentor/models/base.py:562-585`（统计只有 `request_count` / `error_count` / `retry_count` / `retry_wait_seconds` / `total_generate_seconds`，无 token 字段）；`augmentor/web/src/pages/DataManagement.tsx:502`「翻译是这一页唯一**按 token 计费**的动作」、`:511`；`augmentor/web/src/types/api.ts:769`「这是**按 token 计费**的那条路径」 |
| 3 | `docker-compose.yml` `replicas: 1` 是架构事实（断点/版本/向量库都是本地文件） | PASS | `augmentor/docker/docker-compose.yml:52-54`（`:52` 注释「断点、版本与向量库都基于本地文件，单副本部署避免写竞争」，`:54` `replicas: 1`） |
| 4 | auto-checkin 适配器大量固定 `waitForTimeout(1500/2000/3000)` | PASS | `auto-checkin/src/sites/vyceai.ts:138`（1500）、`:146`（3000）；`auto-checkin/src/sites/agentrouter.ts:53`（1500）、`:113`（1000）、`:134`（2000）、`:140`（3000）；`auto-checkin/src/sites/newapi-client.ts:314`（1500）、`:324`（3000）、`:334`（1500） |
| 5 | runner 把所有异常收敛为 `failed`，重试对所有 failed 一视同仁（无 reason 判据） | PASS | `auto-checkin/src/runner.ts:64-70`（注释「任何异常都收敛为 failed 结果」、`catch` → `failedResult(...运行异常…)`）；`:74-97`（重试只判 `result.status !== "failed"`，注释明说「只有运行异常类的 failed 才有重试价值」但没有 reason 字段可判）；`auto-checkin/src/types.ts:47-66`（`CheckinResult` 只有四态 status + 自由文本 message，无 reason/retryable） |
| 6 | `server.ts` 的 `PANEL_TOKEN` 只护 `/api/`，`/screenshots` 静态直出 | PASS | `auto-checkin/src/server.ts:146-162`（`:155` `if (!req.path.startsWith("/api/")) return next();`，注释 `:150-154` 明说截图静态面放行）；`:164-167`（`app.use("/screenshots", express.static(...))`）；README `:126` 亦自述「仅 /api/ 接口需要凭据」 |
| 7 | `DEPLOY.md` 写入实机主机名（违反根 AGENTS.md 环境信息不入库） | PASS | `auto-checkin/DEPLOY.md:5`「本文所有参数均从已跑通的实机（`PC-20260417JOSA`）导出」——具体主机名在公开仓库文档中 |
| 8 | 覆盖率棘轮只按 baseline 现量键校验，地板来自校准而非目标 | PASS | `auto-checkin/coverage-baseline.json:2`（注释自承「地板钉现量」「runner 校准至 87.18」「login.ts 的 main CLI 体为进程绑定结构性不可测」）；`auto-checkin/scripts/coverage-ratchet.mjs:61`（`for (const [file, floor] of Object.entries(baseline))` —— 只遍历 baseline 的键，未列入的文件不设防）、`:69-75`（低于地板报错、高于只打印"请同步抬高"，无历史地板表防下调） |

补充事实（供 D1 用）：`llm-lab/minigrad/visualize.py:26-85` 确只有注意力热图（`attention_maps` / `to_html` / `demo`），无 loss/lr/梯度可视化；`llm-lab` 讲义 02 讲确实出现 RoPE（`docs/projects/llm-lab/02-嵌入与位置编码.md:138,146`）而代码用学习式绝对位置（`llm-lab/minigrad/nn.py:204-221`，`:221` `x = self.wte(idx) + self.wpe(...)`）；9 个 workflow 中无 llm-lab（`.github/workflows/` 实测 9 个文件，无 `llm-lab*.yml`）。

抽查结论：原文 31 条机会的关键论据经独立复核均成立，无需修订；下文深化 D1。

### 二、D1 深化：统一最小 run record（可落地方案）

原文 D1 只给出方向（共享 JSONL schema + `/metrics`），未落到字段、落点与存储选型。本节补齐。

#### 2.1 统一最小 run record schema（字段级）

一条 run record = 一次「有始有终的操作」（一次增强任务 / 一次翻译 / 一次签到 / 一次训练），**不是**每个 HTTP 请求一条（避免噪声）。JSONL，一行一条；所有项目共用核心字段，`meta` 容纳项目特有扩展。

| 字段 | 类型 | 必填 | 说明 / 取值 |
|---|---|---|---|
| `schema_version` | string | 是 | 如 `"1.0"`；结构演进时递增，消费方按此分支 |
| `run_id` | string | 是 | UUID，单次执行唯一；用于把文本日志行关联到本条记录 |
| `project` | enum | 是 | `augmentor` / `auto-checkin` / `llm-lab` |
| `component` | string | 是 | 粗粒度来源：端点组 / 站点 / 代码轨，如 `translate`、`vyceai`、`minigrad.train` |
| `operation` | string | 是 | 细粒度动作，如 `augment` / `quality_eval` / `checkin` / `train` |
| `started_at` / `ended_at` | string | 是 | ISO8601 UTC；与 `duration_ms` 互校 |
| `duration_ms` | number | 是 | 墙钟耗时 |
| `status` | enum | 是 | `success` / `partial` / `failed` / `skipped`——对齐 auto-checkin 四态并补 `partial`（翻译部分失败等） |
| `error_class` | enum \| null | 否 | `auth_expired` / `challenge_required` / `network` / `selector_drift` / `site_error` / `model_error` / `validation` / `unknown`——直接复用 B2 建议的 reason 枚举，使 B2 的「失败分类」与 D1 的「可观测」共用一套词表 |
| `counters` | object | 否 | token（`prompt` / `completion` / `cached` / `estimated`）、`model_call_count`、`items_in` / `items_out`、`retry_count` 等；数值计数集中在此，避免顶层字段爆炸 |
| `degraded` | boolean | 否 | 本次是否走了降级路径（hash 嵌入 / n-gram 去重 / cross-encoder fallback）——承接 A1/A6 的「降级口径可见」 |
| `backend` | string \| null | 否 | 实际生效后端/模型标识（语义后端、模型名、向量后端），只记标识不记密钥 |
| `artifacts` | array | 否 | `{kind, path}` 列表：导出文件 / checkpoint / 截图 / 注意力 HTML |
| `request_id` | string \| null | 否 | 关联 augmentor 现有 `X-Request-ID`（`api/main.py:175` 的 `RequestTraceMiddleware` 已在生成） |
| `message` | string | 否 | 人可读摘要（可复用现有 `CheckinResult.message`） |
| `meta` | object | 否 | 项目特有：augmentor 放数据集名/质量分；auto-checkin 放 balance/reward/currency；llm-lab 放 loss/lr/grad_norm |

**约束**：`AGENTS.md` 禁止密钥/环境真值入库——run record 只记后端**标识**与数值，绝不写 API key、token 值、真实主机/路径；路径用相对项目根的相对路径。

#### 2.2 三个项目各自在哪写入（文件级定位）

- **auto-checkin（最佳落点，已有半结构化记录）**：`auto-checkin/src/store.ts:15-18`（`DB_PATH = data/records.json`，`Db { records: CheckinResult[] }`，`:77-85` `addRecord` 已有 2000 条上限 + 原子写）已经是一份「准 run record」，但字段是 `CheckinResult`（四态 + message + screenshot + durationMs）。落法：保留 `records.json` 供面板（UI 已依赖它），**新增** `data/run-records.jsonl` 作 append-only 记录，在 `auto-checkin/src/runner.ts:64-98` 的 `runOneSafe`（唯一汇聚点，已知 status/duration/message/screenshot）写出；先在 `auto-checkin/src/types.ts:47-66` 的 `CheckinResult` 增 `schema_version` / `error_class` / `counters`。B2 的 reason _enum 就落在这里，一份改动同时满足 B2 与 D1。
- **augmentor（落点需选边界，不要在中间件层全量记）**：`augmentor/api/main.py:168-175` 已有 `RequestLoggingMiddleware` 与 `RequestTraceMiddleware`（生成 request id），但那是 per-request，不适合当 run record。落法：新建 `augmentor/augmentor/run_record.py`（append 函数 + schema 校验），在**任务边界**而非请求边界写入——增强 `augmentor/augmentor/pipeline.py`、翻译 `dataset_ops`、`augmentor/augmentor/quality.py` / `dedup.py`（写 `degraded` 与 `backend`）、导出；落点放白名单数据根下（与现有写操作门禁一致，`api/main.py:80-89` 的 `WriteTransportGate` 口径）；`/metrics` 从 `RequestTraceMiddleware` 的计数派生，只暴露聚合指标不暴露单条记录。
- **llm-lab（落点最干净）**：`llm-lab/minigrad/train.py:49-65` 的 `train(...)` 已有 `return_stats=False/True` 参数，训练结束能拿到 stats 字典——在 `return_stats` 分支顺手写一条 `experiments/runs/<run_id>.jsonl`（`meta` 放 loss/lr/grad_norm）；`llm-lab/torchgpt/train.py` 同构补一份；`llm-lab/experiments/scaling_law.py` 已有 CSV 输出，补 sidecar run record 即可。仓库已有 `llm-lab/experiments/` 与 `llm-lab/checkpoints/` 目录，落点现成。

#### 2.3 存储选型与理由

- **第一阶段统一用 append-only JSONL 文件**：三个项目都已用本地文件、无需新依赖、可 grep、与现有 `.gitignore`（sessions/data/logs 已排除）一致；append-only 天然适配「一次操作一条」的语义，崩溃只丢尾行不破坏全局（对比 auto-checkin 现有整份重写 `records.json`，JSONL 更安全）。
- **保留各项目已有的专用存储**：auto-checkin 的 `records.json`（面板读多写少 + 2000 上限）继续服务 UI，run-records.jsonl 是独立的可观测流，二者由 `run_id` 关联，不互相替代。
- **SQLite 作为第二阶段可选项，非第一天**：当 augmentor 走完 A4（多 worker / 共享存储）后，文件追加会有并发写竞争，届时把 JSONL 汇入 SQLite 做查询层；llm-lab/auto-checkin 单进程场景长期无需 SQLite。理由：避免为「可观测」提前引入并发复杂度，与项目"简单优先"（AGENTS.md 第 2 条）一致。
- **不放数据库/远端**：三项目均为本机工具，引入外部存储会破坏零配置可用（augmentor 探针、auto-checkin 定时都依赖无外部依赖）。

#### 2.4 与现有文本日志共存

- 分工：run record = 机器可读、一次一条、放在操作完成点；文本日志（auto-checkin `src/logger.ts:15-27` 按天写 `logs/<day>.log`；augmentor `RequestLoggingMiddleware`；llm-lab `train.py` 的 `verbose` print）= 人可读、一步多行、留在原处不删。
- 关联：`logger.ts:16` 的行格式 `${ts()} [${level}] [${scope}] ${msg}` 增加可选 `run_id` 段（如 `[run=<id>]`），使 `grep run_id` 能把一次操作的全部文本日志与那条结构化记录拼起来。
- 迁移原则：先并行（两套都写），验证一个迭代周期无遗漏后再考虑让面板/文档改读 run record；不一次性替换日志，避免丢失排查用的细节。

#### 2.5 样板项目与工作量

- **先做 auto-checkin 当样板**：它是唯一已有半结构化记录（`CheckinResult[]`）、四态 status、`durationMs`、失败截图的项目，新增 `schema_version` / `error_class` / `counters` 是增量而非从零；汇聚点单一（`runner.ts:64-98`）；且 B2（失败分类）本就是它的高优先级项，一次改动双收益。相比 augmentor（多端点、要选边界）与 llm-lab（最简单但运营价值最低），auto-checkin 是投入产出比最高的起点。
- **预计工作量（低风险、可增量）**：共享 schema 文档 + 校验器约 0.5 天；auto-checkin 样板（types.ts 扩字段 + store.ts 加 JSONL writer + runner.ts 写点 + 1–2 个测试）约 1 天；augmentor（run_record 模块 + 关键任务边界接入 + `/metrics` + 测试）约 2–3 天；llm-lab（train 两轨 + scaling_law sidecar）约 1 天。合计约 5 人天，可在不跑全量测试的前提下按项目分批验证。
- **验收口径**：每个项目至少一条端到端 run record 落盘且字段通过 schema 校验；文本日志与 run record 能以 `run_id` 关联；run record 中无任何密钥/真实主机/绝对路径（可由现有 secrets 守卫扩一条扫描规则验证）。

**一句话**：D1 的最小可行形态是「一份字段克制的 JSONL schema + 各项目在操作完成点追加一行 + 用 run_id 串起既有文本日志」，从 auto-checkin 起步，约 5 人天，先把「跑了多久、失败在哪、花了多少（token）」变成可机器读取的事实。
