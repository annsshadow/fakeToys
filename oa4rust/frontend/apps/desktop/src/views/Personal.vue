<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="personal-view page-shell" data-testid="personal-business-view">
    <header class="view-header o2-card personal-header" data-testid="personal-header">
      <h1>个人中心</h1>
      <p class="subtitle">完善资料，让协作更顺畅 · 维护个人资料、账户安全与授权委托</p>
    </header>

    <section class="profile-overview modern-section o2-card" data-testid="personal-profile">
      <h2 class="section-title modern-section-title">我的资料</h2>
      <div class="avatar-section">
        <div class="avatar-large" data-testid="personal-avatar">{{ user?.name?.charAt(0) || 'U' }}</div>
        <div class="avatar-actions">
          <label class="upload-btn modern-btn primary">
            {{ avatarSaving ? '上传中...' : '📷 更换头像' }}
            <input type="file" accept="image/*" class="hidden-input" :disabled="avatarSaving" @change="handleAvatarUpload" aria-label="更换头像" />
          </label>
        </div>
      </div>
      <ul class="profile-info">
        <li class="info-row"><span class="info-label">姓名</span><span class="info-value">{{ user?.name || '—' }}</span></li>
        <li class="info-row"><span class="info-label">唯一标识</span><span class="info-value mono">{{ user?.unique || '—' }}</span></li>
        <li class="info-row"><span class="info-label">手机</span><span class="info-value">{{ user?.mobile || '未设置' }}</span></li>
        <li class="info-row"><span class="info-label">邮箱</span><span class="info-value">{{ user?.email || '未设置' }}</span></li>
      </ul>
      <div class="profile-edit" data-testid="personal-profile-edit">
        <button v-if="!profileEditing" type="button" class="save-btn modern-btn ghost" @click="startProfileEdit">编辑资料</button>
        <form v-else class="profile-form" @submit.prevent="saveProfile">
          <div class="form-group">
            <label for="profileName">姓名</label>
            <input id="profileName" v-model="profileForm.name" class="form-input" autocomplete="name" placeholder="请输入姓名" />
          </div>
          <div class="form-group">
            <label for="profileMobile">手机</label>
            <input id="profileMobile" v-model="profileForm.mobile" class="form-input" inputmode="tel" autocomplete="tel" placeholder="未设置" />
          </div>
          <div class="form-group">
            <label for="profileEmail">邮箱</label>
            <input id="profileEmail" v-model="profileForm.email" class="form-input" type="email" autocomplete="email" placeholder="未设置" />
          </div>
          <p v-if="profileWarnings.length" class="form-hint" role="status">{{ profileWarnings.join('；') }}</p>
          <div v-if="profileError" class="error-msg" data-oa-field-error>{{ profileError }}</div>
          <div class="profile-actions">
            <button type="submit" class="save-btn modern-btn primary" :disabled="profileSaving">{{ profileSaving ? '保存中...' : '保存资料' }}</button>
            <button type="button" class="save-btn ghost" :disabled="profileSaving" @click="cancelProfileEdit">取消</button>
          </div>
        </form>
        <p v-if="profileNotice" class="form-hint" role="status">{{ profileNotice }}</p>
      </div>
    </section>

    <section class="pwd-card modern-section o2-card" data-testid="personal-password">
      <h2 class="section-title modern-section-title">修改密码</h2>
      <form class="pwd-form" @submit.prevent="savePassword">
        <div class="form-group">
          <label for="oldPwd">当前密码</label>
          <input id="oldPwd" v-model="pwdForm.oldPassword" type="password" class="form-input" autocomplete="current-password" placeholder="请输入当前密码" />
        </div>
        <div class="form-row">
          <div class="form-group">
            <label for="newPwd">新密码</label>
            <p class="form-hint" role="note" data-testid="personal-password-hint">新密码需为 6-64 位，且同时包含字母和数字。</p>
            <input id="newPwd" v-model="pwdForm.newPassword" type="password" class="form-input" autocomplete="new-password" placeholder="6-64 位，含字母和数字" />
          </div>
          <div class="form-group">
            <label for="confirmPwd">确认密码</label>
            <input id="confirmPwd" v-model="pwdForm.confirmPassword" type="password" class="form-input" autocomplete="new-password" placeholder="请再次输入" />
          </div>
        </div>
        <div v-if="pwdError" class="error-msg" data-oa-field-error>{{ pwdError }}</div>
        <button type="submit" class="save-btn modern-btn primary" :disabled="pwdSaving">{{ pwdSaving ? '保存中...' : '保存修改' }}</button>
      </form>
    </section>

    <section class="sig-card modern-section o2-card" data-testid="personal-signature">
      <h2 class="section-title modern-section-title">个人签名</h2>
      <form @submit.prevent="saveSignature">
        <textarea v-model="signature" class="form-textarea" rows="3" placeholder="设置您的个性签名..." maxlength="200" aria-label="个人签名" />
        <ListLoadError v-if="sigLoadError" mode="banner" :message="sigLoadError" @retry="() => void refetchSig()" />
        <div class="char-count">{{ signature.length }}/200</div>
        <button type="submit" class="save-btn modern-btn primary">保存签名</button>
      </form>
      <div v-if="sigManagers.length" class="sig-mgr-list">
        <span v-for="sm in sigManagers" :key="sm.id" class="sig-mgr-chip modern-chip">{{ sm.personName || sm.name || sm.id }}</span>
      </div>
    </section>

    <section class="auth-card modern-section o2-card" data-testid="personal-security">
      <h2 class="section-title modern-section-title">账户安全与绑定</h2>
      <ul class="auth-info">
        <li v-if="authMetaText" class="auth-note">{{ authMetaText }}</li>
        <li v-if="authOAuthText" class="auth-note">{{ authOAuthText }}</li>
        <li v-if="authDetailText" class="auth-note">{{ authDetailText }}</li>
        <li v-if="personalExtraText" class="muted">{{ personalExtraText }}</li>
      </ul>
      <p v-if="!authMetaText && !authOAuthText && !authDetailText && !personalExtraText" class="muted modern-empty">账户安全信息暂无更新</p>
    </section>

    <section class="emp-card modern-section o2-card" data-testid="personal-empower">
      <h2 class="section-title modern-section-title">授权委托</h2>
      <div class="emp-tabs" role="tablist" aria-label="授权范围">
        <button class="emp-tab" role="tab" :aria-selected="empScope==='mine'" :class="{on:empScope==='mine'}" @click="loadEmpower('mine')">我发出的（{{ empMineTotal ?? '—' }}）</button>
        <button class="emp-tab" role="tab" :aria-selected="empScope==='to'" :class="{on:empScope==='to'}" @click="loadEmpower('to')">授权给我（{{ empToTotal ?? '—' }}）</button>
      </div>
      <ListLoadError v-if="(empScope==='mine'?empMine:empTo).length > 0 && empError" mode="banner" :message="empError" @retry="loadEmpower(empScope)" />
      <div v-if="empActiveTotal !== null && empActiveTotal > empActiveList.length" class="emp-note">
        当前显示前 {{ empActiveList.length }} 条（共 {{ empActiveTotal }} 条）
      </div>
      <ListLoadError v-else-if="(empScope==='mine'?empMine:empTo).length===0 && empError" mode="empty" :message="empError" @retry="loadEmpower(empScope)" />
      <div v-else-if="(empScope==='mine'?empMine:empTo).length===0" class="emp-empty modern-empty">暂无授权记录</div>
      <ul v-else class="emp-list modern-grid">
        <li v-for="e in (empScope==='mine'?empMine:empTo)" :key="e.id" class="emp-item o2-card">
          <div class="emp-info"><span class="emp-name">{{ e.person_name || e.personName || e.toName || e.fromName || '未知用户' }}</span><span class="emp-status modern-chip" :class="e.enabled!==false?'on':'off'">{{ e.enabled!==false?'启用':'禁用' }}</span></div>
          <div v-if="empScope==='mine'" class="emp-acts">
            <button class="emp-btn" @click="toggleEmpower(e, true)">启用</button>
            <button class="emp-btn" @click="toggleEmpower(e, false)">禁用</button>
          </div>
        </li>
      </ul>
    </section>
    <LocalPromptHost />
  </div>
