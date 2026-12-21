<script setup lang="ts">
import PageSkeleton from "@/components/PageSkeleton.vue"
import LoadErrorAlert from "@/components/LoadErrorAlert.vue"
import {onMounted, ref, computed, onActivated} from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  fetchLevels,
  updateLevel,
  regenerateLevels,
  fetchLevelWaves,
  updateLevelWaves,
  rebuildLevelWaves,
  type AdminLevelView,
  type AdminLevelWaveView,
  type Spawn,
  type TerrainPlacement,
} from '@/api'
import { useAdminRole } from '@/utils/adminRole'

/** 空态文案（2026-10-21 P5-8）：空表要说清「为什么空」。 */
const emptyText = '没有匹配的关卡'
const loading = ref(false)
// 三态（t242）：加载失败时保留旧数据，在表上方常驻错误条 + 重试；toast 仍作即时反馈。
const loadError = ref('')
const levels = ref<AdminLevelView[]>([])
// 2026-10-21（P5-6）：readonly 账号看不到写入口。
const { isReadonly } = useAdminRole()
const total = ref(0)
const chapter = ref<number | undefined>(undefined)
/**
 * 章节下拉选项从**首次无筛选的全量数据**推导，不硬编码章数。
 * 旧实现写死 `v-for="c in 10"`，而关卡内容实际只有 6 章（levelgen 的
 * Chapters 表）——选「第 7~10 章」必然 0 行，运营以为「该章无数据」，
 * 其实是那个章根本不存在。内容加章后这里自动跟上，不用再改 UI。
 */
const chapterOptions = ref<number[]>([])
/** 全量章节（只有无筛选的拉取才更新它 —— 见 load 里的注释）。 */
const allChapters = ref<number[]>([])
const keyword = ref('')

/** R3 §1B.4：可见 AI 洞察——从当前页关卡通关率找最弱一关（规则引擎，非 LLM）。 */
const aiLevelInsight = computed(() => {
  const rows = levels.value
  if (!rows.length) {
    return {
      headline: '数据不足：当前页没有关卡数据，AI 洞察需要至少一条通关率记录。',
      evidence: '规则引擎 · 基于当前页数据',
      target: null as AdminLevelView | null,
    }
  }
  const worst = rows.reduce((a, b) => (b.clear_rate < a.clear_rate ? b : a))
  return {
    headline: worst.name + '通关率 ' + worst.clear_rate.toFixed(1) + '% 为当前页最低，建议优先复核该关波次难度。',
    evidence: '依据当前页 ' + rows.length + ' 关的通关率分布推算 · 规则引擎 · 基于当前数据',
    target: worst,
  }
})

function aiInsightCta() {
  const target = aiLevelInsight.value.target
  if (target) openWaves(target)
}

function resetFilters() {
  chapter.value = undefined
  keyword.value = ''
  load()
}

// 波次抽屉（可编辑）
const waveDrawer = ref(false)
const waveTarget = ref<AdminLevelView | null>(null)
// 后端读回的 spawns 是 Spawn[]；历史脏数据可能不是数组，normalizeWaves 负责兜底。
const waveRows = ref<AdminLevelWaveView[]>([])
const waveSaving = ref(false)
// 切关/加载中：此时绝不能把上一关残留的波次保存到新关（t25 F1）。
const waveLoading = ref(false)
const waveLoadError = ref('')
// 敌人目录（来自公开的 /config），用于 enemy_id 下拉；拉不到时回退数字输入。
const enemyOptions = ref<Array<{ id: number; name: string }>>([])
// 快速连开不同关卡的波次抽屉时，旧关的慢响应不得覆盖新关的波次列表
let waveReqSeq = 0
// 编辑区锁定：只读、加载中、保存中。加载/保存的响应都会整段回填 waveRows，
// 此间新增/删除的波次与刷怪组会被静默吞掉（t143）—— 必须函数级 fail-closed，
// 不能只靠模板 disabled。
const waveEditingLocked = computed(() => isReadonly.value || waveLoading.value || waveSaving.value)

/** 关卡难度是否在合理区间。低于 1000‰ 表示比基准还简单，高于 4200‰ 已超设计上限。 */
function difficultyTone(d: number): 'success' | 'info' | 'warning' | 'danger' {
  if (d <= 1200) return 'success'
  if (d <= 2400) return 'info'
  if (d <= 3400) return 'warning'
  return 'danger'
}

