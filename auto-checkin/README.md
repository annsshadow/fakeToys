# 公益站自动签到工具

给大模型公益站自动签到领奖，带本地 Web 统计面板。

当前接入两个站点：

| 站点 | 登录方式 | 领奖方式 | 反爬处理 |
| --- | --- | --- | --- |
| **AgentRouter** (`agentrouter.org`) | **GitHub 授权**（一次性手动） | 退出→重新登录触发 | 阿里云 WAF（余额从 localStorage 读，绕开拦截） |
| **星驰API** (`xingchiapi.com`) | **网页登录一次**（Linux.do 或邮箱+Turnstile） | `POST /api/v1/user/checkin`（网页 JWT） | 登录页 Cloudflare Turnstile；会话 `refresh_token` 自动轮换续期 |

> 两个站机制不同：AgentRouter 是 new-api/one-api 分支，星驰API 是 sub2api 面板（`/api/v1/*`，只认网页登录 JWT，不认 `sk-` 模型 API key）。
> 星驰的奖励/累计数据从签到接口读取；接口不返回账户余额，面板里余额一栏显示为空。

---

## 🔒 隐私与安全（重要）

- **账号密码不写入仓库**：两个站点都在弹出的浏览器窗口里由你本人登录，工具不接触、不保存密码；本地 `.env`（面板口令等）已被 `.gitignore` 排除，**绝不入库、绝不上传**。
- 登录会话（Cookie 与 localStorage 里的令牌）存在本地 `sessions/`，运行数据存在 `data/`，日志在 `logs/`，失败截图在 `screenshots/` —— **全部被 gitignore**。
- Web 面板默认**只监听 `127.0.0.1`（本机）**，不对局域网开放；如需远程访问请自行评估风险并设置 `PANEL_TOKEN`。
- 面板 API 不会返回任何账号密码。

> 提交前可用 `git status` 确认没有 `.env` / `config.json` / `data/` 等被跟踪。

---

## 快速开始

```bash
cd auto-checkin

# 1. 安装依赖
npm install

# 2. 安装 Playwright 的 Chromium 浏览器（首次必须）
npm run setup:browser

# 3. 为两个站点建立登录会话（各跑一次）
#    会弹出浏览器，请在【弹出的那个窗口】里完成登录
#    - agentrouter：用 GitHub 授权登录一次（含 2FA）
#    - xingchi：用 Linux.do 一键登录，或邮箱密码 + Turnstile 人机验证
npm run login -- agentrouter
npm run login -- xingchi

# 4.（可选）自定义运行配置
cp config.example.json config.json
# 编辑 config.json 改定时时间等。

# 5. 启动（常驻：Web 面板 + 每日定时签到）
npm start
```

## ⚠️ 关于网页登录（AgentRouter / 星驰API）

两个站的登录都过不了/不宜走脚本自动化（AgentRouter 用 GitHub 授权；星驰登录页有 Cloudflare Turnstile，脚本直接 `POST /auth/login` 会返回 `TURNSTILE_VERIFICATION_FAILED`）。方案是「一次性手动登录 + 会话复用」：

1. 跑 `npm run login -- <站点>`，工具打开一个浏览器窗口
2. **你在弹出的那个窗口里**完成登录：AgentRouter 走 GitHub 授权；星驰用 Linux.do 或邮箱密码（密码只在站点官方页面输入，工具不接触、不存储）
3. 登录态存进本地 `sessions/<站点>/`（已 gitignore），之后每天自动签到复用，无需再登录
4. 若会话过期（AgentRouter 的 GitHub 会话、星驰的 `refresh_token` 失效），日志会提示 `请运行：npm run login -- <站点>`，重跑一次即可
5. 星驰的 `refresh_token` 每次刷新都会轮换，适配器会把新令牌写回该会话的 localStorage，所以不要同时在别处用同一个会话反复刷新

> 登录检测会显示进度（每 15 秒一行）。**务必在工具弹出的窗口里登录**，不是你平时的浏览器——两者会话不通。

启动后打开面板：<http://127.0.0.1:8787>

---

## 运行模式

```bash
npm start                       # 常驻模式：启动面板 + 定时器（推荐）
npm run run-once                # 只跑一次全部站点后退出（供系统定时任务调用）
npm run run-site -- xingchi     # 只跑指定站点
npm run login -- agentrouter    # 为 AgentRouter 建立/刷新 GitHub 登录会话
npm run login -- xingchi        # 为星驰API 建立/刷新网页登录会话（含 Turnstile / Linux.do）
npm test                         # 运行回归测试
```

### AgentRouter 需要人工过人机验证

AgentRouter 把 `/api/user/self`（余额接口）单独挂在阿里云 WAF 后面，会返回**滑块验证**。这是人机验证，工具不做自动绕过——`npm run login` 会打开该接口地址并等待，你在窗口里手动拖一次滑块即可。

WAF 放行窗口只有十几秒，所以**登录和签到必须连着做**，否则放行会先过期：

```bash
npm run login -- agentrouter --checkin   # 登录 → 等你拖滑块 → 立即在同一浏览器里签到
```

不带 `--checkin` 时只建立会话。日常定时任务无法自己过滑块，AgentRouter 需要每天先跑一次上面这条命令。

面板上也可以点「立即全部签到」或每张卡片的「单独签到」手动触发。