</template>

<script setup lang="ts">
import { LocalPromptHost } from '../utils/localPrompt'
import { api } from '@oa4rust/sdk'
import { useSession } from '@oa4rust/sdk/vue'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, onMounted, ref, watch } from 'vue'
import { toast } from '../utils/toast'
import { unwrapPage } from '../utils/pageEnvelope'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import ListLoadError from './ListLoadError.vue'
import { describeListError } from './listQuery'

const session = useSession()
const user = computed(() => session.state.user ?? null)

const pwdForm = ref({ oldPassword: '', newPassword: '', confirmPassword: '' })
const pwdError = ref('')
const pwdSaving = ref(false)
const avatarSaving = ref(false)

const signature = ref('')

// 加载签名（t976：error 不再丢弃——失败时显式报错并给重试入口，不与「没设置签名」混成同一种空态）
const { data: sigData, error: sigError, refetch: refetchSig } = useQuery({
  queryKey: ['personal', 'signature'],
  queryFn: async () => {
    const resp = await api.get('/person/signature/list')
    // R328 D2: list 返回 {data:{signatures:[{value}]}}，旧代码只解一层且取错字段
    const sigs = ((resp as any)?.data?.signatures ?? []) as Array<{ value: string }>
    return sigs[0]?.value ?? ''
  },
})
const sigLoadError = computed(() => (sigError.value ? describeListError('签名加载失败', sigError.value) : ''))
// R328 D2: query 异步返回后必须响应式同步，setup 期一次性赋值会永远拿到 undefined 导致 textarea 回空
watch(
  sigData,
  (v) => {
    signature.value = v ?? ''
  },
  { immediate: true },
)

