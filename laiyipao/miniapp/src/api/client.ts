// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * H5 端 API 客户端。
 *
 * 目标平台是 H5（小程序端已于 2026-11-14 移除）。
 * 直接用 uni.request，不引入额外 HTTP 库。
 */

/**
 * 解析后端地址。
 *
 * ⚠️ 它曾经是**写死的字面量** `'http://127.0.0.1:8080/api/v1'` ——
 * 也就是说打出来的包只能连用户自己设备的回环地址，生产环境根本不可用，
 * 而「唯一的修法」是回去改这个源码常量。
 *
 * 那条修改路径上没有任何东西阻止人把 `http://` 换成真实域名保留下来，
 * 于是最自然的修补就是「照抄，只把地址换掉」——
 * 而那会让 `access_token` / `refresh_token`（有效期默认 30 天）
 * **以明文过网**。H5 端没有任何东西挡着明文过网，所以地址一律从环境变量取。
 *
 * 所以这里做两件事，缺一不可：
 *  1. 从环境变量取地址（与 admin 的 `VITE_API_BASE` 同一套机制）；
 *  2. **非回环主机必须以 https:// 开头，否则启动即抛**。
 *
 * 判据为什么是「回环」而不是「localhost」字面量：
 * 回环地址（127.0.0.1 / localhost / ::1）在真机上指向手机自己，
 * 抓包也只能看到本机流量，明文无所谓。
 * 而**局域网 IP**（192.168.x.x / 10.x.x.x）虽然用于真机调试，
 * 它同样是明文 —— 但它是开发场景，且微信开发者工具本身就在
 * 「不校验合法域名」模式下运行，硬拦会挡住正常开发。
 * 因此对局域网 IP 只警告不抛，对**公网域名**才硬拦。
 */
function resolveBaseURL(): string {
  const configured =
    (typeof import.meta !== 'undefined' &&
      (import.meta as { env?: Record<string, string | undefined> }).env?.VITE_API_BASE) ||
    ''
  const raw = (configured || 'http://127.0.0.1:8080/api/v1').trim()

  const isLoopback = /^http:\/\/(127\.0\.0\.1|localhost|\[::1\])(:|\/|$)/i.test(raw)
  const isPrivateLAN = /^http:\/\/(192\.168\.|10\.|172\.(1[6-9]|2\d|3[01])\.)/i.test(raw)
  const isPlainHTTP = /^http:\/\//i.test(raw)

  if (isPlainHTTP && !isLoopback) {
    if (isPrivateLAN) {
      // 开发场景：真机连本机局域网。只警告。
      console.warn(
        '[api] 后端地址走明文 HTTP 的局域网地址：' +
          '真机调试可用，但令牌会明文过网，仅限开发环境。',
      )
    } else {
      // 公网域名 + 明文 = 长期有效的令牌裸奔。硬拦。
      throw new Error(
        `api: 生产后端地址必须是 HTTPS（当前 ${raw}）。` +
          '请设置 VITE_API_BASE=https://your.domain/api/v1。',
      )
    }
  }
  return raw.replace(/\/+$/, '')
}

const BASE_URL = resolveBaseURL()

/**
 * 当前启用赛季的静态信息（t369），来自 `/config` 的 `season` 字段。
 *
 * ⚠️ 字段名与服务端 `service.SeasonInfo` 的 json tag 逐字一致（snake_case）。
 * `StartsOn`/`EndsOn` 是 Asia/Shanghai 业务日的 `YYYY-MM-DD`，
 * 窗口是 `[starts_on 00:00, ends_on+1 00:00)`。**剩余时间不下发**——
 * 服务端把它排除在版本哈希之外，客户端用 ServerTime 自己算。
 *
 * `/config` 里该字段是 `omitempty`：双闸（应用开关 + 该行 enabled）任一关
 * 或没有启用赛季行时，字段**整个省略**，`season` 取值为 `undefined`。
 */
export interface SeasonInfo {
  code: string
  name: string
  starts_on: string
  ends_on: string
  enabled: boolean
}

/** GameConfig 与服务端 /api/v1/config 的响应结构对应。 */
export interface GameConfig {
  /**
   * 配置**内容哈希**（服务端 SHA-256 前 16 位十六进制）。
   *
   * 语义：只在这一包内容**真的变了**时才变。
   * 客户端据此判断本地持久化副本还能不能用。
   *
   * ⚠️ 它曾经是 `time.Now() % 100000`（每秒都变），于是「版本没变就不用刷新」
   * 这个判断从来没被实现过。现在两端都按它做真判断。
   */
  version: string
  /**
   * 本环境是否要求账号登录（服务端 `PLAYER_LOGIN_REQUIRED`）。
   *
   * ⚠️ 它**不在**内容哈希里，所以本地缓存的配置副本可能带着旧值。
   * 因此它只用来「提前显示登录页」，权威判据是服务端对
   * `/auth/guest` 的 403（code=login_required）—— 那条永远是对的。
   */
  require_login?: boolean
  levels: import('@/game/types').LevelSummary[]
  enemies: import('@/game/types').EnemyDef[]
  skills: import('@/game/types').SkillDef[]
  composite_skills: import('@/game/types').SkillDef[]
  // ⚠️ 以下三组的字段名必须与 Go 侧 json tag 逐字一致（snake_case）。
  // 曾经这里写成 PascalCase（Output/A/B/Key/Name/StartLevel...），
  // 而服务端一直下发 snake_case —— 声明与实际不符，且**不报任何错**，
  // 访问结果全是 undefined。chapter 那组已经被 stage.vue 消费：
  // 读 ch.Name 显示空白、读 ch.ID 让点击与高亮彻底失效。
  recipes: Array<{ output: number; a: number; b: number; out_tier: number }>
  equipment: Array<Record<string, unknown>>
  gems: Array<Record<string, unknown>>
  gem_qualities: Array<{ name: string; affix_count: number; mult: number }>
  skins: Array<Record<string, unknown>>
  mastery_families: import('@/game/types').MasteryFamily[]
  /**
   * 反应表（服务端权威）。
   *
   * 2026-10-21（P4-2）：字段补齐到服务端 `domain.ReactionSpec` 的全量 ——
   * 此前少 `descr` / `spread_stacks` / `armor_shred_permille` / `knockback`，
   * 而图鉴页要展示的就是这些（少一个字段就是少一条机制说明）。
   */
  reactions: Array<{
    key: string
    name: string
    base_coef: number
    attack_weight_pct: number
    status_duration_ms: number
    aoe_radius: number
    spread_stacks: number
    dispel_shield: boolean
    amplify_pct: number
    armor_shred_permille: number
    knockback: number
    descr: string
  }>
  chapters: Array<{
    id: number
    name: string
    start_level: number
    end_level: number
    terrain_kind: string
    boss_enemy_id: number
  }>
  /**
   * 掉落表（2026-10-21 P4-6）。
   *
   * 此前只在服务端，客户端不知道「通关返还 5 点体力」——
   * 于是选关页显示「体力消耗 6」，而实际净消耗是 1。
   * 玩家看到的数与实际付出的数不是一回事。
   */
  drop_rates: {
    coin_base: number
    coin_per_star: number
    coin_per_kill: number
    reaction_bonus: number
    keys_on_three_star: number
    energy_on_win: number
  }
  rating_weights: {
    element_coverage: number
    reaction_coverage: number
    mastery_done: number
    equipment_synergy: number
    mechanic_depth: number
  }
  /**
   * score_rules 是分数规则，**必须由服务端下发**。
   *
   * ⚠️ 客户端不得自己写死 500/5000/100 或星级比例：
   * `star_targets` 是服务端用这份规则算出来的，
   * 客户端用自己的一份就可能与门槛算法漂移，
   * 而两端各自都"自洽"，没有任何行为测试会发现。
   * 转成 ScoreRules 用 `scoreRulesFromServer()`。
   */
  score_rules: {
    per_damage_unit: number
    on_kill_normal: number
    on_kill_boss: number
    star_target_ratio: number[]
    score_full_at_sec: number
  }
  /**
   * skill_rules 是**技能升级规则**（等级上限 / 每级伤害系数 / 费用基数）。
   *
   * 唯一定义在 Go 侧 `domain.DefaultSkillRules()`，本字段是它的下发副本。
   * 客户端的 `DEFAULT_SKILL_RULES` 只是离线兜底，
   * 由 `skill.test.ts` 的 TestSkillRulesMatchServerContract 断言不漂移。
   *
   * 转换见 SkillRules 的 `skillRulesFromServer()`。
   */
  skill_rules: {
    max_level: number
    coef_permille: number
    base_cost: number
  }
  /**
   * 当前启用赛季（t369）。双闸关/无启用赛季时服务端省略此字段，
   * 玩家端据此整块不渲染赛季 UI —— 老用户无感。
   */
  season?: SeasonInfo
  server_time: string
}

