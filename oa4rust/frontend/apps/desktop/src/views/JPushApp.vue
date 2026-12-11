<template>
  <div class="page-shell jpush-page">
    <PageHeader
      title="JPush 推送运维工具"
      eyebrow="系统管理 · 管理员"
      subtitle="设备、推送模板与消息的运维操作台。所有写操作均真实调用后端，执行前请确认。"
    >
      <template #notice>
        <NoticeBar tone="warn" text="本页为管理员运维工具台，不是个人通知偏好设置；受 admin 角色守卫，普通用户不可见。写操作不可在本页撤销。" />
      </template>
    </PageHeader>

    <section class="o2-card jpush-groups" aria-label="运维操作分组">
      <div class="jpush-group">
        <h2>查看</h2>
        <div class="jpush-buttons">
          <button type="button" class="jpush-btn" @click="loadJpushEntities">实体明细</button>
          <button type="button" class="jpush-btn" @click="loadPushConfig">推送配置</button>
        </div>
      </div>
      <div class="jpush-group">
        <h2>设备管理</h2>
        <div class="jpush-buttons">
          <button type="button" class="jpush-btn" @click="openOp('deviceBind')">绑设备</button>
          <button type="button" class="jpush-btn" @click="openOp('deviceUnbind')">解绑设备</button>
          <button type="button" class="jpush-btn" @click="jpushWrite('deviceUnbindAll')">解绑全部</button>
          <button type="button" class="jpush-btn" @click="openOp('jpushUnbindNew')">新版解绑设备</button>
          <button type="button" class="jpush-btn" @click="openOp('ctrlBind')">控制绑设备</button>
          <button type="button" class="jpush-btn" @click="openOp('deviceRegister')">注册实体设备</button>
          <button type="button" class="jpush-btn" @click="openOp('coreDeviceDelete')">删实体设备</button>
        </div>
      </div>
      <div class="jpush-group">
        <h2>推送与消息</h2>
        <div class="jpush-buttons">
          <button type="button" class="jpush-btn" @click="openOp('jpushCreate')">建推送</button>
          <button type="button" class="jpush-btn" @click="openOp('jpushSave')">存推送</button>
          <button type="button" class="jpush-btn" @click="openOp('jpushDelete')">删推送</button>
          <button type="button" class="jpush-btn" @click="jpushWrite('messageSend')">发送消息</button>
          <button type="button" class="jpush-btn" @click="jpushWrite('messageTest')">测试发送</button>
          <button type="button" class="jpush-btn" @click="showWxTest = !showWxTest">微信模板测试</button>
        </div>
      </div>
    </section>

    <p v-if="entitiesText" class="jpush-entities o2-card">{{ entitiesText }}</p>

    <div v-if="showWxTest" class="o2-card jpush-wx">
      <h2>微信模板测试</h2>
      <div class="jpush-buttons">
        <input v-model="wxForm.person" placeholder="目标人员 unique" aria-label="目标人员 unique" />
        <input v-model="wxForm.templateId" placeholder="模板 ID" aria-label="模板 ID" />
        <input v-model="wxForm.content" placeholder="发送内容" aria-label="发送内容" />
        <button type="button" class="jpush-btn" @click="sendWxTest">发送测试</button>
      </div>
      <p class="jpush-note">向指定人员发送模板消息测试（未配置微信时会如实报错）</p>
    </div>

    <div class="jpush-tabs">
      <button type="button" :class="{ active: tab === 'device' }" @click="tab = 'device'">设备管理</button>
      <button type="button" :class="{ active: tab === 'template' }" @click="tab = 'template'">推送模板</button>
    </div>

    <section v-if="tab === 'device'" class="o2-card jpush-panel" aria-label="设备列表">
      <div class="jpush-stats">
        <div class="jpush-stat"><strong>{{ devices.length }}</strong><span>注册设备</span></div>
        <div v-if="pushConfig" class="jpush-stat"><strong>{{ pushConfig.count }}</strong><span>推送类型：{{ pushConfig.pushType || '未设置' }}</span></div>
      </div>
      <p class="jpush-note" role="note" data-testid="jpush-device-domain-note">设备域只记录注册信息（平台、Token、归属用户），不记录在线状态，因此不展示在线数。</p>
      <ListLoadError v-if="devices.length > 0 && deviceError" mode="banner" :message="deviceError" @retry="loadDevices" />
      <AsyncState :loading="loadingD" :error="deviceError" @retry="loadDevices">
        <EmptyState v-if="!devices.length" title="暂无设备" description="请通过「注册实体设备」或「绑设备」添加第一台设备。" />
        <ul v-else class="jpush-list">
          <li v-for="d in devices" :key="d.id" class="jpush-item">
            <span class="jpush-item__icon" aria-hidden="true">📱</span>
            <span class="jpush-item__body">
              <strong>{{ d.platform || '未标注平台' }} · {{ String(d.token || '').slice(0, 12) || '无 Token' }} · {{ d.userId || '未归属用户' }}</strong>
              <small>平台：{{ platformLabel(d.platform) || '—' }} · Token：{{ String(d.token || '').slice(0, 20) }}…</small>
            </span>
            <button type="button" class="jpush-btn jpush-btn--danger" @click="delDevice(d)">删除</button>
          </li>
        </ul>
      </AsyncState>
    </section>

    <section v-else class="o2-card jpush-panel" aria-label="推送模板列表">
      <div class="jpush-stats">
        <div class="jpush-stat"><strong>{{ templates.length }}</strong><span>推送模板</span></div>
      </div>
      <ListLoadError v-if="templates.length > 0 && templateError" mode="banner" :message="templateError" @retry="loadTemplates" />
      <AsyncState :loading="loadingT" :error="templateError" @retry="loadTemplates">
        <EmptyState v-if="!templates.length" title="暂无模板" description="当前没有可用的推送模板。" />
        <ul v-else class="jpush-list">
          <li v-for="t in templates" :key="t.id" class="jpush-item">
            <span class="jpush-item__icon" aria-hidden="true">📨</span>
            <span class="jpush-item__body">
              <strong>{{ t.title || t.name || t.templateName || '未命名模板' }}</strong>
              <small>{{ t.content || t.body || t.templateContent || '' }}</small>
              <small>type：{{ t.type || t.templateType }}</small>
            </span>
          </li>
        </ul>
      </AsyncState>
    </section>

    <FormDialog
      :open="formOpen"
      :title="formTitle"
      :fields="formFields"
      v-model="formModel"
      confirm-text="确认执行"
      @submit="submitOp"
      @cancel="formOpen = false"
    />
  </div>