// 个人资料自助编辑：读 /personal/info 取原始值，写 PUT /personal/update（只提交改动字段）。
const profileQuery = useQuery({
  queryKey: ['personal', 'info'],
  queryFn: async () => {
    const resp = await api.get('/personal/info')
    // ActionResult 信封：{ type, data }；兼容后端直接回对象的旧形状。
    const body = resp as any
    const info = body?.data ?? body ?? {}
    return {
      name: (info.name ?? '') as string,
      mobile: (info.mobile ?? '') as string,
      email: (info.email ?? '') as string,
    }
  },
})
const queryClient = useQueryClient()
const profileEditing = ref(false)
const profileSaving = ref(false)
const profileError = ref('')
const profileNotice = ref('')
const profileForm = ref({ name: '', mobile: '', email: '' })
// 校验只做提示、不阻断保存：手机非空时形如 11 位数字，邮箱非空时含 @。
const profileWarnings = computed(() => {
  const warnings: string[] = []
  const mobile = profileForm.value.mobile.trim()
  if (mobile && !/^\d{11}$/.test(mobile)) warnings.push('手机号通常为 11 位数字')
  const email = profileForm.value.email.trim()
  if (email && !email.includes('@')) warnings.push('邮箱通常包含 @')
  return warnings
})
function startProfileEdit(): void {
  const info = profileQuery.data.value ?? { name: '', mobile: '', email: '' }
  profileForm.value = { name: info.name ?? '', mobile: info.mobile ?? '', email: info.email ?? '' }
  profileError.value = ''
  profileNotice.value = ''
  profileEditing.value = true
}
function cancelProfileEdit(): void {
  profileEditing.value = false
  profileError.value = ''
  profileNotice.value = ''
}
// 只收集被改动的字段：后端 Option 语义是「未提供则保留」，把未改字段也发过去会覆盖原值。
function dirtyProfileFields(): Record<string, string> {
  const original = profileQuery.data.value ?? { name: '', mobile: '', email: '' }
  const patch: Record<string, string> = {}
  const name = profileForm.value.name.trim()
  if (name !== (original.name ?? '')) patch.name = name
  const mobile = profileForm.value.mobile.trim()
  if (mobile !== (original.mobile ?? '')) patch.mobile = mobile
  const email = profileForm.value.email.trim()
  if (email !== (original.email ?? '')) patch.email = email
  return patch
}
async function saveProfile(): Promise<void> {
  if (profileSaving.value) return
  profileError.value = ''
  profileNotice.value = ''
  const patch = dirtyProfileFields()
  if (Object.keys(patch).length === 0) {
    profileError.value = '没有改动需要保存'
    return
  }
  profileSaving.value = true
  try {
    const resp: any = await api.put('/personal/update', patch)
    // R328 D1 先例：HTTP 200 也可能带业务错误信封，不得进入成功分支。
    if (resp?.type === 'error') {
      profileError.value = resp?.message ?? '资料保存失败'
      return
    }
    profileEditing.value = false
    profileNotice.value = '资料已保存'
    // 服务器权威态：强制刷新会话身份并让 /personal/info 查询重拉，不能只改本地 ref。
    await session.init(true)
    await queryClient.invalidateQueries({ queryKey: ['personal', 'info'] })
  } catch (err: any) {
    profileError.value = err?.message ?? '资料保存失败'
  } finally {
    profileSaving.value = false
  }
}