/** 本地存储的键。微信小程序与 H5 都用 uni.getStorageSync 抽象。 */
const TOKEN_KEY = 'lyp_token'
const REFRESH_KEY = 'lyp_refresh'
/** access token 的过期时刻（RFC3339 原文）。第 150 轮新增。 */
const TOKEN_EXP_KEY = 'lyp_token_exp'
const GUEST_KEY = 'lyp_guest'
/**
 * 账号口令登录后缓存的「身份摘要」。
 *
 * # 为什么需要它
 *
 * 游客通道每次冷启动都能重新问服务端要昵称（`/auth/guest` 会回 user 对象），
 * 而口令登录**不会**再调 `/auth/guest` —— 冷启动走的是「拿本地令牌直接用」。
 * 于是昵称只能从上次登录时存下来的这份摘要里取。
 *
 * 只存昵称与游客标记，**不存口令**。
 */
const PROFILE_KEY = 'lyp_profile'
/** 上次登录用的用户名（只为了下次少打一遍，不是凭证）。 */
const LAST_USER_KEY = 'lyp_last_user'

export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly code: string,
    message: string,
    /** 服务端 Retry-After 头解析出的秒数；无头/非法值均为 undefined。错误码与文案判定不受影响。 */
    readonly retryAfterSec?: number,
  ) {
    super(message)
    this.name = 'ApiError'
  }
}

/**
 * 解析 HTTP `Retry-After` 头为「还需等待多少秒」（t508）。
 *
 * 两种合法形态（RFC 9110 §10.2.3）：
 *  - delay-seconds：非负整数秒，如 `60`；
 *  - HTTP-date：绝对时间，折算成与当前时刻的差值（向上取整，至少 0）。
 *
 * 键大小写两路都试 —— uni-app 在 H5 与小程序两端对 header 键的处理不一致
 * （与 headerTimeMs 同理）。非法 / 缺失 / 非有限值一律返回 undefined，
 * 让调用方（battle 层）回退到默认等待，不在这里硬编码策略。
 */
function parseRetryAfter(headers: Record<string, unknown>, nowMs = Date.now()): number | undefined {
  const raw = headers['Retry-After'] ?? headers['retry-after']
  if (typeof raw !== 'string') return undefined
  const v = raw.trim()
  if (!v) return undefined
  // delay-seconds：纯数字（整数或小数都接受，最后统一向上取整）
  if (/^\d+(?:\.\d+)?$/.test(v)) {
    const n = Number(v)
    return Number.isFinite(n) ? Math.max(0, Math.ceil(n)) : undefined
  }
  // HTTP-date
  const t = Date.parse(v)
  if (!Number.isFinite(t)) return undefined
  return Math.max(0, Math.ceil((t - nowMs) / 1000))
}

/**
 * 鉴权失败（令牌彻底失效）的订阅回调。
 *
 * # 为什么需要这条通道
 *
 * 服务端令牌失效（重启轮换密钥 / refresh token 过期 / 账号被停用）时，
 * `/me`、`/wallet` 这些取数请求会拿到 401。`request` 内部已经 `clearTokens()`
 * 并拒绝为 `ApiError(401,'unauthorized')`，但调用方（如 store 的 refreshProfile）
 * 过去只是 `console.warn` 静默吞掉 —— 于是页面停在「已登录但零数据」的
 * 最困惑形态，既不跳登录页也不提示重登。
 *
 * 让 api 层在「确认无法恢复」时主动发一次信号，store 层集中订阅跳登录页。
 * 一处识别、一处响应，不必给 28 个页面的每个取数调用都套 try/catch。
 *
 * 这里刻意用模块级订阅而不是让 api 反向 import store：
 * 令牌存取是 api 层的事（见 setTokenInternal 注释），api 不该知道 store 的存在。
 */
type AuthFailureHandler = () => void
const authFailureHandlers = new Set<AuthFailureHandler>()

/** 订阅鉴权失败信号，返回取消订阅函数。 */
export function onAuthFailure(handler: AuthFailureHandler): () => void {
  authFailureHandlers.add(handler)
  return () => authFailureHandlers.delete(handler)
}

/**
 * 通知所有订阅者「令牌已彻底失效，需要重新登录」。
 *
 * 只在刷新也救不回来时调用一次。用快照遍历，允许回调里取消订阅。
 */
function notifyAuthFailure(): void {
  for (const handler of [...authFailureHandlers]) handler()
}

function get(key: string, def = ''): string {
  try {
    const v = uni.getStorageSync(key)
    return typeof v === 'string' ? v : def
  } catch {
    return def
  }
}

function set(key: string, value: string): void {
  try {
    uni.setStorageSync(key, value)
  } catch {
    /* 存储不可用时退化为内存态（本次会话有效） */
  }
}

function del(key: string): void {
  try {
    uni.removeStorageSync(key)
  } catch {
    /* 同上 */
  }
}

export function getToken(): string {
  return get(TOKEN_KEY)
}
export function getGuestToken(): string {
  return get(GUEST_KEY)
}
export function setGuestToken(t: string): void {
  set(GUEST_KEY, t)
}

/**
 * 写入登录后拿到的令牌对。
 *
 * 放在 api 层而不是 store 里，是为了避免 store 反向依赖 api 的内部状态 ——
 * 令牌存取是 api 层的事，store 只调 login() 并读结果。
 *
 * `expiresAt` 是 `TokenPair.expires_at`（RFC3339）。此前它下发到了客户端
 * 却**从未被读过**：令牌到期只能等服务端回 401 才发现，
 * 于是每次「息屏很久后回来看一眼」都必然浪费一次往返（请求 → 401 → 刷新 → 重发）。
 * 记下过期时刻就能在**发请求之前**先换好，省掉那一跳。
 */
export function setTokenInternal(access: string, refresh: string, expiresAt = ''): void {
  set(TOKEN_KEY, access)
  set(REFRESH_KEY, refresh)
  if (expiresAt) set(TOKEN_EXP_KEY, expiresAt)
  else del(TOKEN_EXP_KEY)
}

export function clearTokens(): void {
  del(TOKEN_KEY)
  del(REFRESH_KEY)
  del(TOKEN_EXP_KEY)
}

/**
 * 登出：吊销服务端该账号的全部 refresh token、轮换游客凭证，再清本地令牌。
 *
 * # 为什么「登出」必须调服务端，不能只清本地
 *
 * 本地 `clearTokens()` 只是让**这台设备**不再用它。
 * 而 refresh token 的有效期是 30 天（服务端 `REFRESH_TTL`）、
 * `guest_token` 更是**永久有效** —— 在这期间它们**仍然是有效凭证**。
 * 手机丢了 / 令牌被读走之后，玩家在设置里点「退出登录」，
 * 攻击者手里的那份照样能换出新会话。
 *
 * # ⚠️ `guest_token` 的顺序是本函数里最容易写错的一处
 *
 * 服务端登出会**轮换** `guest_token`（旧的那枚立即作废）。
 * 所以必须把响应里的新 token **存下来** ——
 *
 * 不存 → 下一次冷启动带着已作废的旧 token 调 GuestLogin
 *      → 匹配不到任何账号 → 服务端建出一个**新号**
 *      → 玩家的金币、关卡进度、专精全部「凭空消失」
 *
 * 那比「凭证没轮换」更糟：凭证问题静默，丢进度会被立刻发现并当成
 * 一个无法解释的 bug。所以这里 `setGuestToken` 在 `clearTokens` **之前**，
 * 且失败路径（网络不通）也要处理 —— 见下面那条注释。
 */