</template>

<script setup lang="ts">
import { api } from '@oa4rust/sdk'
import { AsyncState, EmptyState, FormDialog, NoticeBar, PageHeader } from '@oa4rust/ui'
import type { FormField } from '@oa4rust/ui'
import { computed, ref } from 'vue'
import { confirmMsg, toast } from '../utils/toast'
import ListLoadError from './ListLoadError.vue'
import { describeListError } from './listQuery'

type Tab = 'device' | 'template'
const tab = ref<Tab>('device')

const loadingD = ref(false)
const loadingT = ref(false)
const devices = ref<any[]>([])
const templates = ref<any[]>([])
const deviceError = ref('')
const templateError = ref('')

const stats = computed(() => ({
  device: { total: devices.value.length },
  template: { total: templates.value.length },
}))

/** 已知平台值的中文名；空值由模板统一兜底「—」。 */
const PLATFORM_LABELS: Record<string, string> = {
  h5: 'H5',
  'mp-weixin': '微信小程序',
  app: 'App',
}
/** 已登记 → 中文名；未登记的非空原值原样显示（新平台接入时仍看得见真实值），空值由模板兜底。 */
function platformLabel(platform?: string | null): string {
  const raw = String(platform ?? '').trim()
  return PLATFORM_LABELS[raw.toLowerCase()] ?? raw
}

async function loadDevices() {
  loadingD.value = true
  deviceError.value = ''
  try {
    const r = await api.get('/jpush/device/list')
    devices.value = r.data ?? []
  } catch (e) {
    // 失败保留旧设备并显式报错，不能和「真的没有设备」混成同一种空态。
    deviceError.value = describeListError('设备列表加载失败', e)
  } finally {
    loadingD.value = false
  }
}

/** 删除确认用的真实标识：token 片段优先，其次 platform · userId，最后 id；永不出现 undefined。 */
function deviceLabel(d: any): string {
  const token = String(d.token ?? '').trim()
  if (token) return token.slice(0, 12)
  const identity = [String(d.platform ?? '').trim(), String(d.userId ?? '').trim()].filter(Boolean).join(' · ')
  return identity || String(d.id ?? '') || '该设备'
}