// 修改密码
// 与 H5（mobile/src/utils/password.ts）同一口径：6-64 位、同时含字母和数字、且新密码不得与当前密码相同。
function validateNewPassword(oldPassword: string, newPassword: string): string | null {
  const trimmedOld = oldPassword.trim()
  const trimmedNew = newPassword.trim()
  const length = Array.from(trimmedNew).length
  if (length < 6 || length > 64) return '新密码长度需为 6-64 位'
  if (!/\p{L}/u.test(trimmedNew) || !/\p{N}/u.test(trimmedNew)) return '新密码需同时包含字母和数字'
  if (trimmedOld === trimmedNew) return '新密码不能与当前密码相同'
  return null
}
const pwdMutation = useMutation({
  mutationFn: (data: { oldPassword: string; newPassword: string }) => api.put('/person/password', data),
  onSuccess: (resp: any) => {
    // R328 D1: HTTP 200 仍可能携带业务错误信封（type:error），不得进入成功分支
    if (resp?.type === 'error') {
      // 后端只回英文实现细节：已知两条规则错误中文化，未登记的原文照旧展示（不吞错误）。
      const rawMessage = resp?.message ?? '密码修改失败'
      pwdError.value =
        rawMessage === 'password length must be between 6 and 64'
          ? '新密码长度需为 6-64 位'
          : rawMessage === 'password must contain at least one letter and one digit'
            ? '新密码需同时包含字母和数字'
            : rawMessage
      toast.error(pwdError.value)
      return
    }
    pwdForm.value = { oldPassword: '', newPassword: '', confirmPassword: '' }
    pwdError.value = ''
  },
  onError: (err: any) => {
    pwdError.value = err?.message ?? '密码修改失败'
  },
})

function savePassword(): void {
  if (!pwdForm.value.oldPassword || !pwdForm.value.newPassword) {
    pwdError.value = '请填写完整密码'
    return
  }
  if (pwdForm.value.newPassword !== pwdForm.value.confirmPassword) {
    pwdError.value = '两次密码不一致'
    return
  }
  const ruleError = validateNewPassword(pwdForm.value.oldPassword, pwdForm.value.newPassword)
  if (ruleError) {
    pwdError.value = ruleError
    return
  }
  pwdSaving.value = true
  pwdMutation.mutate(
    { oldPassword: pwdForm.value.oldPassword, newPassword: pwdForm.value.newPassword },
    {
      onSettled: () => {
        pwdSaving.value = false
      },
      onSuccess: (resp: any) => {
        // R328 D1: 业务错误信封不得弹成功提示、不得清空表单
        if (resp?.type === 'error') {
          // 后端只回英文实现细节：已知两条规则错误中文化，未登记的原文照旧展示（不吞错误）。
          const rawMessage = resp?.message ?? '密码修改失败'
          pwdError.value =
            rawMessage === 'password length must be between 6 and 64'
              ? '新密码长度需为 6-64 位'
              : rawMessage === 'password must contain at least one letter and one digit'
                ? '新密码需同时包含字母和数字'
                : rawMessage
          toast.error(pwdError.value)
          return
        }
        toast.success('密码修改成功')
        pwdForm.value = { oldPassword: '', newPassword: '', confirmPassword: '' }
      },
      onError: (err: any) => {
        // 服务端文案优先（ApiError.message 来自错误信封），否则可读兜底；
        // 旧实现恒写「修改失败」，把 400 的具体原因吞掉了。
        pwdError.value = err?.message ?? '修改失败'
        toast.error(pwdError.value)
      },
    },
  )
}

function handleAvatarUpload(e: Event): void {
  if (avatarSaving.value) return
  const file = (e.target as HTMLInputElement).files?.[0]
  if (!file || !user.value) return
  avatarSaving.value = true
  const formData = new FormData()
  formData.append('file', file)
  avatarMutation.mutate(formData)
}

const avatarMutation = useMutation({
  onSettled: () => (avatarSaving.value = false),
  mutationFn: (formData: FormData) => api.upload('/person/icon', formData, { method: 'PUT' }),
  onSuccess: (resp: any) => {
    if (resp?.type === 'error') {
      toast.error(resp?.message || '头像上传失败')
      return
    }
    void session.init(true)
    void queryClient.invalidateQueries({ queryKey: ['personal', 'info'] })
    toast.success('头像上传成功')
  },
  onError: () => {
    toast.error('头像上传失败')
  },
})


