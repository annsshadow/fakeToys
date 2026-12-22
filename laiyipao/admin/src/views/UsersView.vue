<script setup lang="ts">
import PageSkeleton from "@/components/PageSkeleton.vue"
import LoadErrorAlert from "@/components/LoadErrorAlert.vue"
import AiInsightCard from "@/components/AiInsightCard.vue"
import OffsetCapHint from "@/components/OffsetCapHint.vue"
import { buildAdminAiInsight } from '@/utils/adminAiInsight'
import {onMounted, ref, computed, onActivated} from 'vue'
import { useRoute } from 'vue-router'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  fetchUsers,
  fetchUserDetail,
  banUser,
  unbanUser,
  grantUser,
  resetPlayerPassword,
  exportUsersCsv,
  exportUserFlowsCsv,
  type AdminUserDetailResp,
  type AdminUserView,
} from '@/api'
import { useAdminRole } from '@/utils/adminRole'
import { csvDataRowCount, exportDateLabel, fmtTime, isCancel } from '@/utils/format'
import { canGoNext, cappedTotal } from '@/utils/offsetPager'

/** 空态文案（2026-10-21 P5-8）：空表要说清「为什么空」。 */
const emptyText = '没有匹配的用户'

function resetFilters() {
  keyword.value = ''
  isGuestFilter.value = undefined
  suspiciousFilter.value = undefined
  dateRange.value = null
  lastLoginRange.value = null
  offset.value = 0
  load()
}
const loading = ref(false)
// 列表拉取失败：持久错误态（toast 会消失，空表却会一直留着）
const loadError = ref('')
// 2026-10-21（P5-6）：readonly 账号看不到写按钮。
const { isReadonly } = useAdminRole()
const users = ref<AdminUserView[]>([])
// t88：发资源是资金写操作；MessageBox 关闭后请求在途时按钮仍可点，
// 用集合按用户锁住同一行的重复发放，避免一次手滑发两笔。
const grantInFlight = ref(new Set<number>())

/**
 * 玩家详情抽屉（2026-10-21 P5-7）。
 *
 * 此前后台**只能看到用户列表的一行**。运营要回答的四个问题 ——
 * 「他最近打了什么 / 钱去哪了 / 构筑是什么 / 被验真验出不匹配了吗」——
 * 全都要去别处拼 URL。
 *
 * 一个**不能看的详情**比没有更糟：它让运营以为「没有信息」= 「没有问题」。
 */
const detailDrawer = ref(false)
const detailLoading = ref(false)
const detail = ref<AdminUserDetailResp | null>(null)

/**
 * 详情请求的**序号**（2026-10-21 二轮审计 P2-9）。
 *
 * 慢网下点 A 的详情 → 立刻点 B 的详情 → A 的响应后到 →
 * `detail.value` 被写成 **A 的数据**，而抽屉在运营心智里是 B。
 * 运营据此下判断就是错数据。
 *
 * 序号守卫：只接受**最新一次**请求的响应。
 */
let detailReqSeq = 0

async function openDetail(u: AdminUserView) {
  const seq = ++detailReqSeq
  detailDrawer.value = true
  detailLoading.value = true
  detail.value = null
  try {
    const res = await fetchUserDetail(u.id)
    if (seq !== detailReqSeq) return // 已经有更新的请求了
    detail.value = res
  } catch (e) {
    if (seq !== detailReqSeq) return
    ElMessage.error(`玩家详情加载失败：${(e as Error).message}`)
  } finally {
    if (seq === detailReqSeq) detailLoading.value = false
  }
}
const total = ref(0)
const keyword = ref('')
// 游客/账号筛选（2026-11-01 新一轮第 37 轮）。
const isGuestFilter = ref<boolean | undefined>(undefined)
// 需核查筛选（2026-11-01 新一轮第 60 轮）：高战力但停在第一关的刷分嫌疑。
const suspiciousFilter = ref<boolean | undefined>(undefined)
const limit = ref(50)
const offset = ref(0)

/**
 * 注册日期范围（2026-10-31 新一轮第 15 轮）。
 * `el-date-picker` value-format="YYYY-MM-DD"，v-model 是字符串数组。
 * date_to 传 YYYY-MM-DD 即可，服务端 queryTimeEnd 含结束当天，前端不再 +1。
 */
const dateRange = ref<[string, string] | null>(null)

/**
 * 最后登录时间范围（2026-11-01 新一轮第 46 轮）。
 * 与注册日期同样：结束日期原样传，服务端含当天。
 */
const lastLoginRange = ref<[string, string] | null>(null)