export async function logout(): Promise<{ serverNotified: boolean }> {
  try {
    const res = await request<{ revoked: number; guest_token: string }>('/me/logout', {
      method: 'POST',
    })
    // ⚠️ 先存新凭证再清令牌：clearTokens 只删 access/refresh 两枚，
    //   顺序理论上无关，但写成「先写后清」让「凭证一定被更新过」
    //   成为一个可以从代码上直接看出的性质，而不是依赖两条语句互不干扰。
    //
    //   ⚠️ 为什么必须判空：服务端若在轮换前就返回（不该发生，但空串兜底），
    //   setGuestToken('') 会**清掉**本地凭证 → 下次冷启动变成新号。
    //   「什么都不存」是安全的一侧：它退回到「这次登出没生效」，
    //   而不是「进度丢了」。
    if (res?.guest_token) setGuestToken(res.guest_token)
    clearTokens()
    return { serverNotified: true }
  } catch {
    // 网络不通：服务端那两份没吊销。
    // 但用户的意图是「我现在不信任这台设备」，此时把有效 access token
    // 留在 localStorage 是违背意图的 —— 所以本地照清。
    //
    // ⚠️ 这里**不**动 guest_token：服务端没轮换它，本地那份仍然有效，
    //   清掉反而会让玩家丢进度（见上面的顺序注释）。
    clearTokens()
    return { serverNotified: false }
  }
}

interface RequestOptions {
  method?: 'GET' | 'POST' | 'PUT' | 'DELETE'
  body?: unknown
  auth?: boolean
  /**
   * 幂等键（服务端 `Idempotency-Key` 可选契约，R135）。
   *
   * 由**一次用户动作**生成，并在该动作的全部自动重试里原样复用：
   * 401 刷新后重发时若重新生成，服务端会把重试当成第二笔购买。
   * 用户真点两次 → 两次 `buyItem` 调用 → 两个不同的 key → 两笔成交。
   */
  idempotencyKey?: string
}

/**
 * 生成幂等键。
 *
 * 服务端白名单是 8~128 位 `[A-Za-z0-9_-.:]`（service.IdemKeyPattern），
 * 超限或含非法字符会直接 400 —— 所以这里不引入任何额外分隔符。
 *
 * 优先 `crypto.randomUUID()`（H5 / 新版小程序内核）；没有时退化为
 * 时间戳 + 两段 base36 随机，字符集仍落在白名单内。
 */
function newIdempotencyKey(prefix: string): string {
  const c = (globalThis as { crypto?: { randomUUID?: () => string } }).crypto
  if (c && typeof c.randomUUID === 'function') return `${prefix}-${c.randomUUID()}`
  const rnd = () => Math.random().toString(36).slice(2, 10).padEnd(8, '0')
  return `${prefix}-${Date.now().toString(36)}-${rnd()}${rnd()}`
}

/**
 * 同一意图在「结果未知」的失败后保留幂等键。
 *
 * 断网/超时（status 0）与 5xx 时请求可能已经在服务端生效，只是响应丢了；
 * 用户再点一次若换新键，服务端会当成第二笔成交（购买/洗练/升级/熔炼重复扣资产）。
 * 所以按意图（商品/宝石/技能/材料对）记住本次的键：
 *   - 成功或 4xx（服务端明确拒绝、未生效）→ 丢弃，下次点击是新意图；
 *   - status 0 / 5xx → 保留，重试命中服务端重放而不是第二笔。
 * 401 刷新后的自动重发在 request() 内部已复用首请求键，与这里互补。
 */
const pendingWriteKeys = new Map<string, string>()

function idempotentWrite<T>(intent: string, prefix: string, run: (key: string) => Promise<T>): Promise<T> {
  const key = pendingWriteKeys.get(intent) ?? newIdempotencyKey(prefix)
  pendingWriteKeys.set(intent, key)
  return run(key).then(
    (r) => {
      pendingWriteKeys.delete(intent)
      return r
    },
    (e: { status?: number }) => {
      const status = e?.status ?? 0
      if (status >= 400 && status < 500) pendingWriteKeys.delete(intent)
      throw e
    },
  )
}

/** 统一错误响应体，与服务端 httpapi.APIError 对应。 */
interface ApiPayload {
  error?: { code: string; message: string }
  [k: string]: unknown
}

/**
 * 发起请求。
 *
 * 401 时自动用 refresh token 换新 access token 并重试一次；
 * 刷新也失败则清除令牌，让上层重新登录（而不是无限重试）。
 *
 * 第 150 轮：发请求**之前**先看 `TokenPair.expires_at`，
 * 已知快过期就先换新（`ensureFreshToken`），省掉一次必然 401 的往返。
 */
export function request<T>(path: string, opts: RequestOptions = {}): Promise<T> {
  const method = opts.method ?? 'GET'
  const auth = opts.auth !== false
  return ensureFreshToken(auth).then(
    () =>
      new Promise<T>((resolve, reject) => {
        const header: Record<string, string> = { 'Content-Type': 'application/json' }
        if (auth) {
          const t = getToken()
          if (t) header.Authorization = `Bearer ${t}`
        }
        if (opts.idempotencyKey) header['Idempotency-Key'] = opts.idempotencyKey
        uni.request({
          url: `${BASE_URL}${path}`,
          method,
          data: opts.body as Record<string, unknown> | undefined,
          header,
          timeout: 20000,
          success: async (res) => {
            const status = res.statusCode
            // uni.request 的 data 类型被声明为 string | AnyObject | ArrayBuffer，
            // 直接访问 .error 会报类型错误。统一收敛成结构化响应。
            const data = (res.data ?? {}) as ApiPayload
            if (status >= 200 && status < 300) {
              resolve(data as T)
              return
            }
            // 401：尝试刷新一次
            if (status === 401 && auth) {
              try {
                await refreshAccessToken()
                // 重试
                const retryHeader: Record<string, string> = { 'Content-Type': 'application/json' }
                const t = getToken()
                if (t) retryHeader.Authorization = `Bearer ${t}`
                // ⚠️ 重试必须复用**首请求**的幂等键：重新生成等于一次新购买，
                // 服务端会照常扣第二次钱 —— 而这正是本轮要堵的缺陷。
                if (opts.idempotencyKey) retryHeader['Idempotency-Key'] = opts.idempotencyKey
                uni.request({
                  url: `${BASE_URL}${path}`,
                  method,
                  data: opts.body as Record<string, unknown> | undefined,
                  header: retryHeader,
                  timeout: 20000,
                  success: (r2) => {
                    const d2 = (r2.data ?? {}) as ApiPayload
                    if (r2.statusCode >= 200 && r2.statusCode < 300) {
                      resolve(d2 as T)
                    } else {
                      reject(
                        new ApiError(
                          r2.statusCode,
                          d2.error?.code ?? 'http_error',
                          d2.error?.message ?? `HTTP ${r2.statusCode}`,
                        ),
                      )
                    }
                  },
                  fail: (e) => reject(new ApiError(0, 'network_error', `无法连接服务器：${e.errMsg}`)),
                })
                return
              } catch {
                // 刷新也失败 = 令牌彻底失效，本机已无可用凭证。
                // 清令牌 + 发信号，让 store 层统一跳登录页。
                // （并发 N 个 401 会各发一次，但 store 的 handler 是幂等的，
                //   gotoLoginPage 自带「已在登录页」防重，不会连跳。）
                clearTokens()
                notifyAuthFailure()
                reject(new ApiError(401, 'unauthorized', '登录已过期，请重新进入'))
                return
              }
            }
            reject(
              new ApiError(
                status,
                data.error?.code ?? 'http_error',
                data.error?.message ?? `请求失败 HTTP ${status}`,
                parseRetryAfter((res.header ?? {}) as Record<string, unknown>),
              ),
            )
          },
          fail: (e) => reject(new ApiError(0, 'network_error', `无法连接服务器：${e.errMsg}`)),
        })
      }),
  )
}