function saveSignature(): void {
  api
    .post('/person/signature/save', { signature: signature.value, mimeType: 'image/png' })
    .then(() => toast.success('签名已保存'))
    .catch(() => toast.error('保存失败'))
}

interface SigMgr {
  id: string
  name?: string
  personName?: string
}
const authMetaText = ref('')
const authOAuthText = ref('')
// 认证明细/绑定 4 条真实 distinct（rev201，organization_assemble_authentication）：identity/{id}（x_org_identity 详情）
// + person/{id}/icon（auth_person icon_url）+ authentication/captcha/width/{w}/height/{h}（验证码图，幂等）
// + bind/meta/{meta}（绑定元信息）。均只读/幂等，不触发登录/绑定写流程。
const authDetailText = ref('')
// rev217：个人域 头像/签名/自定义/授权游标族 7 条真实 distinct 路由
// person/icon/{person}（auth_person icon）· signature/list/person/{flag}（x_custom 签名 WHERE person LIKE）· definition/{name}（x_org_definition WHERE name）
// · custom/{name}（x_custom WHERE person+name）· empower/list/{id}/next/{count}（x_empower keyset >）· empower/list/{id}/prev/{count}（keyset <）· empower/list/person/{flag}（x_empower by person）
const personalExtraText = ref('')
const sigManagers = ref<SigMgr[]>([])
interface Emp {
  id: string
  person_name?: string
  personName?: string
  toName?: string
  fromName?: string
  enabled?: boolean
}
const empScope = ref<'mine' | 'to'>('mine')
const empError = ref('')
const empMine = ref<Emp[]>([])
const empTo = ref<Emp[]>([])
// 两个列表接口都是分页形状：data 是当前页（后端 LIMIT 100），count 是全表总数。
// 页签显示 count，避免「拿到 100 条就说共有 100 条」；count 缺失时为 null，不拿页长冒充。
const empMineTotal = ref<number | null>(null)
const empToTotal = ref<number | null>(null)
const empActiveList = computed<Emp[]>(() => (empScope.value === 'mine' ? empMine.value : empTo.value))
const empActiveTotal = computed<number | null>(() => (empScope.value === 'mine' ? empMineTotal.value : empToTotal.value))
async function loadEmpower(scope: 'mine' | 'to') {
  empScope.value = scope
  empError.value = ''
  try {
    // GET person/empower/list/currentperson（我发出的）| list/to（授权给我）——字面量路径便于静态提取
    const r: any =
      scope === 'mine'
        ? await api.get('/person/empower/list/currentperson')
        : await api.get('/person/empower/list/to')
    const { rows: list, total } = unwrapPage<Emp>(r)
    if (scope === 'mine') {
      empMine.value = list
      empMineTotal.value = total
    } else {
      empTo.value = list
      empToTotal.value = total
    }
  } catch (e) {
    // 失败保留旧授权并显式报错，不能和「真的没有授权记录」混成同一种空态。
    empError.value = describeListError('授权记录加载失败', e)
  }
}
async function toggleEmpower(e: Emp, on: boolean) {
  try {
    // GET person/empower/{id}/enable | disable —— 字面量后缀便于静态提取
    if (on) await api.get(`/person/empower/${encodeURIComponent(e.id)}/enable`)
    else await api.get(`/person/empower/${encodeURIComponent(e.id)}/disable`)
    toast.success(on ? '已启用' : '已禁用')
    loadEmpower('mine')
  } catch (err: any) {
    toast.error(`操作失败: ${err?.message ?? ''}`)
  }
}


onMounted(() => {
  if (!user.value) session.init()
})
loadEmpower('mine')
</script>

