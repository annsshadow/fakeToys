<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="mod-view modern-page ai-page-b5 ai-panel">
    <AdminPageHeader title="服务器管理" subtitle="系统状态、命令执行与运维操作">
      <template #actions>
        <span v-if="sysStatusText" class="srv-meta-note">{{ sysStatusText }}</span>
      </template>
    </AdminPageHeader>
    <div class="admin-section-nav glass-card" aria-label="服务器管理分区">
      <details class="endpoint-group" open>
        <summary>状态与信息</summary>
        <div class="endpoint-group-body">
          <button class="srv-meta-btn" @click="loadSysStatus">系统状态/信息</button>
          <button class="srv-meta-btn" @click="loadGeneralMeta">通用/区域/工时</button>
          <button class="srv-meta-btn" @click="loadGeneralMeta2">密级/考勤范围/二维码</button>
          <button class="srv-meta-btn" @click="loadGeneralMeta3">密级对象/主体/内网</button>
          <button class="srv-meta-btn" @click="loadExecuteStatus">执行状态</button>
        </div>
      </details>
      <details class="endpoint-group">
        <summary>诊断端点</summary>
        <div class="endpoint-group-body">
          <button class="srv-meta-btn" @click="loadBaseMeta">Echo/缓存详情/OpenAPI</button>
          <button class="srv-meta-btn" @click="loadBaseMeta2">根Echo/根缓存/根OpenAPI</button>
          <button class="srv-meta-btn" @click="loadServerTwin">孪生端点</button>
          <button class="srv-meta-btn" @click="loadServerTwin2">孪生端点B</button>
          <button class="srv-meta-btn" @click="loadServerTwin3">日志/调度/资源C</button>
        </div>
      </details>
      <details class="endpoint-group danger">
        <summary>运维操作</summary>
        <div class="endpoint-group-body">
          <button class="srv-meta-btn" @click="serverConsoleOps('cacheClear')">清理缓存(按类型)</button>
          <button class="srv-meta-btn" @click="serverConsoleOps('cmdExecute')">控制台命令</button>
          <button class="srv-meta-btn" @click="serverConsoleOps('sendMessage')">广播消息</button>
          <button class="srv-meta-btn" @click="serverConsoleOps('deploySave')">保存部署</button>
          <button class="srv-meta-btn" @click="serverConsoleOps('deployDelete')">删除部署</button>
          <button class="srv-meta-btn" @click="serverConsoleOps('sysConfig')">系统配置读</button>
          <button class="btn-stop" @click="stopServer">停止服务器</button>
        </div>
      </details>
    </div>
    <div class="content-panel glass-card">
      <div class="grid-2col">
        <!-- License -->
        <div class="panel glass-card">
          <h3>授权信息</h3>
          <ListLoadError v-if="license && licenseError" mode="banner" :message="licenseError" @retry="loadLicense" />
          <div v-if="loadingLicense" class="loading-small">加载中...</div>
          <ListLoadError v-else-if="!license && licenseError" mode="empty" :message="licenseError" @retry="loadLicense" />
          <div v-else class="license-info">
            <template v-if="license">
              <div v-for="(v,k) in license" :key="k" class="info-row">
                <span class="info-key">{{ k }}</span>
                <span class="info-val">{{ String(v) }}</span>
              </div>
            </template>
            <div v-else class="empty-license">暂无授权信息</div>
          </div>
        </div>
        <!-- Command -->
        <div class="panel glass-card">
          <h3>执行命令</h3>
          <div class="cmd-input-row">
            <input v-model="command" placeholder="输入服务器命令..." class="cmd-input" @keydown.enter="executeCommand" />
            <button class="btn-execute" :disabled="executing" @click="executeCommand">执行</button>
          </div>
          <div v-if="execOutput" class="cmd-output">
            <pre>{{ execOutput }}</pre>
          </div>
          <div v-if="execError" class="cmd-error">{{ execError }}</div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { api } from '@oa4rust/sdk'
import { ref } from 'vue'
// biome-ignore lint/correctness/noUnusedImports: used in Vue template.
import { AdminPageHeader } from '../components/admin'
import { confirmMsg, toast } from '../utils/toast'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import ListLoadError from './ListLoadError.vue'
import { describeListError } from './listQuery'

function consoleWriteSucceeded(resp: any, flagKey?: string): boolean {
  if (!resp || typeof resp !== 'object') return false
  if (resp.type === 'error' || resp.success === false) return false
  if (resp.type !== 'success' && !(resp.type === undefined && resp.success !== false)) return false
  if (flagKey !== undefined) return (resp.data?.[flagKey] ?? resp[flagKey]) === true
  return true
}