/** 提前多少毫秒认为「快过期了」。留出网络往返 + 服务端时钟偏差的余量。 */
const TOKEN_EXPIRY_SKEW_MS = 30_000

/**
 * 令牌是否已知「马上要过期」。
 *
 * ⚠️ 用的是**本地时钟**（`Date.now`），不是服务端校准过的时钟 ——
 * api 层不该反向依赖 store 的 `estimateServerNowMs`。
 * 设备时钟错了会怎样？两个方向都安全：
 *
 *   - 钟走快了 → 误判为「快过期」→ 多刷一次。浪费一次 refresh，不影响正确性。
 *   - 钟走慢了 → 误判为「还早」→ 不主动刷 → 退回原来的 401 兜底路径。
 *
 * 所以这里刻意**不做**时钟校正 —— 那会让一个纯优化引入「钟错导致拒绝登录」的新风险。
 */
function tokenExpiringSoon(): boolean {
  const raw = get(TOKEN_EXP_KEY)
  if (!raw) return false // 不知道过期时刻（旧版本登录/被清过）→ 保持旧行为
  const at = Date.parse(raw)
  if (Number.isNaN(at)) return false // 解析不了也不猜，照旧走 401 兜底
  return at - Date.now() <= TOKEN_EXPIRY_SKEW_MS
}

/**
 * 发请求前的主动续期。
 *
 * 失败**不阻断**：清掉令牌后继续发，下面照常收到 401 并走既有兜底。
 * 这里抢跑只是为了省一次往返，不该把错误处理的责任从原路径搬过来。
 */
function ensureFreshToken(auth: boolean): Promise<void> {
  if (!auth) return Promise.resolve()
  if (!tokenExpiringSoon()) return Promise.resolve()
  return refreshAccessToken().catch(() => clearTokens())
}

/**
 * 正在进行中的刷新 Promise。
 *
 * ⚠️ 单飞（single-flight）是必需的，不是优化。服务端轮换 refresh token
 * 是原子的（条件 UPDATE + RETURNING），所以 N 个并发刷新里
 * **恰好 1 次成功、N-1 次 401**。若每个 401 handler 各自处理：
 * 成功的写入新令牌 → 随后 N-1 个失败分支执行 clearTokens()
 * → 把刚写入的新令牌一起删掉 → 用户被静默登出。
 *
 * 实际触发场景不需要攻击者：access token 2 小时过期后回到小程序，
 * 某页面并发拉 wallet + me + tasks + mastery 四个接口就是 4 个 401。
 * 所以这是**必然复现**的可用性缺陷。
 */
let refreshInflight: Promise<void> | null = null

function refreshAccessToken(): Promise<void> {
  if (refreshInflight) return refreshInflight
  refreshInflight = doRefresh().finally(() => {
    refreshInflight = null
  })
  return refreshInflight
}

function doRefresh(): Promise<void> {
  const refresh = get(REFRESH_KEY)
  if (!refresh) return Promise.reject(new Error('无 refresh token'))
  return new Promise((resolve, reject) => {
    uni.request({
      url: `${BASE_URL}/auth/refresh`,
      method: 'POST',
      data: { refresh_token: refresh },
      header: { 'Content-Type': 'application/json' },
      timeout: 20000,
      success: (res) => {
        if (res.statusCode >= 200 && res.statusCode < 300) {
          // /auth/refresh 与登录共用 service.TokenPair，响应里带回的是
          // **本次新签发 access token** 的 expires_at。必须一起落盘，
          // 否则旧的（快到期的）expiry 留着 → tokenExpiringSoon() 每次都判
          // 「快过期」→ 每请求刷一次，撞上 /auth/refresh 的限流。
          const d = res.data as { access_token: string; refresh_token: string; expires_at?: string }
          setTokenInternal(d.access_token, d.refresh_token, d.expires_at)
          resolve()
        } else {
          reject(new Error('刷新失败'))
        }
      },
      fail: () => reject(new Error('刷新请求失败')),
    })
  })
}

// ---- 接口封装 ----

export interface TokenPair {
  access_token: string
  refresh_token: string
  expires_at: string
  user: { id: number; nickname: string; avatar_url: string; is_guest: boolean; status: number }
  /**
   * 游客登录会带回当前生效的游客凭证（R38）。
   *
   * 服务端在登出时轮换这枚凭证，而轮换结果只能通过响应下发；
   * 首次登录时它也由服务端生成。客户端**每次都保存**，
   * 否则「登出响应丢失 / 首次登录后清缓存」都会让下一次冷启动
   * 带着已作废或不存在的凭证建出一个空号（进度凭空消失）。
   */
  guest_token?: string
}

/**
 * 游客登录。首次进入时自动建立账号。
 *
 * R38：响应里的 `guest_token` 必须落盘 —— 它是服务端的当前真值，
 * 覆盖本地可能已失效的旧凭证。判空是安全的一侧：服务端没回时
 * 保留本地那份（退回「这次没更新」），而不是写空串把凭证清掉。
 */
export function guestLogin(nickname = ''): Promise<TokenPair> {
  return request<TokenPair>('/auth/guest', {
    method: 'POST',
    auth: false,
    body: { guest_token: getGuestToken(), nickname },
  }).then((tp) => {
    if (tp?.guest_token) setGuestToken(tp.guest_token)
    return tp
  })
}

/**
 * 账号口令登录（`POST /auth/login`）。
 *
 * 与游客登录拿到的是**同一种令牌**（kind=user），权限面完全一样 ——
 * 差别只在「用哪一把钥匙进门」：游客用设备凭证，账号用用户名口令。
 *
 * 用途：测试环境要求全体测试者用**同一个账号** ——
 * 否则每个浏览器/设备一个游客号，测试数据（金币、关卡进度、专精）
 * 就散在无数个 `users` 行里，互不相通。
 */
export function login(username: string, password: string): Promise<TokenPair> {
  return request<TokenPair>('/auth/login', {
    method: 'POST',
    auth: false,
    body: { username, password },
  })
}

/**
 * 修改当前账号口令（`POST /me/password`）。
 *
 * 服务端会先验证原口令，再更新哈希，并在**同一事务**里吊销该账号
 * 全部 refresh token —— 改密成功后，其它设备上的旧会话将无法续期，
 * 需要重新登录。返回的 `revoked` 就是被吊销的会话数。
 */
export function changePassword(oldPassword: string, newPassword: string): Promise<{ revoked: number }> {
  return request<{ revoked: number }>('/me/password', {
    method: 'POST',
    body: { old_password: oldPassword, new_password: newPassword },
  })
}

/**
 * 游客账号转正（`POST /me/upgrade`）。
 *
 * 游客号的数据只靠本地 localStorage 里的 guest_token 保护 —— 清缓存 /
 * 换设备就永久丢失。设置用户名 + 密码后，可以在任何设备登录回同一个号。
 * 服务端会保留 guest_token（老客户端冷启动仍能找回同一账号）。
 */
export function upgradeAccount(username: string, password: string): Promise<{ ok: boolean }> {
  return request<{ ok: boolean }>('/me/upgrade', {
    method: 'POST',
    body: { username, password },
  })
}

/**
 * 修改玩家昵称（`PUT /me/nickname`）。
 *
 * 昵称会显示在排行榜、战报与防线列表里。上限 64 个字符。
 */
export function updateNickname(nickname: string): Promise<{ ok: boolean }> {
  return request<{ ok: boolean }>('/me/nickname', {
    method: 'PUT',
    body: { nickname },
  })
}

/** 本地是否有一枚「看起来还能用」的 access token。 */
export function hasUsableToken(): boolean {
  const t = get(TOKEN_KEY)
  if (!t) return false
  // 已知过期时刻且已经过了 → 不可用。
  // 不知道过期时刻（旧版本登录）→ 照旧当成可用，由 401 兜底路径处理。
  const raw = get(TOKEN_EXP_KEY)
  if (!raw) return true
  const at = Date.parse(raw)
  if (Number.isNaN(at)) return true
  return at > Date.now()
}