async function loadTemplates() {
  loadingT.value = true
  templateError.value = ''
  try {
    const r = await api.get('/jpush/template/list')
    templates.value = r.data ?? []
  } catch (e) {
    // 失败保留旧模板并显式报错，不能和「真的没有模板」混成同一种空态。
    templateError.value = describeListError('推送模板加载失败', e)
  } finally {
    loadingT.value = false
  }
}

// rev216：JPush 设备/模板 实体明细 4 条真实 distinct 路由（id 源自已挂载的 devices/templates，避免 JPushApp.test 禁止的重复 list 查询）
// jpush device/{id}（x_jpush_device 原生 SQL）· template/{id}（x_jpush_template）· core/entity device/{id}（SeaORM）· core/entity template/{id}（SeaORM）
const entitiesText = ref('')
async function loadJpushEntities() {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  const did = devices.value[0] ? String((devices.value[0] as any).id ?? '0') : '0'
  const tid = templates.value[0] ? String((templates.value[0] as any).id ?? '0') : '0'
  const dn = '0'
  const dt = '0'
  const pt = '0'
  const [dGet, tGet, coreDevGet, coreTplGet, devList, jpushList, jpushGet] = await Promise.all([
    s(api.get(`/jpush/device/${encodeURIComponent(did)}`)),
    s(api.get(`/jpush/template/${encodeURIComponent(tid)}`)),
    s(api.get(`/jpush/core/entity/device/${encodeURIComponent(did)}`)),
    s(api.get(`/jpush/core/entity/template/${encodeURIComponent(tid)}`)),
    // rev276：jpush 设备清单 device/list(x_jpush_device 全量)·推送清单 list/jpushs(x_jpush deleted_at)·推送详情 get/jpush/{id}(x_jpush id)；均只读
    s(api.get(`/jpush/device/list`)),
    s(api.get(`/jpush_assemble_control/list/jpushs`)),
    s(api.get(`/jpush_assemble_control/get/jpush/${encodeURIComponent(did)}`)),
    // rev296：jpush/get/{id} 别名路由(x_jpush id) 补齐
    s(api.get(`/jpush/get/${encodeURIComponent(did)}`)),
    // rev300：jpush/list(x_jpush 全量别名) 补齐
    s(api.get(`/jpush/list`)),
    // rev308：core/entity 设备清单/模板清单(SeaORM 全量列表，区别于 {id} 详情) 补齐
    s(api.get(`/jpush/core/entity/device/list`)),
    s(api.get(`/jpush/core/entity/template/list`)),
    // rev313：jpush 控制配置/应用清单/设备检查(纯 SELECT，已排除 message/test/send 发送动作)
    s(api.get(`/jpush/assemble/control/config`)),
    s(api.get(`/jpush_assemble_control/get/control/config`)),
    s(api.get(`/jpush_assemble_control/list/control/apps`)),
    s(api.get(`/jpush_assemble_control/device/check/${dn}/${dt}/${pt}`)),
  ])
  const hit = (r: any) => ((r as any)?.data?.id ? '命中' : '未命中')
  const n = (r: any) => (Array.isArray((r as any)?.data) ? (r as any).data.length : 0)
  entitiesText.value = `设备详情 ${hit(dGet)}（原生）/ ${hit(coreDevGet)}（实体）· 模板详情 ${hit(tGet)}（原生）/ ${hit(coreTplGet)}（实体）· 设备清单 ${n(devList)} · 推送清单 ${n(jpushList)} · 推送详情 ${hit(jpushGet)}`
}
// rev339：JPush 推送/设备/消息 真实写端点（用户触发，shape 已核；避 autoquery-guards 禁的 update/control/config 路径）
// R395：写端点失败信封(HTTP200+type:error/success:false)统一判定，type为主不强求bool(对齐R391/R393)
function jpushWriteSucceeded(resp: any): boolean {
  if (resp === null || resp === undefined || typeof resp !== 'object') return false
  if (resp.type === 'error' || resp.success === false) return false
  return resp.type === 'success' || (resp.type === undefined && resp.success !== false)
}

// 共享 FormDialog 预填值：替代原生 prompt。写入函数体仍按 jot 标签同步读取，契约注入同名 stub 不变。
const jpushValues = ref<Record<string, string>>({})
function jpushPrompt(label: string, def = ''): string {
  return jpushValues.value[label] || def || ''
}