/** clear_rate 服务端已按百分数下发（clears*100/attempts），这里不要再乘 100 */
function clearRateTone(pct: number): 'success' | 'info' | 'warning' | 'danger' {
  if (pct >= 50) return 'success'
  if (pct >= 25) return 'info'
  if (pct >= 10) return 'warning'
  return 'danger'
}

const TERRAIN_LABEL: Record<string, string> = {
  oil_drum: '油桶',
  tidal_gate: '潮汐闸',
  rotor_vane: '旋转风障',
  collapse_wall: '崩塌掩体',
  charge_tower: '蓄能塔',
}

function terrainText(cfg: unknown): string {
  if (!Array.isArray(cfg) || cfg.length === 0) return '无'
  return (cfg as Array<{ kind: string }>).map((t) => TERRAIN_LABEL[t.kind] ?? t.kind).join('、')
}

// 第 66 轮：快速连续搜索时，旧请求的慢响应不得覆盖新结果。
let loadSeq = 0
async function load() {
  const seq = ++loadSeq
  loading.value = true
  loadError.value = ''
  try {
    const res = await fetchLevels({ chapter: chapter.value, keyword: keyword.value || undefined })
    if (seq !== loadSeq) return
    // 只在**无章节筛选**时从全量推导下拉选项：筛选后 items 只剩该章，
    // 拿它推导会把其它章从下拉里删掉，选项本身就漏了。
    // ⚠️ 2026-10-21（二轮审计 P2-5）：关键词搜索**也会**把下拉选项挤掉 ——
    // 搜索命中的一关可能只在第 1 章，于是 `chapterOptions` 塌成 [1]，
    // 运营再也选不到第 3 章（清空搜索才恢复）。
    //
    // 所以：只要**没有**章节筛选，就从**全量**关卡推导选项，
    // 而不是从（可能已被过滤的）items 推导。
    //
    // ⚠️ 2026-10-21（二轮审计 P2-5）：章节下拉选项**不能**从被过滤过的
    // `res.items` 推导。
    //
    // 搜索「龙」→ 只有关键词命中的关卡（可能都在第 1 章）→
    // 选项塌成 [1] → 运营**再也选不到第 3 章**（清空搜索才恢复）。
    //
    // 修法：只在**无筛选**的那次拉取里更新「全量章节」，之后一直用它。
    if (chapter.value === undefined && !keyword.value) {
      const seen = new Set<number>()
      for (const l of res.items) seen.add(l.chapter)
      allChapters.value = [...seen].sort((a, b) => a - b)
    }
    chapterOptions.value = allChapters.value
    levels.value = res.items
    total.value = res.total
  } catch (e) {
    if (seq !== loadSeq) return
    loadError.value = (e as Error).message
    ElMessage.error(`关卡加载失败：${(e as Error).message}`)
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

async function toggleEnabled(row: AdminLevelView) {
  // t266：写操作必须在函数级 fail-closed（与 t53/t246/t250/t261 同口径）——
  // 模板 v-if 只是隐藏按钮，不能作为唯一守卫。
  if (isReadonly.value) return
  const next = !row.enabled
  // 2026-10-21（P5-2）：停用一关会影响**所有玩家**（他们点进去拿不到关卡数据），
  // 此前一次点击直接生效，唯一的反馈是「已停用」三个字。
  try {
    await ElMessageBox.confirm(
      next
        ? `启用「${row.name}」？该关将重新出现在玩家的选关列表里。`
        : `停用「${row.name}」？所有玩家都将无法进入这一关。`,
      next ? '启用关卡' : '停用关卡',
      { type: next ? 'info' : 'warning', confirmButtonText: next ? '启用' : '停用' },
    )
  } catch {
    return // 取消
  }
  try {
    const res = await updateLevel(row.id, { enabled: next })
    Object.assign(row, res.level)
    ElMessage.success(`${row.name} 已${row.enabled ? '启用' : '停用'}`)
  } catch (e) {
    ElMessage.error((e as Error).message)
  }
}

/**
 * 完整的关卡编辑（2026-10-21 P5-3）。
 *
 * 此前 UI 只有两个可写入口（`base_hp` 与 `enabled`），
 * 而服务端的白名单有 **9** 个键 —— 于是 7 个字段
 * （name / wave_count / difficulty / energy_cost / star_targets /
 *   terrain_config / is_boss）**在界面上根本不存在**。
 *
 * 结果：运营想调「波次数」或「星级门槛」，只能去改数据库。
 * 一个后台不能做的事，就是**不存在的能力**。
 *
 * 之前用 `ElMessageBox.prompt` 逐字段弹窗 —— 一次只能改一个字段，
 * 改 7 个字段要弹 7 次。这里改成**一个对话框改一整行**。
 */
const editOpen = ref(false)
const editSaving = ref(false)
const editRow = ref<AdminLevelView | null>(null)
const editForm = ref({
  name: '',
  // seed 是 64 位 LCG 值：后台契约与玩家侧 seed_str 都用字符串，
  // 用 number 会在 JS 侧失精（实测可到 -7046029255919282421）。
  seed: '',
  base_hp: 0,
  wave_count: 0,
  difficulty: 0,
  energy_cost: 0,
  star_targets: [0, 0, 0] as number[],
  is_boss: false,
})

/** 星级门槛的输入（逗号分隔的三个分数）。 */
const starTargetsText = ref('0, 0, 0')

/** 地形配置的输入（JSON 数组文本）。 */
const terrainEditText = ref('[]')

function openEdit(row: AdminLevelView) {
  editRow.value = row
  editForm.value = {
    name: row.name,
    seed: row.seed,
    base_hp: row.base_hp,
    wave_count: row.wave_count,
    difficulty: row.difficulty,
    energy_cost: row.energy_cost,
    star_targets: [...(row.star_targets ?? [])],
    is_boss: row.is_boss,
  }
  starTargetsText.value = (row.star_targets ?? []).join(', ')
  terrainEditText.value = JSON.stringify(row.terrain_config ?? [], null, 2)
  editOpen.value = true
}

/**
 * 解析星级门槛输入。
 *
 * 三个非负整数（1★/2★/3★ 的分数门槛），逗号或空格分隔。
 * 解析失败**不静默** —— 静默会用空数组提交，服务端整单拒绝，
 * 而运营看到的是一句与输入无关的 400。
 */
function parseStarTargets(text: string): number[] | null {
  const parts = text
    .split(/[,，\s]+/)
    .map((x) => x.trim())
    .filter(Boolean)
  if (parts.length !== 3) return null
  const nums: number[] = []
  for (const p of parts) {
    if (!/^\d+$/.test(p)) return null
    nums.push(Number(p))
  }
  return nums
}

/**
 * 解析种子输入：必须是十进制 int64 字符串。
 *
 * 不做 Number(s) 再回写：64 位 LCG 值超过 2^53，Number 会静默改写最后几位，
 * 运营看到「保存成功」而库里是另一个种子。所以用 BigInt 只做范围校验，
 * 原字符串原样提交。
 */
function parseSeed(text: string): string | null {
  const s = text.trim()
  if (!/^-?\d+$/.test(s)) return null
  const n = BigInt(s)
  if (n < -(1n << 63n) || n > (1n << 63n) - 1n) return null
  return s
}

/** 解析地形配置输入：必须是对象数组（与服务端形状校验一致）。 */
function parseTerrainConfig(text: string): TerrainPlacement[] | null {
  let v: unknown
  try {
    v = JSON.parse(text)
  } catch {
    return null
  }
  if (!Array.isArray(v)) return null
  for (const e of v) {
    if (e === null || typeof e !== 'object' || Array.isArray(e)) return null
    const o = e as Record<string, unknown>
    if (typeof o.kind !== 'string' || o.kind === '') return null
    for (const k of ['x', 'y', 'param']) {
      if (typeof o[k] !== 'number' || !Number.isFinite(o[k] as number)) return null
    }
  }
  return v as TerrainPlacement[]
}

async function submitEdit() {
  if (isReadonly.value) return
  if (editSaving.value || !editRow.value) return
  const stars = parseStarTargets(starTargetsText.value)
  if (!stars) {
    ElMessage.error('星级门槛格式应为三个非负整数（如 1000, 5000, 12000）')
    return
  }
  const seed = parseSeed(editForm.value.seed)
  if (seed === null) {
    ElMessage.error('种子必须是十进制 int64 字符串（-9223372036854775808..9223372036854775807）')
    return
  }
  const terrain = parseTerrainConfig(terrainEditText.value)
  if (terrain === null) {
    ElMessage.error('地形配置必须是 JSON 对象数组，例如 [{"kind":"oil_drum","x":600,"y":600}]')
    return
  }
  if (editForm.value.base_hp <= 0) {
    ElMessage.error('防线血量必须是正整数')
    return
  }
  if (editForm.value.wave_count < 1 || editForm.value.wave_count > 50) {
    ElMessage.error('波次数必须在 1..50')
    return
  }
  if (editForm.value.difficulty <= 0) {
    ElMessage.error('难度系数必须是正整数')
    return
  }
  if (editForm.value.energy_cost < 0 || editForm.value.energy_cost > 100) {
    ElMessage.error('体力消耗必须在 0..100')
    return
  }
  editSaving.value = true
  try {
    const res = await updateLevel(editRow.value.id, {
      name: editForm.value.name.trim() || editRow.value.name,
      seed,
      base_hp: editForm.value.base_hp,
      wave_count: editForm.value.wave_count,
      difficulty: editForm.value.difficulty,
      energy_cost: editForm.value.energy_cost,
      star_targets: stars,
      terrain_config: terrain,
      is_boss: editForm.value.is_boss,
    })
    Object.assign(editRow.value, res.level)
    editOpen.value = false
    // 表权威（2026-12-15 产品拍板 (a)）：写后即失效玩家侧缓存，下一次刷新生效
    ElMessage.success('已保存，玩家侧下次刷新生效')
    // 关键词筛选是服务端按名称匹配：改名后这一行可能已不在结果集里。
    // 原地 assign 会让筛选结果名不副实，有筛选时按当前条件重拉。
    if (keyword.value) await load()
  } catch (e) {
    ElMessage.error((e as Error).message)
  } finally {
    editSaving.value = false
  }
}


async function onRegen() {
  if (isReadonly.value) return
  try {
    await ElMessageBox.confirm(
      '重新生成会用当前生成器覆盖全部 100 关的波次与难度（自定义的防线血量会保留）。确认？',
      '重新生成关卡',
      { type: 'warning' },
    )
  } catch {
    return
  }
  try {
    const res = await regenerateLevels()
    ElMessage.success(`已重新生成 ${res.generated} 关`)
    await load()
  } catch (e) {
    ElMessage.error((e as Error).message)
  }
}

/**
 * 把后端读回的波次归一化成可编辑形状。
 *
 * 历史脏数据里 spawns 可能是非数组（此前只读抽屉显示「—」），
 * 编辑态不能让它变成 undefined 崩掉 v-for —— 统一成 Spawn[]。
 * wave_index 原样保留（GET 契约保证 0..n-1 连续唯一）；重排只在
 * 增删波次时由 reindexWaves 做，这里不动它，避免无谓改动既有顺序。
 */
function normalizeWaves(waves: AdminLevelWaveView[]): AdminLevelWaveView[] {
  return (waves ?? []).map((w) => ({
    wave_index: w.wave_index,
    spawns: Array.isArray(w.spawns)
      ? w.spawns.map((s) => ({
          enemy_id: Number(s.enemy_id) || 0,
          count: Number(s.count) || 1,
          interval: Number(s.interval) || 0,
          delay: Number(s.delay) || 0,
        }))
      : [],
  }))
}

/** 重新编号 0..n-1（增删波次后调用）。 */
function reindexWaves() {
  waveRows.value = waveRows.value.map((w, i) => ({ ...w, wave_index: i }))
}

/** 敌人目录：/config 是公开端点（无需管理员令牌），失败无声降级为数字输入。 */
async function loadEnemyOptions() {
  if (enemyOptions.value.length) return
  try {
    const { api } = await import('@/api/client')
    const cfg = await api.get<{ enemies: Array<{ id: number; name: string }> }>('/config', { auth: false })
    enemyOptions.value = (cfg.enemies ?? [])
      .filter((e) => Number.isFinite(e.id))
      .map((e) => ({ id: e.id, name: e.name || `#${e.id}` }))
  } catch {
    // 文档站配置拉不到不影响波次编辑，enemy_id 仍有数字输入兜底。
    enemyOptions.value = []
  }
}

async function openWaves(row: AdminLevelView) {
  const seq = ++waveReqSeq
  waveTarget.value = row
  waveDrawer.value = true
  // 先清空再加载：旧响应没回来就切关时，抽屉里不能还留着上一关的波次，
  // 更不能让「保存」把它们写到新关。
  waveRows.value = []
  waveLoading.value = true
  waveLoadError.value = ''
  loadEnemyOptions()
  try {
    const res = await fetchLevelWaves(row.id)
    if (seq !== waveReqSeq) return
    waveRows.value = normalizeWaves(res.waves)
  } catch (e) {
    if (seq !== waveReqSeq) return
    waveLoadError.value = (e as Error).message
    ElMessage.error((e as Error).message)
  } finally {
    if (seq === waveReqSeq) waveLoading.value = false
  }
}

/** 波次抽屉的错误条重试：只在仍有关卡目标时重开，避免空参数把抽屉清空。 */
function retryWaves() {
  if (waveTarget.value) openWaves(waveTarget.value)
}

function addWave() {
  if (waveEditingLocked.value) return
  if (waveRows.value.length >= 50) {
    ElMessage.warning('最多 50 波')
    return
  }
  waveRows.value.push({
    wave_index: waveRows.value.length,
    spawns: [{ enemy_id: enemyOptions.value[0]?.id ?? 0, count: 1, interval: 800, delay: 0 }],
  })
  reindexWaves()
}

function removeWave(index: number) {
  if (waveEditingLocked.value) return
  waveRows.value.splice(index, 1)
  reindexWaves()
}

function addSpawn(wave: AdminLevelWaveView) {
  if (waveEditingLocked.value) return
  wave.spawns.push({ enemy_id: enemyOptions.value[0]?.id ?? 0, count: 1, interval: 800, delay: 0 })
}

function removeSpawn(wave: AdminLevelWaveView, index: number) {
  if (waveEditingLocked.value) return
  wave.spawns.splice(index, 1)
}

/** 保存整关波次：成功用响应回填，失败原样展示后端错误文案。 */
async function saveWaves() {
  // 写操作必须在函数级 fail-closed：与 rebuildWavesFromGenerator 同口径，
  // 不能只靠模板 v-if 隐藏按钮（程序化触发/状态竞态重渲染会绕过界面）。
  if (isReadonly.value || waveSaving.value || waveLoading.value || !waveTarget.value) return
  waveSaving.value = true
  try {
    const res = await updateLevelWaves(waveTarget.value.id, waveRows.value)
    waveRows.value = normalizeWaves(res.waves)
    // 同步列表行的 wave_count，避免运营保存后列表仍显示旧波次数。
    const row = levels.value.find((l) => l.id === waveTarget.value!.id)
    if (row) row.wave_count = waveRows.value.length
    ElMessage.success('波次已保存，玩家侧下次刷新生效')
  } catch (e) {
    // ApiError.message 就是后端 {error:{message}} 里的校验说明（哪一波哪一组），
    // 必须原样展示 —— 吞成「保存失败」等于把定位信息扔掉。
    ElMessage.error((e as Error).message)
  } finally {
    waveSaving.value = false
  }
}

/**
 * 从生成器重建当前关卡的波次（Popconfirm 确认后调用）。
 *
 * 与整库「重新生成」不同：只覆盖这一关，运营改坏的其它关不受影响。
 * 成功用响应回填编辑区，并同步列表行的 wave_count。
 */
async function rebuildWavesFromGenerator() {
  if (isReadonly.value || waveSaving.value || waveLoading.value || !waveTarget.value) return
  waveSaving.value = true
  try {
    const res = await rebuildLevelWaves(waveTarget.value.id)
    waveRows.value = normalizeWaves(res.waves)
    const row = levels.value.find((l) => l.id === waveTarget.value!.id)
    if (row) row.wave_count = waveRows.value.length
    ElMessage.success('已按生成器重建波次，玩家侧下次刷新生效')
  } catch (e) {
    ElMessage.error((e as Error).message)
  } finally {
    waveSaving.value = false
  }
}

/** 把 spawns 摊平成可读文本（表头预览用）。 */
function spawnText(spawns: unknown): string {
  if (!Array.isArray(spawns) || spawns.length === 0) return '—'
  return (spawns as Spawn[])
    .map((s) => `#${s.enemy_id}×${s.count}（间隔 ${s.interval}ms，延迟 ${s.delay}ms）`)
    .join('；')
}

onMounted(load)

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
 * 它不能直接传给形参是 `AdminLevel` 的函数（TS2345），所以在调用点集中断言一次。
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
const asRow = (r: unknown) => r as AdminLevelView
</script>

<template>
  <div class="page">
    <PageSkeleton v-if="loading" />
    <div class="page-header">
      <div class="page-heading">
        <div class="page-title">关卡配置</div>
      <p class="page-subtitle">
        100 关由种子化生成器产出，<strong>难度必须全局单调</strong>（1000‰ → 4200‰）。
        若出现断崖，说明生成器的章节边界算错了 —— 这会让玩家在某一关突然卡死。
      </p>
      <p class="page-subtitle">
        <strong>本页编辑写入 `levels` 表，保存后即生效。</strong>
        玩家侧关卡详情与 /config 摘要都来自该表，写入后服务端缓存立即失效；
        回执里 `applied_to_players` 为 true。波次由生成器派生、后台只读。
      </p>
      </div>
    </div>

    <div class="section-kicker">
      <span class="section-kicker-cn">关卡配置 · 关卡总览</span>
      <span class="section-kicker-en">LEVEL CONFIGURATION / OVERVIEW</span>
    </div>

    <section class="ai-insight" aria-label="AI 关卡洞察">
      <span class="ai-badge">AI</span>
      <div class="ai-insight-body">
        <div class="ai-insight-title">AI 关卡洞察 · 规则引擎 · 基于当前数据</div>
        <div class="ai-insight-headline">{{ aiLevelInsight.headline }}</div>
        <div class="ai-insight-evidence">{{ aiLevelInsight.evidence }}</div>
      </div>
      <el-button v-if="aiLevelInsight.target" class="ai-insight-cta" size="small" type="primary" plain @click="aiInsightCta">查看该关波次</el-button>
    </section>

    <div class="kpi-strip">
      <div class="kpi-main"><div class="kpi-label">关卡总数</div><div class="kpi-value">{{ total }}</div></div>
      <div class="kpi-main"><div class="kpi-label">当前页章节</div><div class="kpi-value">{{ chapterOptions.length }}</div></div>
      <div class="kpi-sub-card"><div class="kpi-label">筛选结果</div><div class="kpi-value">{{ levels.length }}</div></div>
      <div class="kpi-sub-card"><div class="kpi-label">当前章节</div><div class="kpi-value">{{ chapter ?? '全部' }}</div></div>
    </div>

    <el-card shadow="never">
      <div class="filter-bar">
      <div class="toolbar">
        <el-select v-model="chapter" placeholder="全部章节" clearable style="width: 140px" @change="load">
          <el-option v-for="c in chapterOptions" :key="c" :label="`第 ${c} 章`" :value="c" />
        </el-select>
        <el-input
          v-model="keyword"
          placeholder="按名称搜索"
          clearable
          style="width: 220px"
          @keyup.enter="load"
        />
        <el-button @click="load">查询</el-button>
        <el-button v-if="!isReadonly" type="warning" plain @click="onRegen">重新生成 100 关</el-button>
        <span class="toolbar-spacer" />
        <span class="result-count" aria-live="polite">共 {{ total }} 关</span>
      </div>
      </div>

      <LoadErrorAlert :error="loadError" what="关卡列表" @retry="load" />
      <div v-if="total > levels.length" class="truncation-hint" role="status">
        仅显示前 {{ levels.length }} 条，共 {{ total }} 关；请用章节或名称筛选缩小范围。
      </div>
      <el-table class="data-grid" :data="levels" size="small" stripe>
        <el-table-column prop="id" label="ID" width="60" />
        <el-table-column prop="chapter" label="章节" width="64" />
        <el-table-column prop="name" label="名称" min-width="150" />
        <el-table-column label="难度" width="110">
          <template #default="{ row }">
            <el-tag :type="difficultyTone(row.difficulty)" size="small">
              {{ row.difficulty }}‰
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="base_hp" label="防线血量" width="100" />
        <el-table-column prop="wave_count" label="波次" width="70" />
        <el-table-column prop="energy_cost" label="体力" width="70" />
        <el-table-column label="地形" min-width="140">
          <template #default="{ row }">
            <span :class="{ muted: terrainText(row.terrain_config) === '无' }">
              {{ terrainText(row.terrain_config) }}
            </span>
          </template>
        </el-table-column>
        <el-table-column label="通关率" width="100">
          <template #default="{ row }">
            <el-tag :type="clearRateTone(row.clear_rate)" size="small">
              {{ row.clear_rate.toFixed(1) }}%
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="avg_wave" label="平均波次" width="90" />
        <el-table-column label="状态" width="80">
          <template #default="{ row }">
            <el-tag :type="row.enabled ? 'success' : 'info'" size="small">
              {{ row.enabled ? '启用' : '停用' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="操作" width="150" fixed="right">
          <template #default="{ row }">
            <el-button size="small" text @click="openWaves(asRow(row))">波次</el-button>
            <el-button v-if="!isReadonly" size="small" text @click="openEdit(asRow(row))">编辑</el-button>
            <el-button v-if="!isReadonly" size="small" text @click="toggleEnabled(asRow(row))">
              {{ row.enabled ? '停用' : '启用' }}
            </el-button>
          </template>
        </el-table-column>
        <template #empty>
          <div class="empty-state" role="status" aria-live="polite">
            <div class="empty-state-glyph" aria-hidden="true">◇</div>
            <div class="empty-state-title">{{ emptyText }}</div>
            <p class="empty-state-reason">当前筛选条件下没有匹配的关卡。可清空章节与关键词后再查，或确认关卡已经生成。</p>
            <el-button class="empty-state-action" size="small" @click="resetFilters">清空筛选</el-button>
          </div>
        </template>
</el-table>
    </el-card>

    <!--
      完整的关卡编辑对话框（2026-10-21 P5-3）。
      服务端白名单有 10 个键（t483 起含 seed）：
      此前界面只有 2 个入口，另 7 个字段在后台**根本不存在**；
      t483 又补上 seed 与地形配置编辑。
    -->
    <el-dialog v-model="editOpen" title="编辑关卡" width="520px">
      <el-form label-width="110px" size="small">
        <el-form-item label="名称">
          <el-input v-model="editForm.name" placeholder="关卡名" />
        </el-form-item>
        <el-form-item label="种子">
          <el-input v-model="editForm.seed" placeholder="十进制 int64，如 1234567890123456789" />
          <div class="muted" style="font-size: 12px; margin-top: 4px">
            64 位 LCG 值，必须用字符串（JS number 会失精）。0 表示回退生成器值。
          </div>
        </el-form-item>
        <el-form-item label="防线血量">
          <el-input-number v-model="editForm.base_hp" :min="1" :max="9999999" />
        </el-form-item>
        <el-form-item label="波次数">
          <el-input-number v-model="editForm.wave_count" :min="1" :max="50" />
        </el-form-item>
        <el-form-item label="难度系数">
          <el-input-number v-model="editForm.difficulty" :min="1" :max="9999" />
        </el-form-item>
        <el-form-item label="体力消耗">
          <el-input-number v-model="editForm.energy_cost" :min="0" :max="100" />
        </el-form-item>
        <el-form-item label="星级门槛">
          <el-input v-model="starTargetsText" placeholder="1★, 2★, 3★ 的分数门槛" />
          <div class="muted" style="font-size: 12px; margin-top: 4px">
            三个非负整数，逗号分隔。例如 <code>1000, 5000, 12000</code>
          </div>
        </el-form-item>
        <el-form-item label="地形配置">
          <el-input
            v-model="terrainEditText"
            type="textarea"
            :rows="4"
            placeholder='[{"kind":"oil_drum","x":600,"y":600,"param":50}]'
          />
          <div class="muted" style="font-size: 12px; margin-top: 4px">
            JSON 对象数组；空数组表示无地形（保存前会校验）。
          </div>
        </el-form-item>
        <el-form-item label="BOSS 关">
          <el-switch v-model="editForm.is_boss" />
        </el-form-item>
      </el-form>
      <el-alert
        type="warning"
        :closable="false"
        show-icon
        title="这些修改写入关卡表，保存后对玩家生效"
        description="玩家侧关卡详情与 /config 摘要读取本表；保存后缓存立即失效，玩家下次刷新即可拿到新值。" class="mb-1"
      />
      <template #footer>
        <el-button @click="editOpen = false">取消</el-button>
        <el-button type="primary" :loading="editSaving" @click="submitEdit">保存</el-button>
      </template>
    </el-dialog>

    <el-drawer v-model="waveDrawer" :title="`${waveTarget?.name ?? ''} · 波次编排`" size="46%">
      <LoadErrorAlert :error="waveLoadError" what="波次列表" @retry="retryWaves" />
      <div class="wave-toolbar">
        <el-button size="small" type="primary" plain :disabled="waveEditingLocked || waveRows.length >= 50" @click="addWave">+ 新增波次</el-button>
        <el-popconfirm
          v-if="!isReadonly"
          title="会用生成器覆盖当前波次，当前编辑内容将丢失。确认？"
          confirm-button-text="重建"
          cancel-button-text="取消"
          width="260"
          @confirm="rebuildWavesFromGenerator"
        >
          <template #reference>
            <el-button size="small" type="warning" plain :disabled="waveLoading || waveSaving">从生成器重建</el-button>
          </template>
        </el-popconfirm>
        <span class="wave-hint">共 {{ waveRows.length }} 波 · 索引自动连续（0..n-1）· 最多 50 波</span>
      </div>
      <div v-if="waveRows.length === 0" class="wave-empty">
        <el-empty :description="waveLoading ? '加载中…' : emptyText" :image-size="60" />
        <el-button size="small" type="primary" plain :disabled="waveEditingLocked" @click="addWave">添加第一波</el-button>
      </div>
      <div v-for="(wave, wi) in waveRows" :key="wi" class="wave-card">
        <div class="wave-card-head">
          <strong>第 {{ wave.wave_index }} 波</strong>
          <el-button size="small" type="danger" plain :disabled="waveEditingLocked" @click="removeWave(wi)">删除本波</el-button>
        </div>
        <div v-for="(spawn, si) in wave.spawns" :key="si" class="wave-spawn-row">
          <el-select
            v-if="enemyOptions.length"
            v-model="spawn.enemy_id"
            size="small"
            filterable
            placeholder="选择敌人"
            class="wave-enemy-select"
            :disabled="waveEditingLocked"
          >
            <el-option v-for="e in enemyOptions" :key="e.id" :label="`#${e.id} ${e.name}`" :value="e.id" />
          </el-select>
          <el-input-number v-else v-model="spawn.enemy_id" size="small" :min="1" controls-position="right" :disabled="waveEditingLocked" />
          <span v-if="!enemyOptions.length" class="wave-hint">敌人目录暂不可用，请输入 enemy_id</span>
          <el-input-number v-model="spawn.count" size="small" :min="1" :max="1000" controls-position="right" :disabled="waveEditingLocked" />
          <span class="wave-hint">×数量</span>
          <el-input-number v-model="spawn.interval" size="small" :min="0" :max="60000" controls-position="right" :disabled="waveEditingLocked" />
          <span class="wave-hint">间隔ms</span>
          <el-input-number v-model="spawn.delay" size="small" :min="0" :max="600000" controls-position="right" :disabled="waveEditingLocked" />
          <span class="wave-hint">延迟ms</span>
          <el-button size="small" text type="danger" :disabled="waveEditingLocked || wave.spawns.length <= 1" @click="removeSpawn(wave, si)">删除组</el-button>
        </div>
        <div class="wave-card-foot">
          <el-button size="small" text type="primary" :disabled="waveEditingLocked" @click="addSpawn(wave)">+ 添加刷怪组</el-button>
          <span class="wave-hint">{{ spawnText(wave.spawns) }}</span>
        </div>
      </div>
      <template #footer>
        <el-button @click="waveDrawer = false">关闭</el-button>
        <el-button v-if="!isReadonly" type="primary" :loading="waveSaving" :disabled="waveLoading" @click="saveWaves">保存波次</el-button>
      </template>
    </el-drawer>
  </div>
</template>

<style scoped>
/* 页内特有样式；toolbar / muted 已收敛到 styles/main.css */
.data-grid .el-table__cell { font-variant-numeric: tabular-nums; }
.wave-toolbar { display: flex; align-items: center; gap: 12px; margin-bottom: 12px; }
.wave-hint { color: var(--el-text-color-secondary); font-size: 12px; }
.wave-empty { display: flex; flex-direction: column; align-items: center; gap: 8px; }
.wave-card { border: 1px solid var(--el-border-color); border-radius: 6px; padding: 10px 12px; margin-bottom: 10px; }
.wave-card-head { display: flex; align-items: center; justify-content: space-between; margin-bottom: 8px; }
.wave-spawn-row { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; padding: 6px 0; border-top: 1px dashed var(--el-border-color-lighter); }
.wave-enemy-select { width: 180px; }
.wave-card-foot { display: flex; align-items: center; gap: 12px; margin-top: 4px; }
.truncation-hint { color: var(--el-text-color-secondary); background: var(--el-color-warning-light-9); border: 1px solid var(--el-color-warning-light-7); border-radius: 4px; padding: 6px 10px; margin-bottom: 10px; font-size: 12px; }
</style>