/** 账号身份摘要（昵称 + 是否游客）。 */
export interface StoredProfile {
  nickname: string
  isGuest: boolean
}

export function saveProfile(p: StoredProfile): void {
  set(PROFILE_KEY, JSON.stringify(p))
}

export function loadProfile(): StoredProfile | null {
  const raw = get(PROFILE_KEY)
  if (!raw) return null
  try {
    const parsed = JSON.parse(raw) as Partial<StoredProfile> | null
    if (!parsed || typeof parsed.nickname !== 'string') return null
    return { nickname: parsed.nickname, isGuest: parsed.isGuest === true }
  } catch {
    return null
  }
}

/** 记下上次用的用户名（只是省一次输入，不构成凭证）。 */
export function saveLastUsername(u: string): void {
  set(LAST_USER_KEY, u)
}

export function loadLastUsername(): string {
  return get(LAST_USER_KEY)
}

export function fetchWallet() {
  // tokens 是道具余额（mastery_reset / revive_token / gem_wash_token）。
  // 消费端用它判断「重铸按钮该不该亮」。
  return request<{
    coin: number
    gem: number
    energy: number
    keys: number
    tokens: Record<string, number>
  }>('/wallet')
}

/**
 * 带条件请求的配置拉取。
 *
 * ## 为什么不用通用的 `request()`
 *
 * 这里要处理 **304 Not Modified**：通用包装把一切非 2xx 都当失败，
 * 而 304 在本场景里是**成功**（「你已经是最新的了」）。
 *
 * ## 这个端点的存在意义
 *
 * `version` 是内容哈希，客户端把它存在本地。带上它去问服务端：
 * 内容没变 → 服务端只回一个 304（**零字节载荷**），
 * 内容变了 → 正常 200 带全量。
 *
 * 省下的是每次冷启动的 24KB gzip 传输，加上客户端 168KB 的 JSON 解析。
 *
 * ## 304 时 `server_time` 从哪来
 *
 * 304 没有响应体，但客户端仍要校准本地时钟（`estimateServerNowMs`）。
 * 用 HTTP 标准 `Date` 响应头 —— 它每一跳都会刷新，且粒度 1 秒，
 * 对「护盾还剩几小时」这种判断完全够。
 *
 * ⚠️ 不能「304 就不校准」：那会让时钟偏移随着缓存存在时间一起漂移，
 * 而症状是**过期的护盾显示为生效中**（或反过来），
 * 且只在长时间未更新配置的老玩家身上复现。
 */
export type ConfigFetchResult =
  | { status: 'modified'; config: GameConfig; serverTimeMs: number }
  | { status: 'unmodified'; version: string; serverTimeMs: number }

export function fetchConfigIfVersion(haveVersion = ''): Promise<ConfigFetchResult> {
  return new Promise<ConfigFetchResult>((resolve, reject) => {
    const url = haveVersion
      ? `${BASE_URL}/config?if_version=${encodeURIComponent(haveVersion)}`
      : `${BASE_URL}/config`
    uni.request({
      url,
      method: 'GET',
      header: { 'Content-Type': 'application/json' },
      timeout: 20000,
      success: (res) => {
        const headers = (res.header ?? {}) as Record<string, unknown>
        const serverTimeMs = headerTimeMs(
          headers,
          (res.data as GameConfig | undefined)?.server_time,
        )
        if (res.statusCode === 304) {
          resolve({ status: 'unmodified', version: haveVersion, serverTimeMs })
          return
        }
        if (res.statusCode >= 200 && res.statusCode < 300) {
          resolve({ status: 'modified', config: res.data as GameConfig, serverTimeMs })
          return
        }
        reject(
          new ApiError(res.statusCode, 'http_error', `配置拉取失败 HTTP ${res.statusCode}`),
        )
      },
      fail: (e) => reject(new ApiError(0, 'network_error', `无法连接服务器：${e.errMsg}`)),
    })
  })
}

/**
 * 从响应头取服务端时间（毫秒时间戳）。
 *
 * `Date` 是 HTTP 标准头，代理/CDN 每一跳都会重写它，
 * 所以它反映的是「离客户端最近那一跳的服务端时钟」。
 * 解析失败时回退到响应体里的 `server_time`，再失败回退 0
 * —— 由调用方决定怎么处理 0（store 里会用本地时钟诚实兜底）。
 */
function headerTimeMs(headers: Record<string, unknown>, bodyServerTime?: string): number {
  // 大小写两路都试：uni-app 在 H5 与小程序两端对 header 键的处理不一致。
  const raw = headers['Date'] ?? headers['date']
  if (typeof raw === 'string') {
    const t = Date.parse(raw)
    if (Number.isFinite(t)) return t
  }
  if (typeof bodyServerTime === 'string') {
    const t = Date.parse(bodyServerTime)
    if (Number.isFinite(t)) return t
  }
  return 0
}

/**
 * 单关完整数据（含 `waves`）。
 *
 * ⚠️ `/config` 里的 `levels` 是**摘要**，没有波次 ——
 * 因为 100 关的刷怪排布占了整个配置包 56% 的体积，
 * 而客户端只有「防线挑战的标准战场」一处需要它。
 * 那一处走这里按需取；战斗页则用 `/battle/token` 下发的关卡（本来就带波次）。
 */
/** 玩家持有的一颗宝石实例（第 150 轮新增）。 */
export interface OwnedGem {
  id: number
  gem_id: number
  code: string
  name: string
  descr: string
  /** 品质名：gray / blue / purple / red / gold，与 `/config` 的 gem_qualities 同源。 */
  quality: string
  /** 词条，形如 `[{affix:"crit", value:42}]`。 */
  affixes: { affix: string; value: number }[]
  /** 已装备的槽位；空串表示未装备。 */
  equipped_slot: string
}

/**
 * 列出玩家持有的宝石。
 *
 * 此前 `user_gems` 只有服务端内部读取（计入攻击者派生属性），
 * **没有任何面向玩家的读取面** —— 玩家买了也看不见自己有什么。
 */
/**
 * 玩家的一枚装备（目录 + 拥有/装配状态）。
 *
 * 2026-10-21（P4-1）：此前客户端**完全不知道**玩家有哪些装备 ——
 * 背包页的「装备」区是**纯目录**（18 件摆在那儿，谁都能看），
 * 但没有「我有哪些」「我穿了哪些」，更没有装配入口。
 */
export interface MyEquipment {
  id: number
  code: string
  name: string
  slot: string
  tier: number
  element: string
  descr: string
  base_armor: number
  base_bonus_pct: number
  unlock_level: number
  /** 玩家是否拥有这一件 */
  owned: boolean
  /** 是否已装配 */
  equipped: boolean
  /** 持有实例的养成值（目前无效果，见 KNOWN_LIMITS 第 10 条） */
  level: number
  star: number
}

export function fetchMyEquipment() {
  return request<{ items: MyEquipment[] }>('/me/equipment')
}

/**
 * 整组替换装配集合。
 *
 * 传的是**完整集合**（不是增量）—— 服务端在一个事务里校验并替换，
 * 不会出现「同部位两件都 equipped」的中间态。
 */
export function saveEquippedEquipment(equipmentIds: number[]) {
  return request<{ items: MyEquipment[] }>('/me/equipment', {
    method: 'PUT',
    body: { equipment_ids: equipmentIds },
  })
}

export function fetchGems() {
  return request<{ gems: OwnedGem[] }>('/me/gems')
}

/**
 * 洗练一颗宝石：消耗 1 枚洗练券，重新 roll 词条（品质不变）。
 *
 * 为什么要玩家点一下而不是自动洗：词条是**构筑选择**，
 * 自动洗等于替玩家做决定。
 */