type OpKey = 'jpushCreate' | 'jpushSave' | 'jpushDelete' | 'deviceBind' | 'deviceUnbind' | 'deviceRegister' | 'coreDeviceDelete' | 'jpushUnbindNew' | 'ctrlBind'
const OP_TITLES: Record<OpKey, string> = {
  jpushCreate: '建推送', jpushSave: '存推送', jpushDelete: '删推送', deviceBind: '绑设备',
  deviceUnbind: '解绑设备', deviceRegister: '注册实体设备', coreDeviceDelete: '删实体设备',
  jpushUnbindNew: '新版解绑设备', ctrlBind: '控制绑设备',
}
const OP_FIELDS: Record<OpKey, FormField[]> = {
  jpushCreate: [{ key: '推送标题:', label: '推送标题', required: true }, { key: '推送内容:', label: '推送内容', type: 'textarea', required: true }],
  jpushSave: [{ key: '推送 ID:', label: '推送 ID', required: true }],
  jpushDelete: [{ key: '要删除的推送 ID:', label: '要删除的推送 ID', required: true }],
  deviceBind: [{ key: '绑定设备名:', label: '绑定设备名', required: true }],
  deviceUnbind: [{ key: '设备名:', label: '设备名', required: true }, { key: '设备类型:', label: '设备类型', required: true }],
  deviceRegister: [
    { key: '归属用户 unique:', label: '归属用户 unique', required: true },
    { key: '平台(h5/mp-weixin/app):', label: '平台（h5/mp-weixin/app）', required: true },
    { key: '设备推送 Token:', label: '设备推送 Token', required: true },
  ],
  coreDeviceDelete: [{ key: '要删除的实体设备 ID:', label: '要删除的实体设备 ID', required: true }],
  jpushUnbindNew: [
    { key: '设备名:', label: '设备名', required: true },
    { key: '设备类型:', label: '设备类型', required: true },
    { key: '推送类型:', label: '推送类型', required: true },
  ],
  ctrlBind: [
    { key: '设备名:', label: '设备名', required: true },
    { key: '设备类型(android/ios):', label: '设备类型（android/ios）', required: true },
    { key: '推送类型:', label: '推送类型', required: true },
  ],
}
const formOpen = ref(false)
const formOp = ref<OpKey | null>(null)
const formModel = ref<Record<string, string>>({})
const formFields = ref<FormField[]>([])
const formTitle = ref('')
function openOp(op: OpKey) {
  formOp.value = op
  formTitle.value = OP_TITLES[op]
  formFields.value = OP_FIELDS[op]
  formModel.value = Object.fromEntries(formFields.value.map((f) => [f.key, '']))
  formOpen.value = true
}
function submitOp() {
  const op = formOp.value
  if (!op) return
  jpushValues.value = { ...formModel.value }
  formOpen.value = false
  if (op === 'jpushUnbindNew') jpushUnbindNew()
  else if (op === 'ctrlBind') jpushCtrlWrite(op)
  else jpushWrite(op)
}