/** 筛选条件摘要：两个日期范围也算筛选，否则只开日期时 KPI 会误报「全部」。 */
const filterSummary = computed(() => {
  if (keyword.value) return '搜索'
  const hasDate =
    Boolean(dateRange.value?.[0] || dateRange.value?.[1] || lastLoginRange.value?.[0] || lastLoginRange.value?.[1])
  return isGuestFilter.value !== undefined || suspiciousFilter.value !== undefined || hasDate ? '筛选' : '全部'
})

const CURRENCY_LABEL: Record<string, string> = {
  coin: '金币',
  gem: '钻石',
  energy: '体力',
  keys: '钥匙',
  // 第 21 轮：道具（服务端 grantWallet 的 isWalletToken 白名单同源 ——
  // grantToken 一直支持，界面此前却把客服挡在门外，只能让玩家自己买）。
  revive_token: '复活币',
  gem_wash_token: '宝石洗练券',
  mastery_reset: '专精重铸券',
}

/** 钱包流水来源 → 中文（2026-11-01 新一轮第 66 轮）。未知回退原值。 */
const FLOW_REASON_LABEL: Record<string, string> = {
  battle_loot: '战斗掉落',
  signin: '签到',
  task: '任务',
  shop: '商城消费',
  admin_grant: '后台发放',
  admin_revoke: '后台回收',
  defense_steal: '防线窃取',
  redeem: '兑换码',
  upgrade_skill: '升级技能',
  synthesize_skill: '熔炼技能',
  wash_gem: '洗练宝石',
  buy_item: '商城购买',
  offline_reward: '离线收益',
}

function flowReasonLabel(reason: string): string {
  return FLOW_REASON_LABEL[reason] ?? reason
}

const page = computed(() => Math.floor(offset.value / limit.value) + 1)

/** R5：AI 洞察结论从当前页用户数据确定性推导。 */
const aiInsight = computed(() => buildAdminAiInsight('users', { users: users.value }))
const pageCount = computed(() => Math.max(1, Math.ceil(cappedTotal(total.value, limit.value) / limit.value)))

/** status: 1=正常 2=封禁（与迁移中的 CHECK 约束一致） */
function statusOf(u: AdminUserView): { text: string; type: 'success' | 'danger' } {
  return u.status === 1 ? { text: '正常', type: 'success' } : { text: '封禁', type: 'danger' }
}

/** 高战力但零战斗记录的用户是刷分嫌疑，列表里直接标出来。 */
function suspicious(u: AdminUserView): boolean {
  return u.power > 5000 && u.max_stage <= 1
}

/**
 * 验真信号的三态。
 *
 * ⚠️ **关键：0/0 不是「干净」，是「未知」。**
 *
 * 背景：`replay_verifications` 此前全项目只被一个 COUNT 查询读过 ——
 * 不匹配被记录、被统计，但没有后果，运营在用户列表里看不到任何验真信号。
 * 也就是说看板上的「验真一致率」是个**不可执行的数字**：
 * 看到「1000 场验真、10 场不匹配」却不知道该封谁。
 *
 * 所以这里刻意分三态，而不是简单地「mismatched > 0 就标红」：
 *
 *   0 / 0  →  未验真    = 未知（灰，不标红）
 *   n / 0  →  验过且一致 = 干净（绿）
 *   n / m  →  m > 0     = 可疑（红）
 *
 * 把「未验真」和「验过且一致」都显示成 0 的话，
 * **最不可信的那批用户看起来最干净**。
 */
type VerifyState = 'unknown' | 'clean' | 'suspect'

function verifyState(u: AdminUserView): VerifyState {
  if ((u.verify_mismatched ?? 0) > 0) return 'suspect'
  if ((u.verify_checked ?? 0) === 0) return 'unknown'
  return 'clean'
}

function verifyTag(u: AdminUserView): { text: string; type: 'info' | 'success' | 'danger' } {
  const s = verifyState(u)
  if (s === 'suspect') return { text: `不匹配 ${u.verify_mismatched}/${u.verify_checked}`, type: 'danger' }
  if (s === 'clean') return { text: `一致 ${u.verify_checked}`, type: 'success' }
  return { text: '未验真', type: 'info' }
}

/**
 * 封禁原因可读化（2026-11-01 新一轮第 58 轮）。
 * 审计 detail 是 JSONB（如 `{"reason":"恶意刷分"}` 或 null）。
 * 解析失败回退原始文本（fail-loud）。
 */
function reasonText(reason: string): string {
  if (!reason) return '—'
  try {
    const obj = JSON.parse(reason)
    if (obj && typeof obj.reason === 'string' && obj.reason) return obj.reason
  } catch {
    // 非 JSON：原样展示
  }
  return reason
}

/**
 * 导出该玩家全部钱包流水（2026-11-01 新一轮第 82 轮）。
 * 详情抽屉只展示最近 10 条，审计资金需要全量明细。
 */