export function washGem(gemId: number) {
  // 幂等键：一次点击 = 一个 key；结果未知的失败后重试复用（idempotentWrite），
  // 服务端据此只扣一次券。用户真点两次（前一次已成功）→ 两个 key → 两次洗练（合法）。
  return idempotentWrite(`gemwash:${gemId}`, 'gemwash', (key) =>
    request<{ gem: OwnedGem }>(`/me/gems/${gemId}/wash`, { method: 'POST', idempotencyKey: key }),
  )
}

/**
 * 佩戴一颗宝石（第 20 轮）。
 *
 * 佩戴是宝石词条**生效的唯一开关**：服务端写上 equipped_slot 之后，
 * 构筑侧（attacker 派生属性）立刻吃到词条。上限 6 颗（服务端 EquipSlotLimit）。
 */
export function equipGem(gemId: number) {
  return request<{ gem: OwnedGem }>(`/me/gems/${gemId}/equip`, { method: 'POST' })
}

/** 卸下一颗宝石（幂等：未佩戴时原样返回）。 */
export function unequipGem(gemId: number) {
  return request<{ gem: OwnedGem }>(`/me/gems/${gemId}/unequip`, { method: 'POST' })
}

/** 阵型预设（第 48/49 轮）：一份可一键应用的构筑快照。 */
export interface PresetSlots {
  skills: number[]
  equipment: number[]
  gems: number[]
}

export interface PresetView {
  id: number
  name: string
  slots: PresetSlots
  is_current: boolean
  created_at: string
}

/** 列出全部预设。 */
export function fetchPresets() {
  return request<{ presets: PresetView[] }>('/me/presets')
}

/** 把当前构筑固化为预设（首个预设自动设为当前）。 */
export function saveCurrentPreset(name: string) {
  return request<{ preset: PresetView }>('/me/presets', {
    method: 'POST',
    body: { name },
  })
}

/** 删除一个预设。 */
export function deletePreset(id: number) {
  return request<{ ok: boolean }>(`/me/presets/${id}`, { method: 'DELETE' })
}

/** 把某预设设为当前。 */
export function setCurrentPreset(id: number) {
  return request<{ preset: PresetView }>(`/me/presets/${id}/current`, { method: 'POST' })
}

export function fetchLevel(id: number) {
  return request<import('@/game/types').GeneratedLevel>(`/levels/${id}`)
}

/** 服务端下发的构筑快照（结构与 game/replay.ts 的 BuildSnapshot 一致） */
export type BuildSnapshotView = import('@/game/replay').BuildSnapshot

export function fetchMe() {
  return request<{
    user_id: number
    build: BuildSnapshotView
    build_rating: any
    power: number
    /** 已通关最高关卡（第 142 轮：服务端权威进度，客户端刷新档案时恢复解锁态） */
    max_stage: number
    /** 账号信息（2026-10-31 实质优化第 34 轮）：注册时间/最后登录 */
    account: {
      created_at: string
      last_login_at: string
      is_guest: boolean
      nickname: string
    }
  }>('/me')
}

/** /me/loadout 的响应。skill_ids 按槽位排列，0 表示空槽；active_slots 为当前可用主动槽数 */
export function fetchLoadout() {
  return request<{ skill_ids: number[]; active_slots?: number }>('/me/loadout')
}

/**
 * /me/stars 的响应。key 是关卡 ID（JSON 键为字符串），value 是该关历史最好星级（0–3）。
 * 从未结算的关卡不在 map 里，消费侧按 0 处理。
 */
export function fetchMyStars() {
  return request<{ stars: Record<string, number> }>('/me/stars')
}

/**
 * 保存出战技能。
 *
 * ⚠️ 必须落服务端，不能只存本地。槽位参与回放哈希计算 ——
 * 存在前端的话，验真方拿不到同一份槽位，I-6 从设计上就失效了。
 */
export function saveLoadout(skillIds: number[]) {
  return request<{ skill_ids: number[]; active_slots?: number }>('/me/loadout', {
    method: 'PUT',
    body: { skill_ids: skillIds },
  })
}

/**
 * 把一个已拥有的技能升一级。
 *
 * 费用与上限由服务端裁定（`service.UpgradeSkill` 在事务里读等级、
 * 条件扣费、升一级），客户端**不预判**能不能升 ——
 * 余额、满级、并发推满都由服务端说了算。
 * 客户端只负责把「点了升级」这个意图发出去。
 *
 * 响应里带 `wallet` 是刻意的：升级必然花钱，
 * 让前端再发一次 `/wallet` 才能刷新余额是个可避免的竞态
 * （玩家连点两次会看到中间态余额）。
 */
export function upgradeSkill(skillId: number) {
  return idempotentWrite(`skillup:${skillId}`, 'skillup', (key) => request<{
    skill_id: number
    level: number
    wallet: { coin: number; gem: number; energy: number; keys: number }
  }>(`/me/skills/${skillId}/upgrade`, {
    method: 'POST',
    idempotencyKey: key,
  }))
}

/**
 * 技能熔炼：把两个已拥有的材料技能熔炼成高阶技能（发放 18 个合成技能）。
 *
 * 材料会被**消耗掉**（服务端 `SynthesizeSkills`），产物立即进背包。
 * 顺序无所谓：服务端用 LEAST/GREATEST 抹平，(a,b) 与 (b,a) 命中同一配方。
 *
 * 判定全在服务端：配方存在 / 材料拥有 / 等级达标（产物 `unlock_level`）/
 * 产物未拥有 —— 客户端只负责「材料不齐就不给入口」这一层（约束 19）。
 */
export function synthesizeSkills(a: number, b: number) {
  return idempotentWrite(`skillmerge:${a}:${b}`, 'skillmerge', (key) =>
    request<{ output: number; build: unknown }>('/me/skills/synthesize', {
      method: 'POST',
      body: { a, b },
      idempotencyKey: key,
    }),
  )
}

/** 开局凭证。seed 是字符串 —— 服务端刻意不用 number，避免 JS 精度损失。 */
export interface BattleTokenResp {
  token_id: number
  seed: string
  expires_at: string
  level: import('@/game/types').GeneratedLevel & { seed_str: string }
  /** 本局是否消耗了复活币。 */
  revived?: boolean
  /**
   * 复活的额外当前血量（绝对值，未复活为 0）。
   *
   * 直接喂给引擎的 `BattleConfig.extraBaseHp`，**不要**加到 `level.base_hp` 上 ——
   * 漏怪伤害以 `baseHpMax` 为分母，一起抬高就把加成抵掉了。
   */
  extra_base_hp?: number
  build: any
}

export function startBattle(levelId: number) {
  return request<BattleTokenResp>('/battle/token', { method: 'POST', body: { level_id: levelId } })
}

/**
 * 放弃一场未结算的战斗，退回开战时扣掉的体力（2026-10-21 P4-5）。
 *
 * 此前**没有放弃路径** —— 玩家中途退出，体力已经扣了，
 * 却什么都没有发生（没有战报、没有奖励）。
 */
export function abandonBattle(tokenId: number) {
  return request<{ refunded_energy: number; abandoned: boolean }>('/battle/abandon', {
    method: 'POST',
    body: { token_id: tokenId },
  })
}

export function settleBattle(payload: any) {
  return request<any>('/battle/settle', { method: 'POST', body: payload })
}

export function getReplay(battleId: number) {
  return request<any>(`/battle/${battleId}/replay`)
}

export function verifyReplay(battleId: number, replayHash: string) {
  return request<any>('/battle/verify', { method: 'POST', body: { battle_id: battleId, replay_hash: replayHash } })
}

export function fetchMastery() {
  return request<any>('/mastery')
}

export function allocateMastery(nodeId: number) {
  return request<any>('/mastery/allocate', { method: 'POST', body: { node_id: nodeId } })
}