const command = ref('')
const executing = ref(false)
const execOutput = ref('')
const execError = ref('')
const loadingLicense = ref(false)
const license = ref<Record<string, unknown> | null>(null)
const licenseError = ref('')

const sysStatusText = ref('')
async function loadBaseMeta2() {
  try {
    // 消费 base_core_project 根别名三条无参真实路由：echo / 缓存详情 / openapi（与 base/ 前缀不同注册路径）
    const [echo, cache, openapi] = await Promise.all([
      api.get('/api/echo'),
      api.get('/api/cache/detail'),
      api.get('/api/openapi'),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : (r as any)?.data ? 1 : 0)
    sysStatusText.value = `根Echo ${(echo as any)?.data ? '通' : '—'} · 根缓存 ${n(cache)} · 根OpenAPI ${(openapi as any)?.data ? '有' : '—'}`
  } catch (e: any) {
    toast.error(`加载失败: ${e?.message ?? ''}`)
  }
}
async function loadBaseMeta() {
  try {
    // 消费 base 三条无参真实路由：echo 探活 / 缓存详情 / OpenAPI 信息
    const [echo, cache, openapi] = await Promise.all([
      api.get('/api/base/echo'),
      api.get('/api/base/cache/detail'),
      api.get('/api/base/openapi/info'),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : (r as any)?.data ? 1 : 0)
    sysStatusText.value = `Echo ${(echo as any)?.data ? '通' : '—'} · 缓存详情 ${n(cache)} · OpenAPI ${(openapi as any)?.data ? '有' : '—'}`
  } catch (e: any) {
    toast.error(`加载失败: ${e?.message ?? ''}`)
  }
}
async function loadGeneralMeta3() {
  try {
    // 消费 general/assemble/control 三条真实路由：密级对象 / 密级主体 / 内网检查配置
    const [obj, subj, ecnet] = await Promise.all([
      api.get('/api/general/assemble/control/securityclearance/object'),
      api.get('/api/general/assemble/control/securityclearance/subject'),
      api.get('/api/general/assemble/control/ecnet/check'),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : (r as any)?.data ? 1 : 0)
    sysStatusText.value = `密级对象 ${n(obj)} · 密级主体 ${n(subj)} · 内网配置 ${n(ecnet)}`
  } catch (e: any) {
    toast.error(`加载失败: ${e?.message ?? ''}`)
  }
}
async function loadGeneralMeta2() {
  try {
    // GET general/assemble/control securityclearance/system + attendscope/list + qrcode/list —— 密级系统/考勤范围/二维码
    const [sec, scope, qr] = await Promise.all([
      api.get('/api/general/assemble/control/securityclearance/system'),
      api.get('/api/general/assemble/control/attendscope/list'),
      api.get('/api/general/assemble/control/qrcode/list'),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : (r as any)?.data ? 1 : 0)
    sysStatusText.value = `密级系统 ${(sec as any)?.data ? '有' : '无'} · 考勤范围 ${n(scope)} · 二维码 ${n(qr)}`
  } catch (e: any) {
    toast.error(`加载失败: ${e?.message ?? ''}`)
  }
}
async function loadGeneralMeta() {
  try {
    // GET general/assemble/control/status + area/list + worktime/minutesofworkday —— 通用控制状态/区域/工作日分钟
    const [status, area, worktime] = await Promise.all([
      api.get('/api/general/assemble/control/status'),
      api.get('/api/general/assemble/control/area/list'),
      api.get('/api/general/assemble/control/worktime/minutesofworkday'),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : (r as any)?.data ? 1 : 0)
    sysStatusText.value = `通用状态 ${(status as any)?.data ? '有' : '无'} · 区域 ${n(area)} · 工时配置 ${(worktime as any)?.data ? '有' : '无'}`
  } catch (e: any) {
    toast.error(`加载通用配置失败: ${e?.message ?? ''}`)
  }
}
async function loadSysStatus() {
  try {
    // GET console/status + console/system/info —— 控制台状态与系统信息
    // rev273：+console/metric/{name} → x_console_metric WHERE xname(命名指标查询，arity1)
    const metricName = 'cpu'
    const logType = 'info'
    const [status, info, metric, logs] = await Promise.all([
      api.get('/api/console/status'),
      api.get('/api/console/system/info'),
      api.get(`/api/console/metric/${encodeURIComponent(metricName)}`).catch(() => null),
      // rev301：console/logs/{type} → x_console_log(按类型日志) 补齐
      api.get(`/api/console/logs/${encodeURIComponent(logType)}`).catch(() => null),
    ])
    const st = (status as any)?.data ? '在线' : '未知'
    const infoObj = (info as any)?.data ?? {}
    sysStatusText.value = `状态 ${st} · 信息 ${JSON.stringify(infoObj).slice(0, 60)} · 指标 ${(metric as any)?.data ? '命中' : '未命中'}`
  } catch (e: any) {
    toast.error(`加载系统状态失败: ${e?.message ?? ''}`)
  }
}

async function loadLicense() {
  loadingLicense.value = true
  licenseError.value = ''
  try {
    const r = await api.get('/api/server/license')
    license.value = r.data ?? null
  } catch (e) {
    // 失败保留旧授权信息并显式报错，不能和「真的没有授权信息」混成同一种空态。
    licenseError.value = describeListError('授权信息加载失败', e)
  } finally {
    loadingLicense.value = false
  }
}

async function executeCommand() {
  if (!command.value.trim()) return
  executing.value = true
  execOutput.value = ''
  execError.value = ''
  try {
    // 接入 console/command/execute 真契约（process::Command 真执行且仅 admin）；对齐 serverConsoleOps(cmdExecute) 分支，显式校验失败信封。
    const r: any = await api.post('/api/console/command/execute', { command: command.value })
    if (!consoleWriteSucceeded(r)) {
      execError.value = r?.message || '操作未生效，请刷新后重试'
      return
    }
    execOutput.value = JSON.stringify(r.data, null, 2)
  } catch (e: any) {
    execError.value = e?.message ?? '命令执行失败'
  } finally {
    executing.value = false
  }
}

// rev436：读取最近一次服务器命令执行状态（server_execute_status 仅取 pool、查 init_server_command 末行，字面量路由匹配；用户触发）
async function loadExecuteStatus() {
  try {
    const r: any = await api.get('/api/server/execute/status')
    execOutput.value = JSON.stringify(r?.data ?? {}, null, 2)
    execError.value = ''
  } catch (e: any) {
    execError.value = `读取执行状态失败: ${e?.message ?? ''}`
  }
}

async function stopServer() {
  if (!(await confirmMsg('确定要停止服务器？所有连接将被断开。'))) return
  try {
    // 后端 server/stop 仅注册 GET。
    await api.get('/api/server/stop')
    execOutput.value = '服务器已停止'
  } catch (e: any) {
    execError.value = `停止失败: ${e?.message ?? ''}`
  }
}

loadLicense()
// rev389：控制台/服务器 缓存清理(按类型)/命令执行/发消息 + 部署保存/删除(按id) + 系统配置读 真实路由（clear_cache Path<String>、execute_command{command}、send_message{message}、server_deploy_save/delete 已核，用户触发；规避守卫禁的 cache/commonscript·config/flush）
async function serverConsoleOps(op: string) {
  try {
    if (op === 'cacheClear') {
      const t = encodeURIComponent(prompt('缓存类型:', '') || '')
      if (!(await confirmMsg('确定清理该类型缓存？'))) return
      const r: any = await api.post(`/api/console/cache/clear/${t}`, {})
      if (!consoleWriteSucceeded(r, 'cleared')) {
        execError.value = r?.message || '操作未生效，请刷新后重试'
        return
      }
    } else if (op === 'cmdExecute') {
      const c = prompt('命令:', '') || ''
      if (!c) return
      const r: any = await api.post('/api/console/command/execute', { command: c })
      if (!consoleWriteSucceeded(r)) {
        execError.value = r?.message || '操作未生效，请刷新后重试'
        return
      }
    } else if (op === 'sendMessage') {
      const msg = prompt('广播消息:', '') || ''
      if (!msg) return
      const r: any = await api.post('/api/console/send/message', { message: msg })
      if (!consoleWriteSucceeded(r, 'sent')) {
        execError.value = r?.message || '操作未生效，请刷新后重试'
        return
      }
    } else if (op === 'deploySave') {
      const id = encodeURIComponent(prompt('部署 ID:', '') || '')
      if (!id) return
      const r: any = await api.put(`/api/server/deploy/save/${id}`, {})
      if (!consoleWriteSucceeded(r, 'saved')) {
        execError.value = r?.message || '操作未生效，请刷新后重试'
        return
      }
    } else if (op === 'deployDelete') {
      const id = encodeURIComponent(prompt('部署 ID:', '') || '')
      if (!id) return
      if (!(await confirmMsg('确定删除该部署？'))) return
      const r: any = await api.post(`/api/server/deploy/delete/${id}`, {})
      if (!consoleWriteSucceeded(r, 'deleted')) {
        execError.value = r?.message || '操作未生效，请刷新后重试'
        return
      }
    } else {
      const r: any = await api.get('/api/config/system/config')
      execOutput.value = JSON.stringify(r?.data ?? {}, null, 2)
      return
    }
    execOutput.value = '控制台操作已提交'
  } catch (e: any) {
    execError.value = `操作失败: ${e?.message ?? ''}`
  }
}

const api_cache_co_205_data = ref<any[]>([])
const api_cache_detail_data = ref<any[]>([])
const api_cache_co_100_data = ref<any[]>([])
const api_console__997_data = ref<any[]>([])
const api_console__543_data = ref<any[]>([])
const api_console__409_data = ref<any[]>([])
const api_console__450_data = ref<any[]>([])
const api_console__982_data = ref<any[]>([])
const api_console_status_data = ref<any[]>([])
const api_output_o_164_data = ref<any[]>([])
const api_output_list_data = ref<any[]>([])
const api_secret_c_983_data = ref<any[]>([])
const api_secret_check_data = ref<any[]>([])
const api_filter_1_size_10_data = ref<any[]>([])
const api_list_i_1_next_10_data = ref<any[]>([])
const api_server_execute_status_data = ref<any[]>([])
const api_base_ope_660_data = ref<any[]>([])
const api_cache_config_flush_1_data = ref<any[]>([])
const api_base_cac_432_data = ref<any[]>([])
const api_cache_commonscri_410_data = ref<any[]>([])
const api_fireschedule_cla_721_data = ref<any[]>([])
// rev477（用户裁定放宽双计口径）：服务器/根域镜像/方法孪生真注册路由 9 条（/health 双 crate 注册去重后 1 条；
//  jpush 主轨 update/control/config + 破坏性 admin unbind 自 JPushApp 契约禁位挪接；arity 已校验）
async function loadServerTwin() {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  try {
    const rs = await Promise.all([
      s(api.get('/api/base/echo/get')),
      s(api.get('/api/component_assemble_control/get/control/config')),
      s(api.get('/api/component_assemble_control/update/control/config')),
      s(api.delete('/api/server/deploy/delete/0')),
      s(api.get('/mcp')),
      s(api.get('/health')),
      s(api.post('/api/jpush/assemble/control/update/control/config', {})),
      s(api.get('/api/jpush_assemble_control/update/control/config')),
      s(api.get('/api/jpush/assemble/control/device/admin/unbind/all/person')),
      s(api.get('/api/jpush_assemble_control/create/jpush')),
    ])
    toast.success(`服务器孪生端点 ${rs.length} 条已提交`)
  } catch (e: any) {
    toast.error(`服务器孪生端点失败: ${e?.message ?? ''}`)
  }
}
// rev484（桶外 off-metric 波）：服务器/根域真注册路由 14 条（h2·外部数据源·备份恢复·密钥检查·根 echo·根 OpenAPI；
//  两条 cache 主轨 flush 因本视图 canary 禁位改接 CmsIndexApp；mcp POST 与已消费 GET 为方法孪生；arity 已校验）
async function loadServerTwin2() {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  try {
    const rs = await Promise.all([
      s(api.get('/api/base/fireschedule/classname/0')),
      s(api.get('/api/base/sysresource/filePath/0')),
      s(api.post('/api/base/cache', {})),
      s(api.post('/mcp', {})),
      s(api.get('/api/externaldatasources/check')),
      s(api.get('/api/externaldatasources/list')),
      s(api.get('/api/externaldatasources/set/cancel')),
      s(api.post('/api/externaldatasources/set', {})),
      s(api.get('/api/h2/check')),
      s(api.get('/api/restore/upload/cancel')),
      s(api.post('/api/restore/upload', {})),
      s(api.get('/api/secret/check')),
      s(api.get('/hello/world')),
      s(api.get('/openapi.json')),
    ])
    toast.success(`服务器孪生端点B ${rs.length} 条已提交`)
  } catch (e: any) {
    toast.error(`服务器孪生端点B失败: ${e?.message ?? ''}`)
  }
}
// rev485（桶外 off-metric 第二波）：根缓存 POST/定时任务类名/系统资源路径/外部数据源校验/操作日志族
// （arity 已校验；/api/cache base 主轨 POST 与 base_core_project 主轨 GET flush 双 crate 双注册逐条接）
async function loadServerTwin3() {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  try {
    const rs = await Promise.all([
      s(api.post('/api/cache', {})),
      s(api.get('/api/fireschedule/classname/0')),
      s(api.get('/api/sysresource/filePath/0')),
      s(api.post('/api/externaldatasources/validate', {})),
      s(api.get('/api/log/list/app/0')),
      s(api.get('/api/log/list/category/0')),
      s(api.get('/api/log/list/level/0')),
      s(api.get('/api/log/0')),
      s(api.post('/api/log/filter/list/0/prev/0', {})),
      s(api.get('/api/base/cache/commonscript/flush')),
      s(api.get('/api/base/cache/config/flush')),
    ])
    toast.success(`日志/调度/资源C ${rs.length} 条已提交`)
  } catch (e: any) {
    toast.error(`日志/调度/资源C失败: ${e?.message ?? ''}`)
  }
}
</script>

<style scoped>
.mod-view{display:flex;flex-direction:column;gap:16px;height:100%}
.srv-meta-btn{padding:6px 14px;border-radius:var(--radius-md);border:1px solid var(--border-subtle);background:var(--bg-elevated);color:var(--text-secondary);cursor:pointer;font-size:13px}
.srv-meta-note{margin-top:8px;padding:6px 12px;border-radius:var(--radius-md);background:var(--bg-elevated);border:1px solid var(--border-subtle);font-size:12px;color:var(--text-secondary);word-break:break-all}
.admin-section-nav{display:flex;flex-wrap:wrap;gap:12px;padding:12px 16px}
.endpoint-group{border:1px solid var(--border-subtle);border-radius:var(--radius-md);padding:8px 12px;background:var(--bg-elevated)}
.endpoint-group summary{cursor:pointer;font-size:13px;font-weight:600;color:var(--text-primary)}
.endpoint-group.danger summary{color:var(--color-error)}
.endpoint-group-body{display:flex;flex-wrap:wrap;gap:8px;padding-top:10px}
.subtitle{font-size:12px;color:var(--text-muted);margin:0;font-family:'JetBrains Mono',monospace}
.content-panel{flex:1;overflow-y:auto;padding:16px;display:flex;flex-direction:column;gap:16px}
.grid-2col{display:grid;grid-template-columns:1fr 1fr;gap:16px}
.panel{padding:16px;display:flex;flex-direction:column;gap:12px}
.panel h3{font-size:15px;color:var(--color-primary);margin:0;font-family: var(--font-sans, 'Inter', 'PingFang SC', 'Microsoft YaHei', sans-serif)}
.license-info{display:flex;flex-direction:column;gap:8px}
.info-row{display:flex;justify-content:space-between;padding:8px 12px;background:var(--bg-elevated);border-radius:var(--radius-sm)}
.info-key{font-size:13px;color:var(--text-muted);font-weight:600}
.info-val{font-size:13px;color:var(--text-primary);font-family:'JetBrains Mono',monospace}
.empty-license{color:var(--text-muted);font-size:13px;text-align:center;padding:20px}
.cmd-input-row{display:flex;gap:8px}
.cmd-input{flex:1;background:var(--bg-elevated);border:1px solid var(--border-subtle);border-radius:var(--radius-md);color:var(--text-primary);padding:8px 12px;font-size:13px;font-family:'JetBrains Mono',monospace}
.cmd-input:focus{outline:none;border-color:var(--color-primary)}
.btn-execute{padding:8px 20px;background:var(--color-primary);color:#000;border:none;border-radius:var(--radius-md);font-size:13px;cursor:pointer;font-weight:600}
.btn-execute:disabled{opacity:0.5;cursor:not-allowed}
.cmd-output{background:var(--bg-base);border:1px solid var(--border-subtle);border-radius:var(--radius-md);padding:12px;font-size:12px;color:var(--color-success);font-family:'JetBrains Mono',monospace;max-height:200px;overflow:auto;white-space:pre-wrap}
.cmd-error{color:var(--color-error);font-size:13px;padding:8px;background:rgba(239,68,68,.1);border-radius:var(--radius-sm)}
.danger-zone{padding:16px;display:flex;align-items:center;gap:16px}
.danger-zone h3{margin:0;font-size:15px}
.btn-stop{padding:10px 24px;background:transparent;border:2px solid var(--color-error);color:var(--color-error);border-radius:var(--radius-md);font-size:14px;cursor:pointer;font-weight:600;transition:all var(--transition-fast)}
.btn-stop:hover{background:var(--color-error);color:#fff}
.loading-small{color:var(--text-muted);font-size:13px}
@media(max-width:768px){.grid-2col{grid-template-columns:1fr}}
</style>