async function onExportUserFlows(userId: number) {
  try {
    const blob = await exportUserFlowsCsv(userId)
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `user_${userId}_flows_${exportDateLabel()}.csv`
    document.body.appendChild(a)
    a.click()
    a.remove()
    URL.revokeObjectURL(url)
    ElMessage.success('流水 CSV 已导出')
  } catch (e) {
    ElMessage.error(`导出失败：${(e as Error).message}`)
  }
}

/**
 * 列表请求序号（2026-11-18 第56轮）：快速切换筛选时，只接受最新一次请求的响应。
 * 与 BattlesView 第53轮同族 —— 旧筛选的慢响应后到会覆盖新筛选的 users/total，
 * 运营看到的列表与刚点的筛选条件矛盾。
 */
let listReqSeq = 0

async function load() {
  const seq = ++listReqSeq
  loading.value = true
  loadError.value = ''
  try {
    const res = await fetchUsers({
      keyword: keyword.value || undefined,
      limit: limit.value,
      offset: offset.value,
      // 注册日期范围（2026-10-31 新一轮第 15 轮）
      date_from: dateRange.value?.[0] || undefined,
      date_to: dateRange.value?.[1] || undefined,
      // 游客/账号筛选（2026-11-01 新一轮第 37 轮）
      is_guest: isGuestFilter.value,
      // 最后登录时间范围（2026-11-01 新一轮第 46 轮）
      last_login_from: lastLoginRange.value?.[0] || undefined,
      last_login_to: lastLoginRange.value?.[1] || undefined,
      // 需核查筛选（2026-11-01 新一轮第 60 轮）
      suspicious: suspiciousFilter.value,
    })
    if (seq !== listReqSeq) return // 旧筛选的迟到响应不得覆盖新结果
    users.value = res.items
    total.value = res.total
    // total 变小（并发删除/统计口径变化）后 offset 可能越界：页签会显示
    // 「第 N / M 页」（N > M）而表格空白。夹回最后一页并用新 offset 重拉，
    // 不停在已不存在的页上。每次夹取都让 offset 严格变小，必然收敛。
    const lastOffset = res.total > 0 ? Math.floor((res.total - 1) / limit.value) * limit.value : 0
    if (offset.value > lastOffset) {
      offset.value = lastOffset
      await load()
      return
    }
  } catch (e) {
    if (seq !== listReqSeq) return
    loadError.value = (e as Error).message
    ElMessage.error(`用户加载失败：${(e as Error).message}`)
  } finally {
    if (seq === listReqSeq) loading.value = false
  }
}

function prevPage() {
  if (offset.value <= 0) return
  offset.value = Math.max(0, offset.value - limit.value)
  load()
}

function nextPage() {
  // 上界与后端 maxQueryOffset 对齐（R97）：越过 25,000 的 offset 后端必拒，
  // 所以这里直接停住，不发那条注定 400 的请求。
  if (!canGoNext(offset.value, limit.value, total.value)) return
  offset.value += limit.value
  load()
}

async function onBan(u: AdminUserView) {
  // t246：写操作必须在函数级 fail-closed（与 t53 的 saveWaves 同口径）——
  // 模板 v-if 只是隐藏按钮，不能作为唯一守卫。
  if (isReadonly.value) return
  try {
    const { value } = await ElMessageBox.prompt(`封禁「${u.nickname}」的原因`, '封禁用户', {
      inputType: 'textarea',
      inputPlaceholder: '会记入审计日志',
    })
    if (!value.trim()) return
    const res = await banUser(u.id, value.trim())
    Object.assign(u, res.user)
    ElMessage.success('已封禁')
  } catch (e) {
    // ⚠️ 「取消」与「失败」必须分开（2026-10-21 二轮审计 P2-2）：
    // 此前一个 `catch { /* 取消 */ }` 把两者都吞了 —— readonly 账号点「封禁」
    // 得到 403，**屏幕上什么都没有发生**（连 toast 都没有）。
    if (isCancel(e)) return
    ElMessage.error(`封禁失败：${(e as Error).message}`)
  }
}

/**
 * 解封。
 *
 * 2026-10-21（P5-2）：此前**一次点击直接生效**、无任何确认 ——
 * 而封禁是有确认的（要填理由）。这个不对称让「手滑」的成本完全不对称：
 * 封禁了要再走一次流程才能解开，解封了却只需要点错一下。
 */
async function onUnban(u: AdminUserView) {
  if (isReadonly.value) return
  try {
    await ElMessageBox.confirm(
      `解封「${u.nickname}」？该玩家将立即恢复登录与游戏权限。`,
      '解封用户',
      { type: 'warning', confirmButtonText: '解封' },
    )
  } catch {
    return // 取消
  }
  try {
    const res = await unbanUser(u.id)
    Object.assign(u, res.user)
    ElMessage.success('已解封')
  } catch (e) {
    ElMessage.error(`解封失败：${(e as Error).message}`)
  }
}