/**
 * 重铸专精：消耗 1 件 `mastery_reset` 道具，清空全部已点亮节点。
 *
 * **点数预算不变** —— 只清「已选节点」，玩家重选一遍仍受同样的点数约束。
 *
 * ⚠️ 它存在的理由：`AllocateMastery` 是**只插不删**的，点错方向后
 * 没有任何改向途径。没有这个端点，`mastery_reset` 就只是商店里一件
 * 「买了不知道干嘛」的商品。
 *
 * 回执回显**清完之后的真实状态**（points / nodes / total_slots），
 * 外加 `reset_cleared`（本次清掉几个节点）—— 所以调用方不需要
 * 再发一次 `GET /mastery`。
 */
export function resetMastery() {
  return request<{
    reset_cleared: number
    points: number
    nodes: number[]
    layer_limit: number
    base_slots: number
    total_slots: number
  }>('/mastery/reset', { method: 'POST' })
}

export function fetchTasks(scope = 'daily') {
  return request<any>(`/tasks?scope=${scope}`)
}

export function claimTask(taskId: number) {
  return request<any>(`/tasks/${taskId}/claim`, { method: 'POST' })
}

/** C15 邮件：仅返回当前用户邮件，无全局收件箱入口。 */
export interface MailItem {
  id: number
  code: string
  title: string
  body: string
  period: string
  reward_json: string
  claimed: boolean
  created_at: string
}

/** #647：邮件分页响应（旧服务端只返回 items，新服务端可附带游标/全量计数）。 */
export interface MailListResp {
  items: MailItem[]
  has_more?: boolean
  next_cursor?: number
  unclaimed_count?: number
  total?: number
}

export function fetchMails() {
  return request<{ items: MailItem[] }>('/mail')
}

/** #647：按 (created_at,id) keyset 游标翻页读取更早邮件。 */
export function fetchMailsFrom(cursor: number) {
  return request<MailListResp>(`/mail?cursor=${cursor}`)
}

export function claimMail(mailId: number) {
  return request<{ reward: Record<string, number> }>(`/mail/${mailId}/claim`, { method: 'POST' })
}

export function signIn() {
  return request<any>('/signin', { method: 'POST' })
}

/** 七日签到奖励表（服务端权威，第 135 轮：预览不再本地硬编码）。 */
export interface SignInCalendarDay {
  day_index: number
  reward: Record<string, number>
}

export function fetchSignInCalendar() {
  return request<{ days: SignInCalendarDay[] }>('/signin/calendar')
}

/** /signin/status 响应：玩家签到状态（服务端权威，第 141 轮：初始展示不再写死）。 */
export interface SignInStatus {
  /** 本周期已签天数（MAX(day_index)，没签过为 0） */
  claimed_count: number
  /** 今天是否已签 */
  signed_today: boolean
  /** 今天还能不能签（今日未签且周期未满） */
  can_sign: boolean
}

export function fetchSignInStatus() {
  return request<SignInStatus>('/signin/status')
}

export function fetchShop() {
  return request<any>('/shop')
}

export function buyItem(itemId: number) {
  // 每次「发起购买」生成一个 key；401 重试由 request() 复用，
  // 断网/5xx 后的手动重试由 idempotentWrite 按商品复用（可能已成交）。
  return idempotentWrite(`buy:${itemId}`, 'buy', (key) =>
    request<any>(`/shop/${itemId}/buy`, { method: 'POST', idempotencyKey: key }),
  )
}

export function redeem(code: string) {
  return request<any>('/redeem', { method: 'POST', body: { code } })
}

/**
 * 解析分享码，取回目标关卡摘要（t386 服务端 POST /share/resolve）。
 * 请求体 `{ code }` 与响应字段（level_id/title/difficulty/cover/code）
 * 对齐 server/internal/service/share.go 的 ShareCard（service/share.go:25-31）。
 * 无效/篡改码由服务端统一回 400，调用方据 ApiError.status 给可读提示。
 */
export interface ShareCard {
  code: string
  level_id: number
  title: string
  difficulty: number
  cover: string
}

export function resolveShareCard(code: string): Promise<ShareCard> {
  return request<ShareCard>('/share/resolve', { method: 'POST', body: { code } })
}

/**
 * 生成分享卡片与签名码（t386 服务端 GET /share/card/:levelID）。
 *
 * 玩家端「分享挑战」入口调它拿到 code，再拼落地页链接发给好友。
 * 挂 requireUser：分享者身份只从令牌取，前端不传 user_id。
 * 关卡 ID 超范围 / 服务端缺签名密钥时由服务端回 400/500，调用方据 ApiError 给提示。
 */
export function fetchShareCard(levelID: number): Promise<ShareCard> {
  return request<ShareCard>(`/share/card/${levelID}`)
}

export function fetchLeaderboard(type = 'power') {
  return request<any>(`/leaderboard?type=${type}`)
}

/**
 * 我的排名（2026-10-23）。
 *
 * `rank = 0` 是「无有效成绩」的哨兵，**不是**「第 0 名」。
 * 页面必须把它显示成「暂无成绩」，否则玩家会看到一个不存在的名次。
 */
export interface MyRank {
  kind: string
  rank: number
  total: number
  score: number
}

export function fetchMyRank(type = 'power') {
  return request<MyRank>(`/me/rank?type=${type}`)
}

/**
 * 公告（2026-10-23）。
 *
 * 服务端只下发**已发布**的公告，所以这里没有 `published` 字段可判 ——
 * 拿到就是要展示的。空列表是完全正常的状态（新服/新活动前）。
 *
 * 为什么单列一个类型而不是 `any`：`body` 会被直接铺进页面，
 * 字段拼错在 `any` 下不会报错（本仓库 A/B 两类缺陷的根源）。
 */
export interface Announcement {
  id: number
  title: string
  body: string
  published_at: string | null
}

export function fetchAnnouncements(limit = 5) {
  return request<{ items: Announcement[] }>(`/announcements?limit=${limit}`)
}

export function fetchDefenses() {
  return request<any>('/defenses')
}

export function saveDefense(payload: any) {
  return request<any>('/defenses/save', { method: 'POST', body: payload })
}

/**
 * 删除自己的防线（2026-10-31 实质优化第 32 轮）。
 * 玩家不想被挑战时，此前没有任何办法清空防线。
 */
export function deleteMyDefense() {
  return request<{ ok: boolean }>('/defenses', { method: 'DELETE' })
}

export function challengeDefense(id: number, payload: any) {
  return request<any>(`/defenses/${id}/challenge`, { method: 'POST', body: payload })
}

/**
 * 我的挑战历史（2026-10-30 实质优化第 18 轮）。
 *
 * 服务端 `GET /me/challenges` 返回最近 20 条防线挑战记录
 * （对手昵称/防线名/胜负/偷取/时间）。此前玩家只能看到最近一次结果。
 */
export interface ChallengeHistoryItem {
  id: number
  defense_id: number
  defense_name: string
  owner_nickname: string
  owner_power: number
  won: boolean
  duration_ms: number
  hp_left_pct: number
  loot: Record<string, number>
  created_at: string
}

export function myChallengeHistory(): Promise<{ items: ChallengeHistoryItem[] }> {
  return request<{ items: ChallengeHistoryItem[] }>('/me/challenges')
}

/**
 * 我的防线被挑战记录（2026-10-31 新一轮第 3 轮）。
 *
 * 服务端 `GET /me/defense/challenges` 返回最近 20 条「我的防线被挑战」记录
 * （挑战者昵称/防线名/胜负/偷取/时间）。此前只有挑战者能看历史，
 * 防守方不知道谁攻过自己的防线。
 */
export interface DefenseChallengeItem {
  id: number
  defense_id: number
  defense_name: string
  challenger_nickname: string
  won: boolean
  duration_ms: number
  hp_left_pct: number
  loot: Record<string, number>
  created_at: string
}

export function myDefenseChallenges(): Promise<{ items: DefenseChallengeItem[] }> {
  return request<{ items: DefenseChallengeItem[] }>('/me/defense/challenges')
}

/**
 * 我的战报历史（2026-10-30 实质优化第 19 轮）。
 *
 * 服务端 `GET /me/battles` 返回最近 20 条战斗记录
 * （关卡/结果/星级/分数/击杀/漏怪/时间）。
 */