<style scoped>
/* Layout/geometry layered on shared ModernUI classes. */
.personal-view.page-shell { display: flex; flex-direction: column; gap: 16px }
.avatar-section { display: flex; align-items: center; gap: var(--space-5) }
.avatar-large { width: 72px; height: 72px; border-radius: 50%; display: grid; place-items: center; color: var(--on-brand); font-size: 24px; font-weight: 600; background: var(--brand); transition: transform var(--duration-fast) var(--ease-out) }
.avatar-actions { display: flex; flex-direction: column; align-items: flex-start; gap: var(--space-2) }
.hidden-input { display: none }
.avatar-large:hover { transform: scale(1.04) }
.modern-chip { font-size: 11px; letter-spacing: .1em; padding: 4px 10px; border-radius: 999px; background: var(--brand-soft); color: var(--brand) }
.modern-section-title { margin: 0 0 12px }
.upload-btn.modern-btn { display: inline-flex; align-items: center; cursor: pointer }
.hidden-input { position: absolute; width: 1px; height: 1px; padding: 0; margin: -1px; overflow: hidden; clip: rect(0, 0, 0, 0); white-space: nowrap; border: 0 }
.profile-info { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 8px }
.profile-info .info-row { display: flex; justify-content: space-between; gap: 12px; padding: 9px 12px; border: 1px solid var(--border-subtle); border-radius: var(--radius-md); background: var(--surface-2) }
.profile-info .info-row + .info-row { margin-top: 0 }
.modern-empty { padding: 20px; text-align: center; color: var(--ink-muted) }
.emp-list.modern-grid { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(240px, 1fr)); gap: 10px }
.emp-item.o2-card { display: flex; align-items: center; justify-content: space-between; gap: 10px }
.profile-card{display:flex;gap:16px;align-items:flex-start;padding:16px}
.form-group{display:flex;flex-direction:column;gap:6px;margin-bottom:12px}
.form-input{background:var(--surface-2);border:1px solid var(--border-subtle);border-radius:var(--radius-md);padding:10px 12px;color:var(--ink);font-size:14px}
.form-input:focus{outline:none;border-color:var(--brand)}
.form-input:focus-visible{outline:2px solid var(--brand);outline-offset:1px}
.save-btn{padding:10px 24px;border-radius:var(--radius-md);border:none;background:var(--brand);color:var(--on-brand);cursor:pointer;font-weight:600;font-size:13px;transition:all var(--duration-fast) var(--ease-out)}
.save-btn:disabled{opacity:.6;cursor:not-allowed}
.error-msg{color:var(--color-error);font-size:13px;padding:8px 0}
@media(max-width:768px){.profile-card{flex-direction:column;text-align:center}}
.emp-tabs{display:flex;gap:8px;margin-bottom:12px}
.emp-tab{padding:4px 12px;border-radius:12px;border:1px solid var(--border-subtle);background:var(--surface-2);color:var(--ink-secondary);cursor:pointer;font-size:12px}
.emp-tab.on{border-color:var(--brand);color:var(--brand);background:var(--brand-soft)}
.emp-empty{color:var(--ink-muted);font-size:13px;padding:12px;text-align:center}
.emp-note{color:var(--ink-muted);font-size:12px;padding:0 0 8px}
.emp-list{display:flex;flex-direction:column;gap:8px}
.emp-item{display:flex;align-items:center;justify-content:space-between;padding:10px 12px;background:var(--surface-2);border-radius:var(--radius-md)}
.emp-info{display:flex;align-items:center;gap:10px}
.emp-name{font-size:13px;color:var(--ink);font-weight:500}
.emp-status{font-size:11px;padding:1px 8px;border-radius:8px}
.emp-status.on{background:var(--success-glow);color:var(--success)}
.emp-status.off{background:var(--color-warning-glow);color:var(--color-warning)}
.emp-acts{display:flex;gap:6px}
.emp-btn{padding:3px 10px;border-radius:var(--radius-sm);border:1px solid var(--border-subtle);background:transparent;color:var(--ink-secondary);cursor:pointer;font-size:12px}
.emp-btn:hover{border-color:var(--brand);color:var(--brand)}
.profile-edit{margin-top:12px}
.profile-form{display:grid;grid-template-columns:repeat(auto-fit,minmax(220px,1fr));gap:8px 12px;align-items:end}
.profile-form .form-group{margin-bottom:0}
.profile-form .form-hint{grid-column:1/-1;margin:0;color:var(--ink-muted);font-size:12px}
.profile-actions{grid-column:1/-1;display:flex;gap:8px}
.save-btn.ghost{background:transparent;border:1px solid var(--border-subtle);color:var(--ink-secondary);margin-left:8px}
.sig-mgr-list{display:flex;flex-wrap:wrap;gap:6px;margin-top:10px}
.sig-mgr-chip{padding:2px 10px;border-radius:10px;background:var(--surface-2);border:1px solid var(--border-subtle);font-size:12px;color:var(--ink)}
.auth-note{margin-top:8px;padding:6px 12px;border-radius:var(--radius-md);background:var(--surface-2);border:1px solid var(--border-subtle);font-size:12px;color:var(--ink-secondary);word-break:break-all}
.acct-sec{display:flex;flex-wrap:wrap;gap:6px;align-items:center;margin-top:8px}
.acct-sec .save-btn.ghost{margin-left:0}
</style>