async function onGrant(u: AdminUserView) {
  if (isReadonly.value) return
  if (grantInFlight.value.has(u.id)) return
  grantInFlight.value.add(u.id)
  try {
    try {
      const { value } = await ElMessageBox.prompt(
        `给「${u.nickname}」发放资源。格式：coin 10000 / gem 500 / energy 200 / keys 5 / revive_token 1（货币为四货币或三种道具 revive_token/gem_wash_token/mastery_reset；数量为负 = 回收）`,
        '发放资源',
        { inputPlaceholder: 'coin 10000' },
      )
      //
      // ⚠️ 第 109 轮：允许负数（回收场景），但文案必须说「回收」而不是「发放」。
      // 服务端同轮把符号写进了审计事件（grant_currency / revoke_currency）
      // 与钱包流水 reason（admin_grant / admin_revoke），
      // UI 是唯一还知道运营「实际做了哪个动作」的界面，不能把回收显示成发放。
      const m = value.trim().match(/^(\S+)\s+(-?\d+)$/)
      if (!m) {
        ElMessage.error('格式错误，应为「货币名 数量」（负数为回收）')
        return
      }
      const currency = m[1]
      if (!(currency in CURRENCY_LABEL)) {
        ElMessage.error(`未知货币：${currency}`)
        return
      }
      const amount = Number(m[2])

      // 2026-10-21（P5-2）：**二次确认**。
      //
      // 此前发/回收资源只有一次输入弹窗，输入完直接提交 ——
      // 一次手滑（`coin -1000000`）会直接回收玩家 100 万金币，
      // 而唯一的反馈是一条几秒后就消失的 toast。
      //
      // 确认框里必须写清**净变化**（回收多少 / 发放多少），
      // 让运营在点确认之前再看一眼那个负号。
      const isRevoke = amount < 0
      try {
        await ElMessageBox.confirm(
          isRevoke
            ? `回收「${u.nickname}」的 ${CURRENCY_LABEL[currency]} ${-amount}？` +
                `该玩家的${CURRENCY_LABEL[currency]}余额会被扣掉这么多，且不可撤销。`
            : `给「${u.nickname}」发放 ${CURRENCY_LABEL[currency]} ${amount}？`,
          isRevoke ? '确认回收资源' : '确认发放资源',
          { type: isRevoke ? 'warning' : 'info' },
        )
      } catch {
        return // 取消
      }

      const res = await grantUser(u.id, currency, amount)
      u.coin = res.wallet.coin
      u.gem = res.wallet.gem
      // 第 21 轮：道具发放的回显（服务端把余额装在 out[currency] 里）。
      if (currency in (res.wallet as Record<string, number>)) {
        const bal = (res.wallet as Record<string, number>)[currency]
        ElMessage.info(
          `${CURRENCY_LABEL[currency]} 当前余额：${bal}（道具余额不进四货币卡片，见用户详情钱包流水）`,
        )
      }
      ElMessage.success(
        amount < 0
          ? `已回收 ${CURRENCY_LABEL[currency]} ${-amount}`
          : `已发放 ${CURRENCY_LABEL[currency]} ${amount}`,
      )
    } catch (e) {
      // 「取消」与「失败」分开（2026-10-21 二轮审计 P2-2）。
      if (isCancel(e)) return
      ElMessage.error(`发放失败：${(e as Error).message}`)
    }
  } finally {
    grantInFlight.value.delete(u.id)
  }
}

/**
 * 重置玩家密码（2026-10-30 实质优化第 11 轮）。
 *
 * 玩家侧已有改密/转正，但运营缺少兜底：账号遗忘 / 被盗需要强制轮换时
 * 只能封禁或改环境变量重启。重置会更新哈希并吊销该账号全部会话
 * （其它设备立即被登出），提示里必须说清这一点。
 */
async function onResetPassword(u: AdminUserView) {
  if (isReadonly.value) return
  let newPassword = ''
  try {
    const { value } = await ElMessageBox.prompt(
      `为「${u.nickname}」设置新密码（至少 10 位）？该玩家所有设备将被登出，并会写入审计日志。`,
      '重置密码',
      {
        inputType: 'password',
        inputPlaceholder: '新密码（至少 10 位）',
        confirmButtonText: '重置',
        cancelButtonText: '取消',
        inputValidator: (v: string) =>
          (v && v.trim().length >= 10) || '密码至少 10 位',
      },
    )
    newPassword = (value ?? '').trim()
  } catch (e) {
    if (isCancel(e)) return
    ElMessage.error(`重置失败：${(e as Error).message}`)
    return
  }
  try {
    await resetPlayerPassword(u.id, newPassword)
    ElMessage.success('已重置，该玩家所有会话已吊销')
  } catch (e) {
    ElMessage.error(`重置失败：${(e as Error).message}`)
  }
}