export interface BattleHistoryItem {
  id: number
  level_id: number
  result: string
  stars: number
  score: number
  kills: number
  leaked: number
  replay_hash: string
  created_at: string
}

export function myBattleHistory(limit = 20, offset = 0, result = '', cursor = 0): Promise<{ items: BattleHistoryItem[]; next_cursor: number }> {
  const q = `limit=${limit}&offset=${offset}${result ? `&result=${result}` : ''}${cursor ? `&cursor=${cursor}` : ''}`
  return request<{ items: BattleHistoryItem[]; next_cursor: number }>(`/me/battles?${q}`)
}

/**
 * 我的战报详情（2026-10-31 新一轮第 10 轮）。
 *
 * 服务端 `GET /me/battles/:id` 返回单局完整详情：掉落、元素/反应/地形
 * 使用、命中、峰值热量、剩余血量等。战报列表只有摘要，详情补全回顾入口。
 */
export interface BattleDetail {
  id: number
  level_id: number
  result: string
  stars: number
  score: number
  kills: number
  leaked: number
  hp_left: number
  wave_reached: number
  duration_ms: number
  shots: number
  hits: number
  reactions: number
  heat_max: number
  elements_used: Record<string, number>
  reactions_used: Record<string, number>
  terrain_used: string[]
  loot: Record<string, number>
  replay_hash: string
  created_at: string
  /**
   * R15：可选逐次反应归因（服务端展示性字段，不参与 replay_hash/结算）。
   * reaction 为 AllReactionSpecs.key；最多 200 条，truncated 表示尾部还有记录。
   */
  reaction_timeline?: {
    schema_version?: string
    events?: Array<{ wave: number; tick: number; reaction: string; enemy_uid: number; damage: number }>
    truncated?: boolean
    total?: number
  }
}

export function myBattleDetail(id: number): Promise<BattleDetail> {
  return request<BattleDetail>(`/me/battles/${id}`)
}

/**
 * R20：近 30 天全量战斗效率聚合（鉴权端点，服务端按当前 user_id 过滤）。
 * 命中率/热量/漏怪/时长均来自 battle_records 全量窗口，不依赖本地 details 缓存；
 * 仅辅助诊断，不参与结算与 replay_hash。
 */
export interface BattleEfficiencyBucket {
  bucket: string
  battles: number
  shots: number
  hits: number
  accuracy_pct: number
}
export interface BattleEfficiency {
  window_days: number
  window_from: string
  window_to: string
  battles: number
  shots: number
  hits: number
  accuracy_pct: number
  avg_heat_max: number
  leaked_per_battle: number
  avg_duration_ms: number
  buckets: BattleEfficiencyBucket[]
  ai_insight: Record<string, unknown>
}
export function fetchBattleEfficiency(windowDays = 30): Promise<BattleEfficiency> {
  return request<BattleEfficiency>('/me/battle-efficiency?window_days=' + encodeURIComponent(String(windowDays)))
}

/**
 * R19：当前玩家的近 30 天逐次反应伤害贡献（鉴权端点，仅按 user_id 过滤）。
 * count 为权威触发次数（reactions_used），events 仅为时间线事件条数，
 * 二者不可混用；旧战报无逐次记录时次数仍入 count 但伤害不计。
 */
export interface ReactionImpactItem {
  reaction: string
  total_damage: number
  damage_share_pct: number
  events: number
  count: number
}
export interface ReactionDamageImpact {
  window_days: number
  window_from: string
  window_to: string
  excluded_old_battles: number
  items: ReactionImpactItem[]
}
export function fetchMyReactionDamageImpact(): Promise<ReactionDamageImpact> {
  return request<ReactionDamageImpact>('/me/reaction-damage-impact')
}

/**
 * R21：近 30 天个人关卡卡点教练数据（鉴权端点，服务端按会话 user_id 过滤）。
 * 前端不传 user_id；端点是辅助诊断，权威仍看 replay_hash。
 */
export interface LevelCoachItem {
  level_id: number
  attempts: number
  wins: number
  best_wave: number
  avg_wave: number
  last_result: string
  stuck: boolean
  coach: {
    title: string
    detail: string
    suggestions: string[]
    confidence: number
  }
}
export interface LevelCoachResp {
  window_days: number
  window_from: string
  window_to: string
  items: LevelCoachItem[]
}
export function fetchMyLevelCoach(windowDays = 30): Promise<LevelCoachResp> {
  return request<LevelCoachResp>('/me/level-coach?window_days=' + encodeURIComponent(String(windowDays)))
}
/** 兼容任务命名；语义与 fetchMyLevelCoach 完全相同。 */
export const fetchLevelCoach = fetchMyLevelCoach

/**
 * 我的购买记录（2026-10-30 实质优化第 20 轮）。
 *
 * 服务端 `GET /me/purchases` 返回最近 20 条商城购买记录
 * （道具名/品类/价格快照/购买日期）。
 */
export interface PurchaseItem {
  id: number
  item_id: number
  item_name: string
  category: string
  price: Record<string, number>
  purchase_date: string
  created_at: string
}

export function myPurchases(): Promise<{ items: PurchaseItem[] }> {
  return request<{ items: PurchaseItem[] }>('/me/purchases')
}

/**
 * 我的兑换记录（2026-10-30 实质优化第 21 轮）。
 *
 * 服务端 `GET /me/redemptions` 返回最近 20 条兑换码使用记录
 * （兑换码/奖励快照/时间）。
 */
export interface RedemptionItem {
  id: number
  code: string
  reward: Record<string, number>
  created_at: string
}

export function myRedemptions(): Promise<{ items: RedemptionItem[] }> {
  return request<{ items: RedemptionItem[] }>('/me/redemptions')
}

/**
 * 我的支付订单（2026-10-31 实质优化第 27 轮）。
 *
 * 服务端 `GET /me/orders` 返回最近 20 条支付订单
 * （订单号/SKU/金额（分）/状态/时间）。
 */
export interface OrderItem {
  id: number
  order_no: string
  sku: string
  amount: number
  status: string
  provider: string
  created_at: string
  delivered_at: string | null
}

export function myOrders(): Promise<{ items: OrderItem[] }> {
  return request<{ items: OrderItem[] }>('/me/orders')
}

/**
 * 离线（挂机）收益（2026-10-31 新一轮第 7 轮）。
 *
 * 服务端 `GET /me/offline-reward` 返回可领取的挂机金币
 * （按距上次领取的时长 × 每小时速率结算，上限 OFFLINE_CAP_HOURS 小时）；
 * `POST /me/offline-reward/claim` 领取并清零计时。
 */
export interface OfflineRewardStatus {
  coin: number
  elapsed_hours: number
  cap_hours: number
  last_claim_at: string
}

export function offlineRewardStatus(): Promise<OfflineRewardStatus> {
  return request<OfflineRewardStatus>('/me/offline-reward')
}

export function claimOfflineReward(): Promise<{ coin: number }> {
  return request<{ coin: number }>('/me/offline-reward/claim', { method: 'POST' })
}

/**
 * 卡关诊断（L-1）。
 *
 * 2026-10-21（P2-7）：`failed_times` 此前由客户端**硬编码成 2**，
 * 于是每个玩家第一次进关都能看到「卡关诊断」卡片 ——
 * 一张对所有人说同一句话的卡片。
 *
 * 现在这个数由**服务端算**（battle_records 记着每一局的结果），
 * 客户端不再编。`failedTimes` 仍然可以传，但只作为「玩家自己说已经
 * 失败更多次」的上限提示用（服务端取两者较大值）。
 *
 * `stuck` 才是「要不要显示这张卡」的判据。
 */
export interface DiagnoseResp {
  stage: string
  title: string
  detail: string
  suggestions: string[]
  confidence: number
  /** 连续失败次数（服务端算） */
  failed_times: number
  /** 真的卡住了（连续失败 >= 2） */
  stuck: boolean
}

export function diagnose(levelId: number, failedTimes = 0) {
  return request<DiagnoseResp>(`/diagnose?level_id=${levelId}&failed_times=${failedTimes}`)
}

export { BASE_URL }