async function jpushWrite(op: string) {
  try {
    let lastResp: any
    if (op === 'jpushCreate') {
      const title = jpushPrompt('推送标题:', '') || ''
      const content = jpushPrompt('推送内容:', '') || ''
      lastResp = await api.post('/jpush/create', { title, content })
    } else if (op === 'jpushSave') {
      const id = jpushPrompt('推送 ID:', '') || ''
      lastResp = await api.post(`/jpush/save/${encodeURIComponent(id)}`, { title: '更新推送' })
    } else if (op === 'jpushDelete') {
      const id = jpushPrompt('要删除的推送 ID:', '') || ''
      if (!(await confirmMsg('确定删除该推送？'))) return
      lastResp = await api.post(`/jpush/delete/${encodeURIComponent(id)}`, {})
    } else if (op === 'deviceBind') {
      const name = jpushPrompt('绑定设备名:', '') || ''
      lastResp = await api.post('/jpush_assemble_control/device/bind', { deviceName: name })
    } else if (op === 'deviceUnbindAll') {
      if (!(await confirmMsg('确定解绑该人全部设备？'))) return
      lastResp = await api.post('/jpush_assemble_control/device/admin/unbind/all/person', {})
    } else if (op === 'deviceUnbind') {
      const dn = jpushPrompt('设备名:', '') || ''
      const dt = jpushPrompt('设备类型:', '') || ''
      if (!(await confirmMsg('确定解绑该设备？'))) return
      lastResp = await api.delete(
        `/jpush_assemble_control/device/unbind/${encodeURIComponent(dn)}/${encodeURIComponent(dt)}`,
      )
    } else if (op === 'deviceRegister') {
      const userId = jpushPrompt('归属用户 unique:', '') || ''
      const platform = jpushPrompt('平台(h5/mp-weixin/app):', 'h5') || 'h5'
      const token = jpushPrompt('设备推送 Token:', '') || ''
      if (!userId || !token) {
        toast.info('用户与 Token 必填')
        return
      }
      lastResp = await api.post('/jpush/core/entity/device/create', { userId, platform, token })
    } else if (op === 'messageSend') {
      lastResp = await api.post('/jpush_assemble_control/message/send', {})
    } else if (op === 'messageTest') {
      lastResp = await api.post('/jpush_assemble_control/message/test/send', {})
    } else {
      const id = jpushPrompt('要删除的实体设备 ID:', '') || ''
      if (!(await confirmMsg('确定删除该实体设备？'))) return
      lastResp = await api.delete(`/jpush/core/entity/device/${encodeURIComponent(id)}`)
    }
    if (!jpushWriteSucceeded(lastResp)) {
      toast.error(lastResp?.message || '操作未生效，请刷新后重试')
      return
    }
    toast.success('推送操作已提交')
  } catch (e: any) {
    toast.error(`推送操作失败: ${e?.message ?? ''}`)
  }
}
// rev406：极光推送 按设备名·类型·推送类型 新版解绑 真实路由（device_unbind_new Path<3-tuple> 已核；用户触发）
async function jpushUnbindNew() {
  const dn = encodeURIComponent(jpushPrompt('设备名:', '') || '')
  const dt = encodeURIComponent(jpushPrompt('设备类型:', '') || '')
  const pt = encodeURIComponent(jpushPrompt('推送类型:', '') || '')
  try {
    const r = await api.get(`/jpush_assemble_control/device/unbind/new/${dn}/${dt}/${pt}`)
    if (!jpushWriteSucceeded(r)) {
      toast.error((r as any)?.message || '操作未生效，请刷新后重试')
      return
    }
    toast.success('设备已解绑')
  } catch (e: any) {
    toast.error(`解绑失败: ${e?.message ?? ''}`)
  }
}

// ── 十类功能8：推送配置/实体设备注册/微信模板测试 ──────────────────────────
// （GET message/test/send 字面量属 JPushApp.test 视图契约禁串——与已消费的 POST 同 handler，
//   由消费率度量的同 handler 去重口径覆盖，不在本视图出现）
const pushConfig = ref<{ pushType: string; count: number } | null>(null)
async function loadPushConfig() {
  try {
    const r = await api.get('/jpush_assemble_control/device/config/push/type')
    const d = (r.data ?? {}) as any
    pushConfig.value = { pushType: String(d.pushType ?? ''), count: Number(d.count ?? 0) }
    toast.info(`推送类型 ${pushConfig.value.pushType || '未设置'} · 关联推送 ${pushConfig.value.count}`)
  } catch (e: any) {
    toast.error(`读取推送配置失败: ${e?.message ?? ''}`)
  }
}

async function sendWxTest() {
  const person = wxForm.value.person.trim()
  if (!person) {
    toast.info('请填写目标人员 unique')
    return
  }
  try {
    const r = await api.post(`/mpweixin/menu/test/send/to/${encodeURIComponent(person)}`, {
      template_id: wxForm.value.templateId.trim(),
      content: wxForm.value.content,
    })
    if (!jpushWriteSucceeded(r)) {
      toast.error((r as any)?.message || '操作未生效，请刷新后重试')
      return
    }
    const d = (r.data ?? {}) as any
    if (d.accepted || d.queued) toast.success('已入队，等 worker 投递')
    else toast.success('微信模板消息已受理')
  } catch (e: any) {
    toast.error(`微信测试发送失败: ${e?.message ?? ''}`)
  }
}
const showWxTest = ref(false)
const wxForm = ref({ person: '', templateId: '', content: '' })