/**
 * 导出用户列表 CSV（2026-10-30 实质优化第 12 轮）。
 *
 * 过滤条件与列表一致（keyword 模糊搜昵称）。readonly 角色也可导出
 * （读操作）。下载文件名带日期。
 */
async function onExportCsv() {
  try {
    const blob = await exportUsersCsv({
      keyword: keyword.value || undefined,
      // 注册日期范围（2026-10-31 新一轮第 15 轮）：与列表过滤同口径
      date_from: dateRange.value?.[0] || undefined,
      date_to: dateRange.value?.[1] || undefined,
      // 游客/账号筛选（2026-11-18 第92轮）：与列表同口径，漏传会导出全部账号
      is_guest: isGuestFilter.value,
      // 最后登录时间范围（2026-11-01 新一轮第 46 轮）：与列表同口径
      last_login_from: lastLoginRange.value?.[0] || undefined,
      last_login_to: lastLoginRange.value?.[1] || undefined,
      // 需核查筛选（2026-11-01 新一轮第 60 轮）：与列表同口径
      suspicious: suspiciousFilter.value,
    })
    // 导出是全量筛选结果，条数必须来自实际 CSV，不能用当前页列表长度。
    const exportedCount = csvDataRowCount(await blob.text())
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `users_${exportDateLabel()}.csv`
    document.body.appendChild(a)
    a.click()
    a.remove()
    URL.revokeObjectURL(url)
    ElMessage.success(`已导出 ${exportedCount} 名用户（当前筛选结果）`)
  } catch (e) {
    ElMessage.error(`导出失败：${(e as Error).message}`)
  }
}

/**
 * 复制用户 ID（2026-11-01 新一轮第 86 轮）。
 * 运营把 user_id 贴到工单/群聊时无需手动选中。
 */
async function copyUserId(userId: number) {
  try {
    await navigator.clipboard.writeText(String(userId))
    ElMessage.success(`已复制用户 ID ${userId}`)
  } catch {
    ElMessage.error('复制失败，请手动选择复制')
  }
}

const route = useRoute()

onMounted(async () => {
  await load()
  // 从战报等页面跳转过来时携带 user_id（2026-11-01 新一轮第 38 轮）：
  // 直接打开该玩家的详情抽屉。
  const userId = Number(route.query.user_id)
  if (Number.isInteger(userId) && userId > 0) {
    openDetail({ id: userId } as AdminUserView)
  }
})

/**
 * 2026-10-21（P5-9）：缓存视图重新可见时刷新数据。
 *
 * 布局用 `keep-alive`（max=4）缓存视图，而每个视图此前**只在
 * `onMounted` 加载一次** —— 于是「封禁一个用户 → 切到别的页 →
 * 切回来」看到的还是**旧数据**，运营会以为操作没生效。
 *
 * `onActivated` 是 keep-alive 视图重新可见时的钩子。
 */
/**
   * `onActivated` 在**首次挂载**时也会触发（vue 给 keep-alive 的子组件
   * 打标记并把钩子排进 post-render 队列），而 `onMounted` 已经加载过一次 ——
   * 两者都留着 = 每进一次页面发**两份**请求，还留下一个
   * 「后到的先渲染」的乱序窗口。
   *
   * 所以：首次的 `onActivated` 跳过，之后的才刷新。
   */
  let activatedOnce = false
onActivated(() => {
    if (!activatedOnce) {
    activatedOnce = true
    return
  }
load()
})

/**
 * `el-table` 插槽给出的行类型是 element-plus 内部的 `DefaultRow`，
 * 它不能直接传给形参是 `AdminUser` 的函数（TS2345），所以在调用点集中断言一次。
 *
 * cast 编译后被擦除，**运行时行为与之前逐字节相同**。
 *
 * ⚠️ 值得记一笔的是：这些调用此前**根本没有被类型检查**。
 * `components.d.ts` 不存在时 `el-table` 是未知组件、插槽行是 `any`，
 * 于是 22 处调用全部静默通过 —— 也就是说，
 * 「参数名拼错」或「形参类型改窄」这类错误在过去是**查不出来**的。
 * 断言让它们重新受检；但它断言的是**形状**，
 * 字段名本身拼错仍要靠运行时的 `undefined` 暴露。
 */
const asRow = (r: unknown) => r as AdminUserView
</script>