Windows 计划任务应调用 `run-once.bat`。该脚本会先执行 `npm run setup:browser`，验证实际 headless 浏览器；只有明确发现 executable 缺失时才强制重装，再运行一次全部站点。包装层日志写入 `logs/task-wrapper.log`。浏览器安装/验证失败会写入 wrapper 日志并以非零退出；浏览器启动失败会按站点记录为失败，其他站点仍会继续。常驻面板使用独立 daemon 锁，实际签到、单站和手动登录共用 run 租约锁。

当前主机任务仍以 `Administrator` 的 InteractiveToken 运行；若要求“用户未登录也能执行”，需要另行改用服务账户/S4U 并重新注册任务，不能只靠批处理脚本解决。

---

## 配置说明（`config.json`）

```jsonc
{
  "schedule": {
    "cron": "0 9 * * *",          // 每天 9:00 触发，标准 cron 表达式
    "timezone": "Asia/Shanghai",
    "runOnStartup": true           // 启动时立即先跑一次
  },
  "browser": {
    "headless": true,              // 无头运行；调试选择器时可设 false 看浏览器
    "timeoutMs": 45000
  },
  "sites": {
    "agentrouter": { "enabled": true },
    "xingchi": { "enabled": true }
  }
}
```

面板地址/口令通过环境变量控制（写在 `.env`）：`PANEL_HOST`、`PANEL_PORT`、`PANEL_TOKEN`。

设置了 `PANEL_TOKEN` 后，`/api/` 接口与 `/screenshots/` 失败截图都需凭据（截图可能含账号信息）；面板 HTML/CSS/JS 本身不带头即可加载。凭据**只走 `X-Token` 请求头**：不接受 `?token=` 查询参数（查询串会进入代理/访问日志）；面板前端会在首次访问时把 URL 里的 `?token=` 转成 sessionStorage 并清理地址栏，token 仍可能短暂进入浏览器历史——远程暴露面板时建议直接配强随机 token。截图链接因此使用 `fetch + X-Token` 拉取并以 blob URL 在浮层展示，不使用带不了自定义头的新标签直接导航。

---

## 面板功能（2026 科技风）

玻璃拟态 + 极光背景 + Bento 网格，纯本地无外部依赖（图表为手绘 SVG）。

- **顶部指标 Bento**：今日已签/已配置、累计奖励、本周奖励、本月奖励、签到次数、成功率、平均耗时
- **奖励趋势折线图**：近 7/30/90 天每日领取奖励，各站分色 + 总额高亮，鼠标悬浮看每日明细
- **站点卡片（全字段）**：今日状态徽标、今日奖励、当前余额、累计领取、本周/本月、连续签到天数（+历史最长）、最近耗时（+均值）、成功率进度条、失败截图链接、最近说明
- **运行记录表**：最近 80 条，含时间/站点/状态/奖励/余额/耗时/说明
- 顶栏实时状态灯（运行中/下次定时时间）；自动每 15 秒刷新；支持手动触发单站或全部

---

## 关于站点适配（可能需要校准）

AgentRouter 是 new-api/one-api 分支，共享 `/api/user/login`、`/api/user/self`、`/api/user/logout` 等接口；星驰API 是 sub2api 面板，签到走 `/api/v1/user/checkin`（GET 查状态、POST 领取），鉴权只认网页登录 JWT。两个适配器都在 `src/sites/` 下。

星驰每天按北京时间 0 点重置，适配器流程：读会话里的 `refresh_token` → `POST /api/v1/auth/refresh` 换新令牌并写回 → `GET /api/v1/user/checkin` 看 `claimed_today` → 未签则 `POST /api/v1/user/checkin` → 复查直到 `claimed_today=true` 才算成功（POST 返回 200 不等于落账）。

如果某站首次运行拿不到奖励：

1. 把 `config.json` 里 `browser.headless` 设为 `false`，`npm start` 观察浏览器实际行为；
2. 失败时看 `screenshots/` 里的截图和 `logs/` 里的日志；
3. 对应站点的触发逻辑在 `src/sites/<站点>.ts`，选择器和接口路径都在里面，按实际情况微调即可。

这部分是唯一可能需要你根据真实登录后页面微调的地方——框架、面板、统计、定时都是通用且已验证可跑的。

---

## 目录结构

```
auto-checkin/
├─ src/
│  ├─ index.ts          # 入口：解析参数，常驻/一次性/单站模式
│  ├─ config.ts         # 加载 .env 与 config.json
│  ├─ runner.ts         # 编排：逐站登录→领奖→读余额→落库
│  ├─ run-status.ts     # 一次性入口的失败退出码判定
│  ├─ verify-browser.ts # 计划任务启动前的浏览器可执行性验证
│  ├─ scheduler.ts      # node-cron 定时
│  ├─ server.ts         # Express 面板 API
│  ├─ store.ts          # 记录持久化 + 统计计算
│  ├─ browser.ts        # Playwright 持久化会话管理
│  ├─ lock.ts           # daemon 锁 + run 租约锁
│  ├─ logger.ts         # 控制台 + 按天落盘日志
│  ├─ login.ts          # 网页手动登录入口
│  ├─ sites/
│  │  ├─ newapi-client.ts  # new-api 通用客户端（AgentRouter 依赖）
│  │  ├─ agentrouter.ts / xingchi.ts
│  │  └─ index.ts          # 适配器注册表
│  └─ public/           # 面板前端（纯静态 HTML/CSS/JS）
├─ test/                # Node 内置测试：退出码与导航竞态
├─ run-once.bat         # Windows 计划任务入口（自动修复浏览器）
├─ .env.example         # 环境变量模板（面板配置；两个站点均无需账号密码）
├─ config.example.json  # 配置模板（复制为 config.json）
└─ .gitignore           # 已排除所有密钥/会话/数据
```