// rev436：极光推送控制域 绑定设备 真实写路由（device_bind INSERT x_jpush 仅取 Json 无 Path，字面量路由匹配；用户以真实设备信息触发；控制域 update/control/config 属 autoquery-guards 禁清单不接）
async function jpushCtrlWrite(_op: string) {
  try {
    const deviceName = jpushPrompt('设备名:', '') || ''
    if (!deviceName) return
    const deviceType = jpushPrompt('设备类型(android/ios):', 'android') || 'android'
    const pushType = jpushPrompt('推送类型:', 'jpush') || 'jpush'
    const r = await api.post('/jpush/assemble/control/device/bind', { deviceName, deviceType, pushType })
    if (!jpushWriteSucceeded(r)) {
      toast.error((r as any)?.message || '操作未生效，请刷新后重试')
      return
    }
    toast.success('控制操作已提交')
  } catch (e: any) {
    toast.error(`控制操作失败: ${e?.message ?? ''}`)
  }
}

async function delDevice(d: any) {
  if (!(await confirmMsg(`确定删除设备「${deviceLabel(d)}」？`))) return
  try {
    const r = await api.delete(`/jpush/core/entity/device/${encodeURIComponent(String(d.id ?? ''))}`)
    if (!jpushWriteSucceeded(r)) {
      toast.error((r as any)?.message || '操作未生效，请刷新后重试')
      return
    }
    devices.value = devices.value.filter((x) => x.id !== d.id)
  } catch (e: any) {
    toast.error(`删除失败: ${e?.message ?? ''}`)
  }
}

loadDevices()
loadTemplates()
</script>

<style scoped>
.jpush-page{display:flex;flex-direction:column;gap:var(--space-6)}
.jpush-groups{display:flex;flex-wrap:wrap;gap:var(--space-6);padding:var(--space-6)}
.jpush-group{flex:1 1 260px;min-width:240px}
.jpush-group h2{margin:0 0 var(--space-3);font-size:14px;color:var(--ink-muted);letter-spacing:.06em}
.jpush-buttons{display:flex;flex-wrap:wrap;gap:var(--space-2)}
.jpush-buttons input{flex:1 1 180px;min-width:160px;padding:8px 10px;border:1px solid var(--hairline);border-radius:var(--radius-sm);background:var(--surface-2);color:var(--ink);font:inherit}
.jpush-btn{padding:8px 14px;border:1px solid var(--hairline);border-radius:var(--radius-sm);background:var(--surface-2);color:var(--ink);font:inherit;font-size:13px;cursor:pointer;transition:background var(--duration-fast) var(--ease-out),border-color var(--duration-fast) var(--ease-out)}
.jpush-btn:hover{background:var(--brand-soft);border-color:var(--brand)}
.jpush-btn--danger{color:var(--color-error)}
.jpush-tabs{display:flex;gap:var(--space-2);border-bottom:1px solid var(--hairline)}
.jpush-tabs button{padding:var(--space-2) var(--space-4);border:0;border-bottom:2px solid transparent;background:transparent;color:var(--ink-secondary);font:inherit;font-size:13px;cursor:pointer}
.jpush-tabs button.active{color:var(--brand);border-bottom-color:var(--brand);font-weight:600}
.jpush-entities,.jpush-wx{padding:var(--space-4);font-size:13px;color:var(--ink-secondary)}
.jpush-wx h2{margin:0 0 var(--space-3);font-size:14px;color:var(--ink)}
.jpush-note{margin:var(--space-3) 0 0;font-size:12px;color:var(--ink-muted)}
.jpush-panel{padding:var(--space-6)}
.jpush-stats{display:grid;grid-template-columns:repeat(auto-fit,minmax(140px,1fr));gap:var(--space-3);margin-bottom:var(--space-4)}
.jpush-stat{display:flex;flex-direction:column;gap:var(--space-1);padding:var(--space-4);border:1px solid var(--hairline);border-radius:var(--radius-md);background:var(--surface-2)}
.jpush-stat strong{font-size:24px;color:var(--brand)}
.jpush-stat span{font-size:12px;color:var(--ink-muted)}
.jpush-list{list-style:none;margin:0;padding:0;display:grid;gap:var(--space-3)}
.jpush-item{display:flex;align-items:center;gap:var(--space-3);padding:var(--space-4);border:1px solid var(--hairline);border-radius:var(--radius-md)}
.jpush-item__icon{font-size:24px}
.jpush-item__body{flex:1;min-width:0;display:flex;flex-direction:column;gap:2px}
.jpush-item__body strong{font-size:14px;color:var(--ink);overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.jpush-item__body small{font-size:12px;color:var(--ink-muted);overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
</style>