<template>
  <div class="page">
    <PageSkeleton v-if="loading" />
    <div class="page-header">
      <div class="page-heading">
        <div class="page-title">用户管理</div>
      <p class="page-subtitle">
        全部改动（封禁 / 发资源）都会写入审计日志。
        「战力高但停在第 1 关」是需要人工看一眼的信号 —— 分数正确性由 I-6 哈希兜底，但资源异常仍要查。
      </p>
      </div>
    </div>

    <AiInsightCard :insight="aiInsight" :loading="loading" />

    <div class="section-kicker">
      <span class="section-kicker-cn">用户管理 · 玩家档案</span>
      <span class="section-kicker-en">PLAYER MANAGEMENT / ACCOUNTS</span>
    </div>

    <div class="kpi-strip">
      <div class="kpi-main"><div class="kpi-label">用户总数</div><div class="kpi-value">{{ total }}</div></div>
      <div class="kpi-main"><div class="kpi-label">本页记录</div><div class="kpi-value">{{ users.length }}</div></div>
      <div class="kpi-sub-card"><div class="kpi-label">当前页</div><div class="kpi-value">{{ page }} / {{ pageCount }}</div></div>
      <div class="kpi-sub-card"><div class="kpi-label">筛选条件</div><div class="kpi-value">{{ filterSummary }}</div></div>
    </div>

    <LoadErrorAlert :error="loadError" what="用户列表" @retry="load" />

    <el-card shadow="never">
      <div class="filter-bar">
      <div class="toolbar">
        <el-input
          v-model="keyword"
          placeholder="按昵称 / ID 搜索"
          clearable
          @clear="((offset = 0), load())"
          style="width: 220px"
          @keyup.enter="((offset = 0), load())"
        />
        <!-- 游客/账号筛选（2026-11-01 新一轮第 37 轮） -->
        <el-select v-model="isGuestFilter" placeholder="账号类型" clearable style="width: 110px" @change="((offset = 0), load())">
          <el-option label="游客" :value="true" />
          <el-option label="账号" :value="false" />
        </el-select>
        <!-- 需核查筛选（2026-11-01 新一轮第 60 轮）：高战力但停在第一关 -->
        <el-select v-model="suspiciousFilter" placeholder="需核查" clearable style="width: 110px" @change="((offset = 0), load())">
          <el-option label="需核查" :value="true" />
          <el-option label="非需核查" :value="false" />
        </el-select>
        <el-button @click="((offset = 0), load())">查询</el-button>
        <el-button @click="onExportCsv">导出 CSV</el-button>
        <!-- 注册日期范围（2026-10-31 新一轮第 15 轮）：查「今天/某时间段」注册的用户 -->
        <el-date-picker
          v-model="dateRange"
          type="daterange"
          range-separator="至"
          start-placeholder="注册开始日期"
          end-placeholder="注册结束日期"
          value-format="YYYY-MM-DD"
          style="margin-left: 12px"
        />
        <!-- 最后登录时间范围（2026-11-01 新一轮第 46 轮）：查「最近活跃」的用户 -->
        <el-date-picker
          v-model="lastLoginRange"
          type="daterange"
          range-separator="至"
          start-placeholder="最后登录开始"
          end-placeholder="最后登录结束"
          value-format="YYYY-MM-DD"
          style="margin-left: 8px"
        />
        <span class="toolbar-spacer" />
        <span class="toolbar-group toolbar-group--end">
          <span class="result-count" aria-live="polite">共 {{ total }} 名用户 · 第 {{ page }} / {{ pageCount }} 页</span>
          <el-button size="small" :disabled="offset <= 0" @click="prevPage">上一页</el-button>
          <el-button size="small" :disabled="!canGoNext(offset, limit, total)" @click="nextPage">下一页</el-button>
        </span>
        <OffsetCapHint :total="total" :page-size="limit" />
      </div>
      </div>

      <el-table class="data-grid" :data="users" size="small" stripe>
        <el-table-column prop="id" label="ID" width="60" />
        <el-table-column label="昵称" min-width="120">
          <template #default="{ row }">
            {{ row.nickname || '（未命名）' }}
            <el-tag v-if="row.is_guest" size="small" type="info" effect="plain">游客</el-tag>
            <el-tag v-if="suspicious(asRow(row))" size="small" type="warning" effect="dark">需核查</el-tag>
          </template>
        </el-table-column>
        <el-table-column label="状态" width="76">
          <template #default="{ row }">
            <el-tag :type="statusOf(asRow(row)).type" size="small">{{ statusOf(asRow(row)).text }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="max_stage" label="最高关" width="86" />
        <el-table-column prop="power" label="战力" width="90" />
        <el-table-column prop="coin" label="金币" width="94" />
        <el-table-column prop="gem" label="钻石" width="80" />
        <el-table-column label="验真" width="130">
          <!--
            三态而不是「不匹配 > 0 就标红」。
            「未验真」与「验过且一致」都显示 0，但含义完全相反 ——
            把它们都当成「干净」，最不可信的用户反而看起来最干净。
          -->
          <template #default="{ row }">
            <el-tag :type="verifyTag(asRow(row)).type" size="small" effect="plain">
              {{ verifyTag(asRow(row)).text }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="最后登录" width="160">
          <template #default="{ row }">{{ fmtTime(row.last_login_at) }}</template>
        </el-table-column>
        <el-table-column label="操作" width="180" fixed="right">
          <template #default="{ row }">
            <!-- 复制 ID（2026-11-01 新一轮第 86 轮）：贴到工单/群聊 -->
            <el-button size="small" text type="primary" @click="copyUserId(row.id)">复制 ID</el-button>
            <el-button size="small" text @click="openDetail(asRow(row))">详情</el-button>
            <el-button
              v-if="!isReadonly"
              size="small"
              text
              :disabled="grantInFlight.has(asRow(row).id)"
              @click="onGrant(asRow(row))"
            >
              发资源
            </el-button>
            <el-button
              v-if="!isReadonly"
              size="small"
              text
              :type="row.status === 1 ? 'danger' : 'success'"
              @click="row.status === 1 ? onBan(asRow(row)) : onUnban(asRow(row))"
            >
              {{ row.status === 1 ? '封禁' : '解封' }}
            </el-button>
          </template>
        </el-table-column>
        <template #empty>
          <div class="empty-state" role="status" aria-live="polite">
            <div class="empty-state-glyph" aria-hidden="true">◇</div>
            <div class="empty-state-title">{{ emptyText }}</div>
            <p class="empty-state-reason">当前搜索 / 筛选条件下没有用户。清空关键词与筛选即可查看全部玩家。</p>
            <el-button class="empty-state-action" size="small" @click="resetFilters">清空筛选</el-button>
          </div>
        </template>
</el-table>
    </el-card>
  </div>

    <!--
      玩家详情抽屉（2026-10-21 P5-7）。
      此前后台只能看到用户列表的一行 —— 运营要回答的四个问题
      （最近打了什么 / 钱去哪了 / 构筑是什么 / 验真结论）全都得去别处拼 URL。
    -->
    <el-drawer v-model="detailDrawer" title="玩家详情" size="48%">
      <div v-loading="detailLoading">
        <template v-if="detail">
          <el-descriptions :column="2" border size="small">
            <el-descriptions-item label="ID">{{ detail.user.id }}</el-descriptions-item>
            <el-descriptions-item label="昵称">{{ detail.user.nickname || '（未命名）' }}</el-descriptions-item>
            <el-descriptions-item label="最高关卡">{{ detail.user.max_stage }}</el-descriptions-item>
            <el-descriptions-item label="战力">{{ detail.user.power }}</el-descriptions-item>
            <el-descriptions-item label="金币">{{ detail.wallet.coin ?? 0 }}</el-descriptions-item>
            <el-descriptions-item label="钻石">{{ detail.wallet.gem ?? 0 }}</el-descriptions-item>
            <el-descriptions-item label="体力">{{ detail.wallet.energy ?? 0 }}</el-descriptions-item>
            <el-descriptions-item label="钥匙">{{ detail.wallet.keys ?? 0 }}</el-descriptions-item>
            <el-descriptions-item label="验真">{{ detail.user.verify_checked }} / 不匹配 {{ detail.user.verify_mismatched }}</el-descriptions-item>
            <el-descriptions-item label="流水条数">{{ detail.flow_count }}</el-descriptions-item>
          </el-descriptions>
          <!-- 防线信息（2026-10-31 新一轮第 31 轮） -->
          <el-descriptions v-if="detail.defense" :column="2" border size="small" style="margin-top: 8px">
            <el-descriptions-item label="防线名">{{ detail.defense.name || '（未命名）' }}</el-descriptions-item>
            <el-descriptions-item label="战力">{{ detail.defense.power }}</el-descriptions-item>
            <el-descriptions-item label="战绩">{{ detail.defense.wins }} 胜 / {{ detail.defense.losses }} 负</el-descriptions-item>
            <el-descriptions-item label="护盾至">
              {{ detail.defense.shielded_until ? fmtTime(detail.defense.shielded_until) : '无' }}
            </el-descriptions-item>
            <el-descriptions-item label="快照哈希" :span="2">
              <code>{{ detail.defense.snapshot_hash ? detail.defense.snapshot_hash.slice(0, 32) + '…' : '—' }}</code>
            </el-descriptions-item>
          </el-descriptions>

          <div class="section-title">构筑</div>
          <el-descriptions :column="1" border size="small">
            <el-descriptions-item label="出战技能">
              {{ detail.equipped_skills.map((id) => (id > 0 ? '#' + id : '空')).join(' / ') }}
            </el-descriptions-item>
            <el-descriptions-item label="已装配装备">
              {{ detail.equipped_equipment.length ? detail.equipped_equipment.map((id) => '#' + id).join('、') : '（无）' }}
            </el-descriptions-item>
            <el-descriptions-item label="专精节点">
              {{ detail.mastery_nodes.length ? detail.mastery_nodes.join('、') : '（未点亮）' }}
            </el-descriptions-item>
          </el-descriptions>

          <div class="section-title">最近战报</div>
          <el-table :data="detail.recent_battles" size="small" border>
            <el-table-column prop="id" label="ID" width="60" />
            <el-table-column prop="level_id" label="关卡" width="70" />
            <el-table-column label="结果" width="70">
              <template #default="{ row }">{{ row.result === 'win' ? '胜' : '负' }}</template>
            </el-table-column>
            <el-table-column prop="score" label="分数" width="100" />
            <el-table-column prop="kills" label="击杀" width="70" />
            <el-table-column prop="leaked" label="漏怪" width="70" />
            <el-table-column prop="created_at" label="时间" min-width="160">
              <template #default="{ row }">{{ fmtTime(row.created_at) }}</template>
            </el-table-column>
            <template #empty>
              <el-empty description="还没有战报" :image-size="60" />
            </template>
          </el-table>

          <div class="section-title">验真记录</div>
          <el-table :data="detail.verifications" size="small" border>
            <el-table-column prop="battle_id" label="战报" width="80" />
            <el-table-column label="结论" width="90">
              <template #default="{ row }">
                <el-tag :type="row.matched ? 'success' : 'danger'" size="small">
                  {{ row.matched ? '一致' : '不匹配' }}
                </el-tag>
              </template>
            </el-table-column>
            <el-table-column prop="actual_hash" label="上报哈希" min-width="180" />
            <el-table-column prop="created_at" label="时间" min-width="160">
              <template #default="{ row }">{{ fmtTime(row.created_at) }}</template>
            </el-table-column>
            <template #empty>
              <el-empty description="没有验真记录" :image-size="60" />
            </template>
          </el-table>

          <!-- 封禁/解封记录（2026-11-01 新一轮第 58 轮） -->
          <div class="section-title">封禁 / 解封记录</div>
          <el-table :data="detail.ban_records" size="small" border>
            <el-table-column label="动作" width="80">
              <template #default="{ row }">
                <el-tag :type="row.action === 'ban_user' ? 'danger' : 'success'" size="small">
                  {{ row.action === 'ban_user' ? '封禁' : '解封' }}
                </el-tag>
              </template>
            </el-table-column>
            <el-table-column prop="username" label="操作人" width="110" />
            <el-table-column label="原因" min-width="160">
              <template #default="{ row }">{{ reasonText(row.reason) }}</template>
            </el-table-column>
            <el-table-column label="时间" min-width="160">
              <template #default="{ row }">{{ fmtTime(row.created_at) }}</template>
            </el-table-column>
            <template #empty>
              <el-empty description="没有封禁记录" :image-size="60" />
            </template>
          </el-table>

          <!-- 最近钱包流水（2026-11-01 新一轮第 66 轮）：回答「钱去哪了」 -->
          <div class="section-title">
            <span>最近钱包流水</span>
            <!-- 全量导出（2026-11-01 新一轮第 82 轮）：审计资金需要全量明细 -->
            <el-button size="small" text type="primary" @click="onExportUserFlows(detail.user.id)">
              导出全部流水 CSV
            </el-button>
          </div>
          <el-table :data="detail.recent_flows" size="small" border>
            <el-table-column label="货币" width="80">
              <template #default="{ row }">{{ CURRENCY_LABEL[row.currency] ?? row.currency }}</template>
            </el-table-column>
            <el-table-column label="变动" width="100">
              <template #default="{ row }">
                <span :class="row.delta >= 0 ? 'flow-pos' : 'flow-neg'">
                  {{ row.delta >= 0 ? '+' : '' }}{{ row.delta }}
                </span>
              </template>
            </el-table-column>
            <el-table-column prop="balance" label="余额" width="100" />
            <el-table-column label="来源" min-width="120">
              <template #default="{ row }">{{ flowReasonLabel(row.reason) }}</template>
            </el-table-column>
            <el-table-column label="时间" min-width="160">
              <template #default="{ row }">{{ fmtTime(row.created_at) }}</template>
            </el-table-column>
            <template #empty>
              <el-empty description="没有流水记录" :image-size="60" />
            </template>
          </el-table>

          <div class="section-title">账号操作</div>
          <div class="drawer-actions">
            <el-button
              type="danger"
              plain
              :disabled="isReadonly"
              @click="onResetPassword(detail.user)"
            >
              重置密码
            </el-button>
            <span v-if="isReadonly" class="dim">只读账号不可操作</span>
          </div>
        </template>
      </div>
    </el-drawer>
</template>

<style scoped>
/* 页内特有样式；toolbar / muted / drawer-actions / flow-pos / flow-neg
   已收敛到 styles/main.css */
.data-grid .el-table__cell { font-variant-numeric: tabular-nums; }
</style>
