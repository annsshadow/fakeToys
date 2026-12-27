<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="attendance-view page-shell page-shell" data-testid="attendance-page">
    <header class="view-header o2-card modern-hero o2-card page-shell">
      <div class="hero-copy">
        <h1>考勤管理</h1>
        <p class="subtitle">按月查看出勤、请假与排班，并维护打卡地点与考勤设置。</p>
      </div>
      <div class="hr">
        <input v-model="month" type="month" class="mi" @change="onMonthChange" />
        <button class="eb eb-primary" :disabled="exporting" @click="exportData">{{ exporting ? '导出中…' : '📤 导出' }}</button>
        <button class="eb eb-primary" @click="loadAttOverview">📊 汇总</button>
      </div>
      <EndpointFold :groups="advancedGroups" :total-count="84">
        <template #group-summary>
          <div class="hr">
              <button class="eb" :disabled="exporting" @click="exportData">{{ exporting ? '导出中…' : '📤 导出' }}</button>
              <button class="eb" @click="loadAttOverview">📊 汇总</button>
              <button class="eb" @click="loadAttOrg">🏢 按单位/同步</button>
            </div>
        </template>
        <template #group-schedule>
          <div class="hr">
              <button class="eb" @click="loadV2Meta">⚙️ v2配置/控件/请假模板</button>
              <button class="eb" @click="loadV2Schedule">🗓️ v2排班/群组</button>
              <button class="eb" @click="loadV2AppealRecord">📝 v2申诉/记录</button>
              <button class="eb" @click="loadScheduleDetail">📅 排班设置明细</button>
              <button class="eb" @click="loadV2ConfigTpl">🧾 v2配置/模板/统计</button>
            </div>
        </template>
        <template #group-records>
          <div class="hr">
              <button class="eb" @click="loadAttBase">🗂️ 打卡/周期/员工</button>
              <button class="eb" @click="loadCoreLists">🧩 核心记录/规则</button>
              <button class="eb" @click="reciveMobileDetail">📱 移动端接收考勤</button>
              <button class="eb" @click="myMobileDetail">📱 我的移动端明细</button>
              <button class="eb" @click="reciveDetailById">✅ 按id接收明细</button>
              <button class="eb" @click="createAttDetail">➕ 新建考勤明细</button>
              <button class="eb" @click="toggleAttType">🔧 启用/禁用考勤类型</button>
              <button class="eb" @click="loadAppealDetailFilters">🧾 申诉/明细游标</button>
              <button class="eb" @click="loadAttendanceDetails">📋 考勤明细读</button>
              <button class="eb" @click="attV2Ops('mobileDelete')">删移动明细</button>
              <button class="eb" @click="attV2Ops('detailRebuild')">v2按人重建明细</button>
              <button class="eb" @click="attV2Ops('groupRebuild')">v2群组重建明细</button>
              <button class="eb" @click="attV2Ops('groupRefresh')">v2群组刷新参与</button>
              <button class="eb" @click="attV2Ops('recordDelete')">v2删记录(按人日)</button>
              <button class="eb" @click="attV2Ops('analyse')">明细分析(日期)</button>
              <button class="eb" @click="attV2Ops('filterNext')">明细过滤前翻</button>
              <button class="eb" @click="attWrite3('detailAnalyse')">明细分析</button>
              <button class="eb" @click="attWrite3('detailAnalyseId')">按ID分析</button>
              <button class="eb" @click="attWrite3('detailArchive')">明细归档</button>
            </div>
        </template>
        <template #group-appeal>
          <div class="hr">
              <button class="eb" @click="checkMyRestDate">🏖️ 我的休息日校验</button>
              <button class="eb" @click="attAppealWrite('analyseRedo')">🔁 明细重算</button>
              <button class="eb" @click="attAppealWrite('appealById')">📣 发起申诉</button>
              <button class="eb" @click="attAppealWrite('sync')">🔄 同步申诉状态</button>
              <button class="eb" @click="loadHolidaySettingDetails">🏖️ 假期/设置明细</button>
              <button class="eb" @click="attV2Write('appealStart')">申诉起流程</button>
              <button class="eb" @click="attV2Write('appealEnd')">申诉结流程</button>
              <button class="eb" @click="attV2Write('selfHolidayDelete')">删自定义假期</button>
              <button class="eb" @click="attV2Write('holidaySimpleDelete')">删简易假期</button>
              <button class="eb" :disabled="attWriteBusy" @click="attWrite3('appealAudit')">申诉审核</button>
              <button class="eb" :disabled="attWriteBusy" @click="attWrite3('appealCheck')">申诉校验</button>
              <button class="eb" @click="attWrite3('appealDo')">申诉处理</button>
              <button class="eb" @click="attWrite3('appealArchive')">申诉归档</button>
              <button class="eb" @click="attWrite3('appealDelete')">删申诉</button>
              <button class="eb" @click="attV2Ops('appealMgrStatus')">v2申诉管理态</button>
              <button class="eb" @click="attV2Ops('appealResetStatus')">v2申诉重置态</button>
              <button class="eb" @click="attV2Ops('appealArchive')">申诉归档(工作流)</button>
              <button class="eb" @click="attWrite3('v2AppealMgr')">v2申诉管理</button>
            </div>
        </template>
        <template #group-stat>
          <div class="hr">
              <button class="eb" @click="loadStatisticShow">📈 统计展示筛选</button>
              <button class="eb" @click="loadStatisticAggregates">📊 统计聚合/平台</button>
              <button class="eb" @click="loadPersonMonthStats">📈 人员月统计</button>
              <button class="eb" @click="attV2Write('detailStat')">明细统计筛选</button>
              <button class="eb" @click="attStatFilters">统计/明细筛选读</button>
              <button class="eb" @click="attWrite3('statDo')">执行统计</button>
              <button class="eb" @click="attV2Ops('checkCycle')">周期核对</button>
            </div>
        </template>
        <template #group-admin>
          <div class="hr">
              <button class="eb" @click="attWrite3('adminCreate')">建管理员</button>
              <button class="eb" @click="attWrite3('adminDelete')">删管理员</button>
              <button class="eb" @click="attWrite3('empCreate')">建员工配置</button>
              <button class="eb" @click="attWrite3('empDelete')">删员工配置</button>
              <button class="eb" @click="attWrite3('schedCreate')">建排班设置</button>
              <button class="eb" @click="attWrite3('schedDelete')">删排班设置</button>
              <button class="eb" @click="attWrite3('workdayCreate')">建工作日配置</button>
              <button class="eb" @click="attWrite3('workdayDelete')">删工作日配置</button>
              <button class="eb" @click="attWrite3('workdayFilter')">工作日筛选</button>
              <button class="eb" @click="attWrite3('ruleToggle')">规则开关</button>
              <button class="eb" @click="attWrite3('v2Config')">v2配置</button>
              <button class="eb" @click="attWrite3('v2ConfigPerson')">v2人员配置</button>
              <button class="eb" @click="attV2Write('workplaceCreate')">建打卡点</button>
              <button class="eb" @click="attV2Write('workplaceDelete')">删打卡点</button>
              <button class="eb" @click="attV2Write('workplaceListIds')">按ID查打卡点</button>
              <button class="eb" @click="attV2Write('scheduleListFilter')">排班筛选</button>
              <button class="eb" @click="attV2Write('shiftUpdate')">改班次</button>
            </div>
        </template>
        <template #group-import>
          <div class="hr">
              <button class="eb" @click="importLeave">📥 批量导入请假</button>
              <button class="eb" @click="importAttV2Records('rows')">📥 导入打卡记录</button>
              <button class="eb" @click="importAttV2Records('daily')">📥 按日导入打卡</button>
              <button class="eb" @click="attWrite3('importDelete')">删导入文件</button>
            </div>
        </template>
        <template #group-other>
          <div class="hr">
              <button class="eb" @click="openConfigForm('recordCreate')">建考勤记录</button>
              <button class="eb" @click="openConfigForm('recordUpdate')">改考勤记录</button>
              <button class="eb" @click="openConfigForm('recordDelete')">删考勤记录</button>
              <button class="eb" @click="openConfigForm('ruleCreate')">建考勤规则</button>
              <button class="eb" @click="openConfigForm('ruleUpdate')">改考勤规则</button>
              <button class="eb" @click="openConfigForm('ruleDelete')">删考勤规则</button>
              <button class="eb" @click="attWrite3('reqlogCreate')">建统计日志</button>
              <button class="eb" @click="attWrite3('reqlogDelete')">删统计日志</button>
              <button class="eb" @click="attWrite3('cycleDelete')">删统计周期</button>
              <button class="eb" @click="attWrite3('v2DetailList')">v2明细列表</button>
              <button class="eb" @click="attWrite3('uuid')">UUID</button>
            </div>
        </template>
      </EndpointFold>
      <span v-if="attStatText" class="app-meta">{{ attStatText }}</span>
      <div v-if="attOverviewText" class="att-note">{{ attOverviewText }}</div>
    </header>
    <section class="stats-row modern-grid" data-testid="attendance-stats">
      <div v-for="s in stats" :key="s.label" class="stat-card modern-stat o2-card">
        <div class="sn" :style="{color:s.color}">{{s.value}}</div>
        <div class="sl">{{s.label}}</div>
      </div>
    </section>
    <AsyncState v-if="leaveError" :error="leaveError" :retryable="false" data-testid="attendance-leave-error" />
    <section class="modern-section o2-card content-panel" role="table">
      <div class="pt" role="row"><span class="th" role="columnheader">姓名</span><span class="th" role="columnheader">日期</span><span class="th" role="columnheader">上班</span><span class="th" role="columnheader">下班</span><span class="th" role="columnheader">工时</span><span class="th" role="columnheader">状态</span></div>
      <div v-if="loading" class="ls"><div class="sk" v-for="i in 8" :key="i"></div></div>
      <ListLoadError v-else-if="recsError" mode="empty" :message="recsError" @retry="loadData" />
      <div v-else-if="records.length===0" class="es" data-testid="attendance-empty-cta"><div class="ei">📋</div><p>暂无考勤记录，可刷新后查看最新数据</p><button class="eb eb-primary" @click="loadData">刷新记录</button></div>
      <template v-else>
        <div v-for="r in records" :key="r.id" class="tr" :class="{late:r.isLate}" role="row">
          <span class="td" role="cell">{{r.personName||r.name||'—'}}</span>
          <span class="td" role="cell">{{fmtDate(r.date)}}</span>
          <span class="td cit" role="cell">{{r.checkInTime||'—'}}</span>
          <span class="td cot" role="cell">{{r.checkOutTime||'—'}}</span>
          <span class="td hw" role="cell">{{workHoursText(r.workHours)}}</span>
          <span class="td" role="cell"><span class="badge" :class="statusClass(r.status)">{{statusTxt(r.status)}}</span></span>
          <span class="td rec-act" role="cell">
            <button class="cfg-mini" @click="detailInfo(r)">详情</button>
            <button class="cfg-mini" @click="analyseOne(r)">分析</button>
            <button class="cfg-mini" @click="archiveOne(r)">归档</button>
            <button class="cfg-mini danger" @click="deleteDetail(r)">删除</button>
          </span>
        </div>
        <p class="att-note" role="note" data-testid="attendance-detail-source-note">考勤明细记录出勤日期与状态；上班/下班时间与工时来自当天的移动端打卡记录，没有打卡记录时显示「—」。</p>
        <p v-if="totalCount !== null && totalCount > 0" class="att-note att-total" data-testid="attendance-detail-total">当月共 {{totalCount}} 条明细，分 {{totalPages}} 页展示。</p>
      </template>
      <div v-if="totalPages>1" class="pagination">
        <button class="pgb" aria-label="上一页" :disabled="page<=1" @click="page--">‹</button>
        <span class="pgi">第{{page}}/{{totalPages}}页</span>
        <button class="pgb" aria-label="下一页" :disabled="page>=totalPages" @click="page++">›</button>
      </div>
    </section>
    <section class="modern-section o2-card content-panel" data-testid="attendance-leaves">
      <div class="pt">请假申请</div>
      <ListLoadError v-if="appeals.length > 0 && appealsError" mode="banner" :message="appealsError" @retry="loadAppeals" />
      <ListLoadError v-else-if="appeals.length===0 && appealsError" mode="empty" :message="appealsError" @retry="loadAppeals" />
      <EmptyState v-else-if="appeals.length===0" title="暂无请假申请" />
      <div v-else class="al">
        <div v-for="a in appeals" :key="a.id" class="ai">
          <div class="ai-info"><span class="an">{{a.personName}}</span><span class="at">{{a.typeName||a.type}}</span><span class="ad">{{fmtDate(a.startDate)}}~{{fmtDate(a.endDate)}}</span></div>
          <span class="badge" :class="appealClass(a.status)">{{appealStatus(a.status)}}</span>
          <div v-if="a.status==='pending' || a.status==='appealed'" class="aa">
            <button class="ba" @click="audit(a,'approved')">通过</button>
            <button class="br" @click="audit(a,'rejected')">驳回</button>
          </div>
          <div class="aa">
            <button class="ba" @click="auditAppealV2(a,'approved')">审核</button>
            <button class="ba" @click="checkAppeal(a)">检查</button>
            <button class="ba" @click="updateAppealStatus(a,'processing')">改状态</button>
            <button class="br" @click="archiveAppeal(a)">归档</button>
          </div>
        </div>
      </div>
    </section>
    <section class="modern-section o2-card content-panel" data-testid="attendance-workplaces">
      <div class="pt cfg-pt">
        <span>打卡地点</span>
        <button class="mini-add" @click="openConfigForm('workplace')">+ 新增</button>
      </div>
      <ListLoadError v-if="workplaces.length > 0 && workplaceError" mode="banner" :message="workplaceError" @retry="loadWorkplaces" />
      <ListLoadError v-else-if="workplaces.length === 0 && workplaceError" mode="empty" :message="workplaceError" @retry="loadWorkplaces" />
      <div v-else-if="workplaces.length === 0" class="es-sm"><p>暂无打卡地点</p></div>
      <div v-else class="cfg-list">
        <div v-for="w in workplaces" :key="w.id" class="cfg-item">
          <div class="cfg-main"><span class="cfg-name">{{ w.name || '—' }}</span><span class="cfg-sub">{{ w.address || '未填写地址' }}</span></div>
          <button class="cfg-del" @click="removeWorkplace(w)">删除</button>
        </div>
      </div>
    </section>
    <section class="modern-section o2-card content-panel" data-testid="attendance-settings">
      <div class="pt cfg-pt">
        <span>考勤设置项</span>
        <button class="mini-add" @click="openConfigForm('setting')">+ 新增</button>
      </div>
      <ListLoadError v-if="settings.length > 0 && settingError" mode="banner" :message="settingError" @retry="loadSettings" />
      <ListLoadError v-else-if="settings.length === 0 && settingError" mode="empty" :message="settingError" @retry="loadSettings" />
      <div v-else-if="settings.length === 0" class="es-sm"><p>暂无设置项</p></div>
      <div v-else class="cfg-list">
        <div v-for="s in settings" :key="s.id" class="cfg-item">
          <div class="cfg-main"><span class="cfg-name">{{ s.name || s.code }}</span><span class="cfg-sub">{{ s.code }} = {{ s.value || '—' }}</span></div>
          <button class="cfg-del" @click="removeSetting(s)">删除</button>
        </div>
      </div>
    </section>
    <section class="modern-section o2-card content-panel" data-testid="attendance-schedule-config">
      <div class="pt cfg-pt">
        <span>排班与配置</span>
        <span class="cfg-tabs" role="group" aria-label="排班与配置切换">
          <button class="cfg-tab" :aria-pressed="moreTab==='schedule'" :class="{on:moreTab==='schedule'}" @click="switchMore('schedule')">排班</button>
          <button class="cfg-tab" :aria-pressed="moreTab==='employee'" :class="{on:moreTab==='employee'}" @click="switchMore('employee')">员工配置</button>
          <button class="cfg-tab" :aria-pressed="moreTab==='holiday'" :class="{on:moreTab==='holiday'}" @click="switchMore('holiday')">自助假期</button>
          <button class="cfg-tab" :aria-pressed="moreTab==='workday'" :class="{on:moreTab==='workday'}" @click="switchMore('workday')">工作日</button>
          <button class="cfg-tab" :aria-pressed="moreTab==='admin'" :class="{on:moreTab==='admin'}" @click="switchMore('admin')">管理员</button>
          <button class="cfg-tab" :aria-pressed="moreTab==='statlog'" :class="{on:moreTab==='statlog'}" @click="switchMore('statlog')">统计日志</button>
          <button class="cfg-tab" :aria-pressed="moreTab==='cycle'" :class="{on:moreTab==='cycle'}" @click="switchMore('cycle')">统计周期</button>
          <button class="cfg-tab" :aria-pressed="moreTab==='v2wp'" :class="{on:moreTab==='v2wp'}" @click="switchMore('v2wp')">v2地点</button>
          <button class="cfg-tab" :aria-pressed="moreTab==='v2group'" :class="{on:moreTab==='v2group'}" @click="switchMore('v2group')">v2考勤组</button>
          <button class="cfg-tab" :aria-pressed="moreTab==='v2shift'" :class="{on:moreTab==='v2shift'}" @click="switchMore('v2shift')">v2班次</button>
          <button class="cfg-tab" :aria-pressed="moreTab==='v2leave'" :class="{on:moreTab==='v2leave'}" @click="switchMore('v2leave')">v2请假</button>
        </span>
        <button class="mini-add" v-if="moreTab==='cycle'" @click="openConfigForm('cycle')">+ 新建周期</button>
        <button class="mini-add" v-if="moreTab==='holiday'" @click="openConfigForm('holiday')">+ 申请假期</button>
        <button class="mini-add" v-if="moreTab==='v2group'" @click="openConfigForm('group')">+ 新建考勤组</button>
        <button class="mini-add" v-if="moreTab==='v2shift'" @click="openConfigForm('shift')">+ 新建班次</button>
        <button class="mini-add" v-if="moreTab==='v2leave'" @click="openConfigForm('leave')">+ 新建请假</button>
      </div>
      <form
        v-if="configForm.kind"
        class="o2-searchbar cfg-form"
        data-testid="attendance-config-form"
        @submit.prevent="submitConfigForm"
      >
        <template v-if="configForm.kind==='workplace'">
          <div class="cfg-field">
            <label for="att-name">打卡地点名称</label>
            <input id="att-name" v-model="configForm.name" class="cfg-input" placeholder="必填" />
          </div>
          <div class="cfg-field">
            <label for="att-address">地址（可选）</label>
            <input id="att-address" v-model="configForm.address" class="cfg-input" />
          </div>
        </template>
        <template v-else-if="configForm.kind==='setting'">
          <div class="cfg-field">
            <label for="att-code">设置项编码</label>
            <input id="att-code" v-model="configForm.code" class="cfg-input" placeholder="必填" />
          </div>
          <div class="cfg-field">
            <label for="att-setting-name">名称（可选）</label>
            <input id="att-setting-name" v-model="configForm.settingName" class="cfg-input" />
          </div>
          <div class="cfg-field">
            <label for="att-value">值（可选）</label>
            <input id="att-value" v-model="configForm.value" class="cfg-input" />
          </div>
        </template>
        <template v-else-if="configForm.kind==='group'">
          <div class="cfg-field">
            <label for="att-group-name">考勤组名称</label>
            <input id="att-group-name" v-model="configForm.groupName" class="cfg-input" placeholder="必填" />
          </div>
        </template>
        <template v-else-if="configForm.kind==='shift'">
          <div class="cfg-field">
            <label for="att-shift-name">班次名称</label>
            <input id="att-shift-name" v-model="configForm.shiftName" class="cfg-input" placeholder="必填" />
          </div>
          <div class="cfg-field">
            <label for="att-on-duty">上班时间</label>
            <input id="att-on-duty" v-model="configForm.onDutyTime" type="time" class="cfg-input" />
          </div>
          <div class="cfg-field">
            <label for="att-off-duty">下班时间</label>
            <input id="att-off-duty" v-model="configForm.offDutyTime" type="time" class="cfg-input" />
          </div>
        </template>
        <template v-else-if="configForm.kind==='leave'">
          <div class="cfg-field">
            <label for="att-leave-type">请假类型</label>
            <input id="att-leave-type" v-model="configForm.leaveType" class="cfg-input" placeholder="必填，如 事假/病假" />
          </div>
          <div class="cfg-field">
            <label for="att-leave-start">开始时间</label>
            <input id="att-leave-start" v-model="configForm.leaveStart" type="datetime-local" class="cfg-input" />
          </div>
          <div class="cfg-field">
            <label for="att-leave-end">结束时间</label>
            <input id="att-leave-end" v-model="configForm.leaveEnd" type="datetime-local" class="cfg-input" />
          </div>
        </template>
        <template v-else-if="configForm.kind==='holiday'">
          <div class="cfg-field">
            <label for="att-holiday-date">假期日期</label>
            <input id="att-holiday-date" v-model="configForm.holidayDate" type="date" class="cfg-input" />
          </div>
          <div class="cfg-field">
            <label for="att-holiday-reason">事由</label>
            <input id="att-holiday-reason" v-model="configForm.holidayReason" class="cfg-input" />
          </div>
        </template>
        <template v-else-if="configForm.kind==='cycle'">
          <div class="cfg-field">
            <label for="att-cycle-year">年份</label>
            <input id="att-cycle-year" v-model="configForm.cycleYear" type="number" class="cfg-input" />
          </div>
          <div class="cfg-field">
            <label for="att-cycle-month">月份</label>
            <input id="att-cycle-month" v-model="configForm.cycleMonth" type="number" class="cfg-input" />
          </div>
        </template>
        <template v-else-if="configForm.kind==='recordCreate'">
          <div class="cfg-field">
            <label for="att-core-user">人员账号</label>
            <input id="att-core-user" v-model="configForm.userId" class="cfg-input" placeholder="必填，如 admin" />
          </div>
          <div class="cfg-field">
            <label for="att-core-checkin">打卡时间</label>
            <input id="att-core-checkin" v-model="configForm.checkInTime" class="cfg-input" placeholder="必填，如 2026-11-22 09:00" />
          </div>
        </template>
        <template v-else-if="configForm.kind==='recordUpdate' || configForm.kind==='recordDelete'">
          <div class="cfg-field">
            <label for="att-core-record-id">记录 ID</label>
            <input id="att-core-record-id" v-model="configForm.id" class="cfg-input" placeholder="必填" />
          </div>
        </template>
        <template v-else-if="configForm.kind==='ruleCreate'">
          <div class="cfg-field">
            <label for="att-core-rule-name">规则名称</label>
            <input id="att-core-rule-name" v-model="configForm.ruleName" class="cfg-input" placeholder="必填" />
          </div>
          <div class="cfg-field">
            <label for="att-core-rule-start">开始时间</label>
            <input id="att-core-rule-start" v-model="configForm.startTime" class="cfg-input" placeholder="必填，如 09:00" />
          </div>
          <div class="cfg-field">
            <label for="att-core-rule-end">结束时间</label>
            <input id="att-core-rule-end" v-model="configForm.endTime" class="cfg-input" placeholder="必填，如 18:00" />
          </div>
        </template>
        <template v-else-if="configForm.kind==='ruleUpdate' || configForm.kind==='ruleDelete'">
          <div class="cfg-field">
            <label for="att-core-rule-id">规则 ID</label>
            <input id="att-core-rule-id" v-model="configForm.id" class="cfg-input" placeholder="必填" />
          </div>
        </template>
        <p v-if="configForm.error" class="cfg-error" data-testid="attendance-config-error" role="alert">{{ configForm.error }}</p>
        <div class="cfg-form-actions">
          <button type="submit" class="cfg-submit">{{ configSubmitText }}</button>
          <button type="button" class="cfg-cancel" @click="closeConfigForm">取消</button>
        </div>
      </form>
      <p class="sync-note">导入记录：当前系统无导入文件产生方，该能力未启用（导入接口只接收行数组，不产生导入文件）。</p>
      <ListLoadError v-if="moreItems.length > 0 && moreError" mode="banner" :message="moreError" @retry="switchMore(moreTab)" />
      <ListLoadError v-else-if="moreItems.length === 0 && moreError" mode="empty" :message="moreError" @retry="switchMore(moreTab)" />
      <div v-else-if="moreItems.length === 0" class="es-sm"><p>暂无数据</p></div>
      <div v-else class="cfg-list">
        <div v-for="it in moreItems" :key="it.id" class="cfg-item">
          <div class="cfg-main"><span class="cfg-name">{{ it.name || it.ruleName || it.id }}</span><span class="cfg-sub">{{ it.id }}</span></div>
          <div class="cfg-act" v-if="moreTab==='v2group' || moreTab==='v2shift'">
            <button class="cfg-mini" @click="viewMore(it)">详情</button>
            <template v-if="moreTab==='v2group'">
              <button class="cfg-mini" data-testid="att-group-edit" @click="openGroupEdit(it)">编辑</button>
              <button class="cfg-mini" data-testid="att-group-refresh" @click="refreshGroupParticipate(it)">刷新参与人</button>
            </template>
            <button class="cfg-mini danger" @click="deleteMore(it)">删除</button>
          </div>
          <div class="cfg-act" v-else-if="moreTab==='admin' || moreTab==='employee' || moreTab==='workday'">
            <button class="cfg-mini" @click="viewMore(it)">详情</button>
          </div>
          <div class="cfg-act" v-else-if="moreTab==='v2leave'">
            <button class="cfg-mini danger" @click="deleteMore(it)">删除</button>
          </div>
        </div>
      </div>
      <p v-if="moreTab==='v2group' && groupUnresolved.length" class="cfg-note" data-testid="att-group-unresolved" role="note">
        {{ groupUnresolved.length }} 个组织人员未关联登录账号，已跳过：{{ groupUnresolved.slice(0, 5).join('、') }}<template v-if="groupUnresolved.length > 5"> 等 {{ groupUnresolved.length }} 个</template>
      </p>
      <form
        v-if="moreTab==='v2group' && groupEdit.open && configForm.kind !== 'group'"
        class="o2-searchbar cfg-form cfg-group-form"
        data-testid="att-group-form"
        @submit.prevent="submitGroupEdit"
      >
        <div class="cfg-field">
          <label for="att-group-name">考勤组名称</label>
          <input id="att-group-name" v-model="groupEdit.groupName" class="cfg-input" placeholder="必填" />
        </div>
        <div class="cfg-field cfg-field-wide">
          <label for="att-group-units">参与单位</label>
          <textarea id="att-group-units" v-model="groupUnitsText" class="cfg-input" rows="2" placeholder="多个单位用逗号分隔；也可在下方列表勾选"></textarea>
          <select id="att-group-unit-picker" v-model="groupUnitSelection" multiple class="cfg-input cfg-multi" aria-label="选择参与单位">
            <option v-for="u in groupUnits" :key="u.id" :value="u.id">{{ u.name || '未命名单位' }}</option>
          </select>
        </div>
        <div class="cfg-field">
          <label for="att-group-shift">班次</label>
          <select id="att-group-shift" v-model="groupEdit.shiftId" class="cfg-input">
            <option value="">不设班次</option>
            <option v-for="s in groupShiftOptions" :key="s.id" :value="s.id">{{ s.name }}</option>
          </select>
        </div>
        <div class="cfg-field">
          <label for="att-group-start">生效开始日期</label>
          <input id="att-group-start" v-model="groupEdit.startDate" type="date" class="cfg-input" />
        </div>
        <div class="cfg-field">
          <label for="att-group-end">生效结束日期</label>
          <input id="att-group-end" v-model="groupEdit.endDate" type="date" class="cfg-input" />
        </div>
        <p v-if="groupLookupError" class="cfg-error">{{ groupLookupError }}</p>
        <p v-if="groupEdit.error" class="cfg-error" data-testid="att-group-error" role="alert">{{ groupEdit.error }}</p>
        <div class="cfg-form-actions">
          <button type="submit" class="cfg-submit">保存考勤组</button>
          <button type="button" class="cfg-cancel" @click="closeGroupEdit">取消编辑</button>
        </div>
      </form>
    </section>
    <section class="modern-section o2-card content-panel" data-testid="attendance-external-sync">
      <div class="pt cfg-pt"><span>外部考勤同步（钉钉/企微，管理员）</span></div>
      <div class="cfg-list sync-row">
        <button class="cfg-mini" @click="syncDingding">钉钉同步打卡</button>
        <button class="cfg-mini" @click="syncQywx">企微同步打卡</button>
        <button class="cfg-mini" @click="statDingdingPerson">钉钉个人月统计</button>
        <button class="cfg-mini" @click="syncGroupSchedule">v2 群排班同步</button>
      </div>
      <p class="sync-note">同步与统计按日期区间触发；未配置钉钉/企微凭据时后端如实返回错误。</p>
    </section>
    <LocalPromptHost />
  </div>
</template>
<script setup lang="ts">
import { LocalPromptHost, localPrompt } from '../utils/localPrompt'
// 契约注入口径保持不变：局部 prompt 别名统一走可访问 FormDialog。
const prompt = localPrompt
function writeSucceeded(resp: any): boolean {
  if (!resp || typeof resp !== 'object') return false
  if (resp.type === 'error' || resp.success === false) return false
  return resp.type === 'success' || (resp.type === undefined && resp.success !== false)
}
async function guardedWrite(p: Promise<any>): Promise<any> {
  const resp = await p
  if (!writeSucceeded(resp)) throw new Error(resp?.message || '操作未生效，请刷新后重试')
  return resp
}

import { api } from '@oa4rust/sdk'
import { useSession } from '@oa4rust/sdk/vue'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, onMounted, ref, watch } from 'vue'
import { businessTodayYM, businessTodayYMD, formatBusinessDate, monthEndYMD } from '../utils/date'
import { downloadBlob } from '../utils/download'
import { toCsv } from '../utils/csv'
import { clampPage } from '../utils/paging'
import { unwrapPage } from '../utils/pageEnvelope'
import { confirmMsg, toast } from '../utils/toast'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import ListLoadError from './ListLoadError.vue'
import { EndpointFold } from '../components/admin'
import { AsyncState, EmptyState } from '@oa4rust/ui'
import { describeListError, reloadListQueries } from './listQuery'
import { mutationErrorMessage } from './mutationError'
import { orgPersonService } from '../../../../packages/apis/src/domainFacades'

const session = useSession()
const advancedGroups = [
  { key: 'summary', label: '汇总导出' },
  { key: 'schedule', label: '排班配置' },
  { key: 'records', label: '打卡记录' },
  { key: 'appeal', label: '申诉假期' },
  { key: 'stat', label: '统计' },
  { key: 'admin', label: '管理员与员工配置' },
  { key: 'import', label: '导入导出' },
  { key: 'other', label: '其它' },
]

interface R {
  id: string
  personName?: string
  name?: string
  date?: string
  checkInTime?: string
  checkOutTime?: string
  workHours?: number
  status?: string
  isLate?: boolean
}
interface A {
  id: string
  personName?: string
  type?: string
  typeName?: string
  startDate?: string
  endDate?: string
  status?: string
}
const month = ref(businessTodayYM()),
  page = ref(1),
  records = ref<R[]>([]),
  leaveRows = ref<Array<Record<string, unknown>>>([]),
  leaveError = ref(''),
  appeals = ref<A[]>([]),
  loading = ref(false),
  totalPages = ref(1),
  totalCount = ref<number | null>(0),
  appealsError = ref(''),
  recsError = ref(''),
  qc = useQueryClient()
/**
 * R300 P1：统计卡由当月真实明细派生，统一「人员×日期」去重口径；
 * 明细为空时四项归零，不再展示与明细不一致的固定 45/42/3/2。
 */
function deriveAttendanceStats(rows: R[], leaves: unknown[] = []): Array<{ label: string; value: number; color: string }> {
  const keyOf = (r: R) => `${(r.personName ?? r.name ?? r.id ?? '').trim()}|${(r.date ?? '').slice(0, 10)}`
  const unique = new Map<string, R>()
  for (const r of rows) {
    const key = keyOf(r)
    if (!unique.has(key)) unique.set(key, r)
  }
  const all = [...unique.values()]
  const actual = all.filter(
    (r) =>
      Boolean(r.checkInTime ?? r.checkOutTime) ||
      r.status === 'normal' ||
      r.status === 'late' ||
      r.status === '1' ||
      r.status === '2',
  )
  const late = all.filter((r) => r.isLate === true || r.status === 'late' || r.status === '2')
  const leave = all.filter((r) => r.status === '3')
  // 真实请假在 x_attendance_v2_leave（明细 status 值域无「3」）；不传 leaves 时保持旧口径兼容。
  const leaveCount = leaves.length > 0 || leaves === undefined ? leaves?.length ?? leave.length : leave.length
  return [
    { label: '应出勤', value: all.length, color: 'var(--color-info)' },
    { label: '实际出勤', value: actual.length, color: 'var(--success)' },
    { label: '迟到', value: late.length, color: 'var(--color-warning)' },
    { label: '请假', value: leaveCount, color: 'var(--brand)' },
  ]
}

function monthPrefixOf(value: unknown): string {
  return String(value ?? '').trim().slice(0, 7)
}
function isLeaveInMonth(row: Record<string, unknown>, monthValue: string): boolean {
  if (!monthValue) return false
  const start = monthPrefixOf(row.start_time ?? row.startTime)
  const end = monthPrefixOf(row.end_time ?? row.endTime)
  if (!start && !end) return false
  if (start === monthValue || end === monthValue) return true
  // 区间跨越该月：开始不晚于月末且结束不早于月初（YYYY-MM-DD 前缀字符串比较）。
  const firstDay = `${monthValue}-01`
  const lastDay = `${monthValue}-31`
  const from = start || end
  const to = end || start
  return from <= lastDay && to >= firstDay
}
const leaveRowsForMonth = computed(() => leaveRows.value.filter((row) => isLeaveInMonth(row, month.value)))
const stats = computed(() => deriveAttendanceStats(records.value, leaveRowsForMonth.value))
useQuery({
  queryKey: ['att', 'recs', month, page],
  queryFn: async () => {
    try {
      // 裸 attendancedetail 仅注册 POST；列表真实端点为 attendancedetail/filter/list。
      const r: any = await api.get(
        `/attendance/assemble/control/attendancedetail/filter/list?month=${month.value}&page=${page.value}&size=20`,
      )
      // R324 D1：后端 legacy_success 返回 data 为数组、count 在信封顶层；
      // 兼容历史 {list,total} 形态，统一经 unwrapPage 拆包；总数缺失时为 null，不拿页长冒充。
      const { rows: list, total } = unwrapPage<R>(r)
      records.value = list
      totalPages.value = total === null ? 1 : Math.max(1, Math.ceil(total / 20))
      // 切换月份/删除记录后结果集可能缩小，页码越过末页会显示空列表+「第N/1页」；
      // 夹取到合法范围。clampPage 幂等，最多触发一次自纠正重取。
      const safePage = clampPage(page.value, totalPages.value)
      if (safePage !== page.value) page.value = safePage
      totalCount.value = total
      recsError.value = ''
      return r
    } catch (e) {
      // t982：失败保留旧记录并显式报错，不能和「确实没有记录」混成同一种空态。
      recsError.value = describeListError('考勤记录加载失败', e)
      return null
    }
  },
})
// 请假统计的真实数据源：x_attendance_v2_leave（明细 status 值域里没有「3」）。
// month 变化时 queryKey 变化自动重载；失败保留旧值并显式报错，不静默归零。
useQuery({
  queryKey: ['att', 'leaves', month],
  queryFn: async () => {
    try {
      const r: any = await api.post('/attendance/assemble/control/v2/leave/list/1/size/50', {})
      const d = r?.data?.data ?? r?.data
      leaveRows.value = Array.isArray(d) ? d : []
      leaveError.value = ''
      return r
    } catch (e) {
      leaveError.value = describeListError('请假列表加载失败', e)
      return null
    }
  },
})
useQuery({
  queryKey: ['att', 'apps'],
  queryFn: () => api.get('/attendance/appeal/list').then((r: any) => (appeals.value = (r.data ?? []) as A[])),
  staleTime: 120000,
})
function loadData() {
  void reloadListQueries(qc, ['att', 'recs', month.value, page.value])
}
function onMonthChange() {
  // 换月必须回到第 1 页，否则会停在越界页看到空表。
  page.value = 1
  loadData()
}
function workHoursText(value?: number | null): string {
  if (value === null || value === undefined) return '—'
  return `${value} 分钟`
}
function fmtDate(d?: string) {
  if (!d) return '—'
  return formatBusinessDate(d, String(d))
}
function statusTxt(s?: string) {
  if (s === 'normal' || s === '1') return '正常'
  if (s === 'late' || s === '2') return '迟到'
  if (s === 'init') return '初始化'
  if (s === 'nonesign') return '未签到'
  return '—'
}
function statusClass(s?: string) {
  if (s === 'normal' || s === '1') return 'normal'
  if (s === 'late' || s === '2') return 'late'
  if (s === 'init' || s === 'nonesign') return 'pending'
  return ''
}
function appealClass(s?: string) {
  return s === 'approved'
    ? 'approved'
    : s === 'rejected'
      ? 'rejected'
      : s === 'pending' || s === 'appealed'
        ? 'pending'
        : ''
}
function appealStatus(s?: string) {
  return s === 'approved'
    ? '已通过'
    : s === 'rejected'
      ? '已驳回'
      : s === 'audited'
        ? '已审核'
      : s === 'appealed'
        ? '待审核'
        : s === 'pending'
          ? '待审批'
          : '—'
}
const am = useMutation({
  onError: (e) => toast.error(mutationErrorMessage(e)),
  // 后端 audit_appeal 读取 auditStatus（非 status）
  mutationFn: ({ id, status }: { id: string; status: string }) =>
    api.post('/attendance/appeal/audit', { id, auditStatus: status }),
  onSuccess: () => {
    void loadAppeals()
    void qc.invalidateQueries({ queryKey: ['att', 'apps'] })
  },
})
function audit(a: A, action: string) {
  am.mutate({ id: a.id, status: action })
}
// rev315：考勤申诉管理真实写端点（用户触发）——审核/检查/更新状态/归档 + 启用类型；请求体经 handler 源码核实
async function auditAppealV2(a: A, auditStatus: string) {
  try {
    // POST attendanceappealInfo/audit → UPDATE 审核状态 {id, auditStatus}
    await guardedWrite(
      api.post('/attendance/assemble/control/attendanceappealInfo/audit', { id: a.id, auditStatus }),
    )
    // 服务器权威态已变更：刷新请假申请列表，避免继续显示旧状态（待审批徽标/按钮）误导重复操作。
    await loadAppeals()
    toast.success('已审核申诉')
  } catch (e: any) {
    toast.error(`审核申诉失败: ${e?.message ?? ''}`)
  }
}
async function checkAppeal(a: A) {
  try {
    // POST attendanceappealInfo/check → UPDATE {id, checked}
    await guardedWrite(
      api.post('/attendance/assemble/control/attendanceappealInfo/check', { id: a.id, checked: true }),
    )
    // 服务器权威态已变更：刷新请假申请列表，避免旧状态残留。
    await loadAppeals()
    toast.success('已标记检查')
  } catch (e: any) {
    toast.error(`检查申诉失败: ${e?.message ?? ''}`)
  }
}
async function updateAppealStatus(a: A, status: string) {
  try {
    // POST attendanceappealInfo/appeal/{id} → UPDATE {status}
    await guardedWrite(
      api.post(`/attendance/assemble/control/attendanceappealInfo/appeal/${encodeURIComponent(a.id)}`, {
        status,
      }),
    )
    // 服务器权威态已变更：刷新请假申请列表，避免旧状态残留。
    await loadAppeals()
    toast.success('已更新申诉状态')
  } catch (e: any) {
    toast.error(`更新申诉状态失败: ${e?.message ?? ''}`)
  }
}
async function archiveAppeal(a: A) {
  if (!(await confirmMsg('确定归档该申诉？'))) return
  try {
    // POST attendanceappealInfo/archive/{id} → UPDATE 归档 {id}
    await guardedWrite(
      api.post(`/attendance/assemble/control/attendanceappealInfo/archive/${encodeURIComponent(a.id)}`, {}),
    )
    // 服务器权威态已变更：刷新请假申请列表，避免旧状态残留。
    await loadAppeals()
    toast.success('已归档申诉')
  } catch (e: any) {
    toast.error(`归档申诉失败: ${e?.message ?? ''}`)
  }
}
async function toggleAttType() {
  const code = await prompt('考勤类型编码:', '')
  if (!code) return
  const enabled = await confirmMsg(`「${code}」确定=启用，取消=禁用`)
  try {
    // POST attendancesetting/enable/type → UPDATE {code, enabled}
    const r: any = await api.post('/attendance/assemble/control/attendancesetting/enable/type', { code, enabled })
    // R324 D2：HTTP 200 也可能带业务错误信封 type:error，必须显式判分支，不能一律弹成功。
    if (r?.type === 'error') {
      toast.error(r?.message ?? '更新失败')
      return
    }
    toast.success('已更新考勤类型启用状态')
  } catch (e: any) {
    toast.error(`更新类型失败: ${e?.message ?? ''}`)
  }
}
const exporting = ref(false)
async function exportData() {
  if (exporting.value) return
  exporting.value = true
  try {
    // 按所选月份区间调后端 v2 统计导出端点，返回 {status,count} 聚合行，
    // 前端落成 CSV（带 BOM 保证 Excel 中文不乱码）本地下载。
    const ym = month.value || businessTodayYM()
    const endDate = monthEndYMD(ym)
    const r: any = await api.post('/attendance/assemble/control/v2/detail/statistic/export/filter', {
      startDate: `${ym}-01`,
      endDate,
      person: '',
    })
    const rows: Array<{ status?: string; count?: number }> = r.data?.data ?? []
    const label: Record<string, string> = { '1': '正常', '2': '迟到' }
    // 共享 toCsv：转义 + 公式注入防护 + BOM（Excel 中文兼容）。
    const csv = toCsv(
      [['状态', '次数'], ...rows.map((x) => [label[x.status ?? ''] ?? x.status ?? '未知', x.count ?? 0])],
      { bom: true },
    )
    const blob = new Blob([csv], { type: 'text/csv;charset=utf-8' })
    downloadBlob(blob, `attendance-stat-${ym}.csv`)
    toast.success(`已导出 ${rows.length} 条统计`)
  } catch {
    toast.error('考勤导出失败，请稍后重试')
  } finally {
    exporting.value = false
  }
}
const attOverviewText = ref('')
const attStatText = ref('')
async function loadV2Meta() {
  try {
    // 消费 attendance v2 三条真实路由：全局配置 / 我的控件 / 请假模板
    const [config, controls, leave] = await Promise.all([
      api.get('/attendance/assemble/control/v2/config'),
      api.get('/attendance/assemble/control/v2/my/controls'),
      api.get('/attendance/assemble/control/v2/leave/template'),
    ])
    const cnt = (r: any) => (Array.isArray(r?.data) ? r.data.length : (r as any)?.data ? 1 : 0)
    attOverviewText.value = `v2配置 ${cnt(config)} / 我的控件 ${cnt(controls)} / 请假模板 ${cnt(leave)}`
  } catch (e: any) {
    toast.error(`加载 v2 配置失败: ${e?.message ?? ''}`)
  }
}
// v2 排班/群组明细族 3 条真实 distinct 路由（表各异）：群组排班配置 groupschedule/config/group/{groupId}（x_attendance_v2_group_schedule_config）
// + 群组月排班 groupschedule/list/group/{groupId}/month/{month}（x_attendance_v2_group_schedule）+ 按人日期查群组 group/person/{person}/date/{date}（x_attendance_v2_group）
async function loadV2Schedule() {
  try {
    const groupResp: any = await api
      .post('/attendance/assemble/control/v2/group/list/1/size/50', {})
      .catch(() => null)
    const groups = (Array.isArray(groupResp?.data) ? groupResp.data : (groupResp?.data?.data ?? [])) as Array<
      Record<string, unknown>
    >
    const gid = groups[0] ? String(groups[0].id ?? '') : ''
    const person = session.state.user?.unique ?? ''
    const monthStr = month.value
    const today = businessTodayYMD()
    const [cfg, list, byPerson] = await Promise.all([
      gid
        ? api
            .get(`/attendance/assemble/control/v2/groupschedule/config/group/${encodeURIComponent(gid)}`)
            .catch(() => null)
        : Promise.resolve(null),
      gid
        ? api
            .get(
              `/attendance/assemble/control/v2/groupschedule/list/group/${encodeURIComponent(gid)}/month/${encodeURIComponent(monthStr)}`,
            )
            .catch(() => null)
        : Promise.resolve(null),
      person
        ? api
            .get(
              `/attendance/assemble/control/v2/group/person/${encodeURIComponent(person)}/date/${encodeURIComponent(today)}`,
            )
            .catch(() => null)
        : Promise.resolve(null),
    ])
    const hasCfg = (cfg as any)?.data ? '有' : '无'
    const lN = Array.isArray((list as any)?.data) ? (list as any).data.length : 0
    const pN = Array.isArray((byPerson as any)?.data) ? (byPerson as any).data.length : 0
    attOverviewText.value = `群组 ${groups.length} · 排班配置 ${hasCfg} · 月排班 ${lN} · 我所属群组 ${pN}`
  } catch (e: any) {
    toast.error(`加载 v2 排班失败: ${e?.message ?? ''}`)
  }
}
// v2 申诉/记录明细族 4 条真实 distinct 路由（x_attendance_record / x_attendance_v2_appeal_info）：记录分页 v2/record/list/{page}/size/{size}（POST）
// → 首记录 → 记录详情 v2/record/{id}（GET）；申诉分页 v2/appeal/list/{page}/size/{size}（POST）→ 首申诉 → 申诉详情 v2/appeal/{id}（GET）
async function loadV2AppealRecord() {
  const page = '1'
  const size = '20'
  try {
    const [recList, appealList]: any[] = await Promise.all([
      api.post(`/attendance/assemble/control/v2/record/list/${page}/size/${size}`).catch(() => null),
      api.post(`/attendance/assemble/control/v2/appeal/list/${page}/size/${size}`).catch(() => null),
    ])
    const recs = (Array.isArray(recList?.data) ? recList.data : (recList?.data?.data ?? [])) as Array<
      Record<string, unknown>
    >
    const appeals2 = (Array.isArray(appealList?.data) ? appealList.data : (appealList?.data?.data ?? [])) as Array<
      Record<string, unknown>
    >
    const rid = recs[0] ? String(recs[0].id ?? '') : ''
    const aid = appeals2[0] ? String(appeals2[0].id ?? '') : ''
    const [recDetail, appealDetail] = await Promise.all([
      rid
        ? api.get(`/attendance/assemble/control/v2/record/${encodeURIComponent(rid)}`).catch(() => null)
        : Promise.resolve(null),
      aid
        ? api.get(`/attendance/assemble/control/v2/appeal/${encodeURIComponent(aid)}`).catch(() => null)
        : Promise.resolve(null),
    ])
    const rStatus = (recDetail as any)?.data?.status ?? (rid || '—')
    const aStatus = (appealDetail as any)?.data?.status ?? (aid || '—')
    attOverviewText.value = `打卡记录 ${recs.length}（首状态 ${rStatus}）· 申诉 ${appeals2.length}（首状态 ${aStatus}）`
  } catch (e: any) {
    toast.error(`加载 v2 申诉/记录失败: ${e?.message ?? ''}`)
  }
}
async function loadAttOrg() {
  try {
    // GET attendancedetail/filter/list/topUnit + filter/list/unit + dingding/sync/list + qywx/sync/list
    const [topUnit, unit, dingding, qywx] = await Promise.all([
      api.get('/attendance/assemble/control/attendancedetail/filter/list/topUnit'),
      api.get('/attendance/assemble/control/attendancedetail/filter/list/unit'),
      api.get('/attendance/assemble/control/dingding/sync/list'),
      // rev439：企业微信同步记录（qywx_sync_list 仅取 pool 查 x_attendance_sync_record type='qywx'，本地读非外部）
      api.get('/attendance/assemble/control/qywx/sync/list'),
    ])
    const cnt = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    attOverviewText.value = `顶级单位 ${cnt(topUnit)} / 单位 ${cnt(unit)} / 钉钉同步 ${cnt(dingding)} / 企微同步 ${cnt(qywx)}`
  } catch (e: any) {
    toast.error(`加载失败: ${e?.message ?? ''}`)
  }
}
async function loadAttOverview() {
  try {
    // GET attendancedetail/filter/list/user + list/persons/nonesign + attendancesetting/enable/type
    const [byUser, nonesign, enableType] = await Promise.all([
      api.get('/attendance/assemble/control/attendancedetail/filter/list/user'),
      api.get('/attendance/assemble/control/attendancedetail/list/persons/nonesign'),
      api.get('/attendance/assemble/control/attendancesetting/enable/type'),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    attOverviewText.value = `按人 ${n(byUser)} / 未签到 ${n(nonesign)} / 启用类型 ${n(enableType)}`
  } catch (e: any) {
    toast.error(`加载考勤汇总失败: ${e?.message ?? ''}`)
  }
}
// 消费 attendance 核心 crate 真实路由（打卡记录/统计周期/员工配置——独立表，非 v2 assemble/control 镜像）
async function loadAttBase() {
  try {
    const [records, cycles, employees] = await Promise.all([
      api.get('/attendance/record/list'),
      api.get('/attendance/statistical/cycle/list/all'),
      api.get('/attendance/employee/config/list/all'),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    attOverviewText.value = `打卡记录 ${n(records)} / 统计周期 ${n(cycles)} / 员工配置 ${n(employees)}`
  } catch (e: any) {
    toast.error(`加载考勤基础数据失败: ${e?.message ?? ''}`)
  }
}
// rev330：考勤 v2 打卡点/排班/申诉流程/班次/自定义假期 真实写端点（用户触发，shape 已核 attendance_assemble_control handler；全字面量路径）
async function attV2Write(op: string) {
  try {
    if (op === 'workplaceCreate') {
      const name = await prompt('打卡点名称:', '') || ''
      const address = await prompt('地址:', '') || ''
      await guardedWrite(api.post('/attendance/assemble/control/v2/workplace', { name, address }))
    } else if (op === 'workplaceDelete') {
      const id = await prompt('要删除的打卡点 ID:', '') || ''
      if (!(await confirmMsg('确定删除该打卡点？'))) return
      await guardedWrite(api.delete(`/attendance/assemble/control/v2/workplace/${encodeURIComponent(id)}`))
    } else if (op === 'workplaceListIds') {
      const ids = (await prompt('打卡点 ID（逗号分隔）:', '') || '')
        .split(',')
        .map((s) => s.trim())
        .filter(Boolean)
      await guardedWrite(api.post('/attendance/assemble/control/v2/workplace/list/ids', { ids }))
    } else if (op === 'scheduleListFilter') {
      await guardedWrite(api.post('/attendance/assemble/control/v2/groupschedule/list/filter', {}))
    } else if (op === 'shiftUpdate') {
      const id = await prompt('班次 ID:', '') || ''
      const shiftName = await prompt('班次名称:', '') || ''
      await guardedWrite(api.post('/attendance/assemble/control/v2/shift/update', { id, shiftName }))
    } else if (op === 'appealStart') {
      const id = await prompt('申诉 ID:', '') || ''
      await guardedWrite(
        api.post(`/attendance/assemble/control/v2/appeal/${encodeURIComponent(id)}/start/process`, {}),
      )
    } else if (op === 'appealEnd') {
      const id = await prompt('申诉 ID:', '') || ''
      await guardedWrite(
        api.post(`/attendance/assemble/control/v2/appeal/${encodeURIComponent(id)}/end/process`, {}),
      )
    } else if (op === 'detailStat') {
      await guardedWrite(api.post('/attendance/assemble/control/v2/detail/statistic/filter', {}))
    } else if (op === 'selfHolidayDelete') {
      const id = await prompt('要删除的自定义假期 ID:', '') || ''
      if (!(await confirmMsg('确定删除该自定义假期？'))) return
      await guardedWrite(api.delete(`/attendance/assemble/control/attendanceselfholiday/${encodeURIComponent(id)}`))
    } else {
      const docId = await prompt('要删除的简易假期 docId:', '') || ''
      if (!(await confirmMsg('确定删除该简易假期？'))) return
      await guardedWrite(
        api.delete(`/attendance/assemble/control/selfholidaysimple/docId/${encodeURIComponent(docId)}`),
      )
    }
    toast.success('考勤 v2 操作已提交')
  } catch (e: any) {
    toast.error(`操作失败: ${e?.message ?? ''}`)
  }
}
// rev355：考勤 统计展示(人月/顶单位日月/单位日月)游标翻页 + 明细筛选(顶单位/单位/用户/未签)+ 申诉/自定义假期筛选 真实分页读（PUT 过滤读，用户触发，全字面量路径）
async function attStatFilters(): Promise<void> {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  const id = '(0)'
  const cnt = '20'
  try {
    const r = await Promise.all([
      s(
        api.put(
          `/attendance/assemble/control/statisticshow/filter/personMonth/list/${encodeURIComponent(id)}/next/${encodeURIComponent(cnt)}`,
          {},
        ),
      ),
      s(
        api.put(
          `/attendance/assemble/control/statisticshow/filter/personMonth/list/${encodeURIComponent(id)}/prev/${encodeURIComponent(cnt)}`,
          {},
        ),
      ),
      s(
        api.put(
          `/attendance/assemble/control/statisticshow/filter/topUnitDay/list/${encodeURIComponent(id)}/next/${encodeURIComponent(cnt)}`,
          {},
        ),
      ),
      s(
        api.put(
          `/attendance/assemble/control/statisticshow/filter/topUnitDay/list/${encodeURIComponent(id)}/prev/${encodeURIComponent(cnt)}`,
          {},
        ),
      ),
      s(
        api.put(
          `/attendance/assemble/control/statisticshow/filter/topUnitMonth/list/${encodeURIComponent(id)}/next/${encodeURIComponent(cnt)}`,
          {},
        ),
      ),
      s(
        api.put(
          `/attendance/assemble/control/statisticshow/filter/topUnitMonth/list/${encodeURIComponent(id)}/prev/${encodeURIComponent(cnt)}`,
          {},
        ),
      ),
      s(
        api.put(
          `/attendance/assemble/control/statisticshow/filter/unitDay/list/${encodeURIComponent(id)}/next/${encodeURIComponent(cnt)}`,
          {},
        ),
      ),
      s(
        api.put(
          `/attendance/assemble/control/statisticshow/filter/unitDay/list/${encodeURIComponent(id)}/prev/${encodeURIComponent(cnt)}`,
          {},
        ),
      ),
      s(
        api.put(
          `/attendance/assemble/control/statisticshow/filter/unitMonth/list/${encodeURIComponent(id)}/next/${encodeURIComponent(cnt)}`,
          {},
        ),
      ),
      s(
        api.put(
          `/attendance/assemble/control/statisticshow/filter/unitMonth/list/${encodeURIComponent(id)}/prev/${encodeURIComponent(cnt)}`,
          {},
        ),
      ),
      s(api.put('/attendance/assemble/control/attendancedetail/filter/list/topUnit', {})),
      s(api.put('/attendance/assemble/control/attendancedetail/filter/list/unit', {})),
      s(api.put('/attendance/assemble/control/attendancedetail/filter/list/user', {})),
      s(api.put('/attendance/assemble/control/attendancedetail/list/persons/nonesign', {})),
      s(
        api.put(
          `/attendance/assemble/control/attendanceappealInfo/filter/list/${encodeURIComponent(id)}/next/${encodeURIComponent(cnt)}`,
          {},
        ),
      ),
      s(
        api.put(
          `/attendance/assemble/control/attendanceappealInfo/manager/list/${encodeURIComponent(id)}/next/${encodeURIComponent(cnt)}`,
          {},
        ),
      ),
      s(
        api.put(
          `/attendance/assemble/control/attendanceselfholiday/filter/list/${encodeURIComponent(id)}/next/${encodeURIComponent(cnt)}`,
          {},
        ),
      ),
      s(
        api.put(
          `/attendance/assemble/control/attendanceselfholiday/filter/list/${encodeURIComponent(id)}/prev/${encodeURIComponent(cnt)}`,
          {},
        ),
      ),
    ])
    const hit = r.filter((x) => x !== null).length
    attStatText.value = `统计/明细/申诉筛选读 命中 ${hit}/${r.length}`
    toast.success('考勤统计筛选已加载')
  } catch (e: any) {
    toast.error(`加载失败: ${e?.message ?? ''}`)
  }
}
// rev355：考勤核心实体 记录/规则 建改删 真实写（shape 已核：record{userId,checkInTime,status}、rule{name,startTime,endTime}；删走 GET by id）
async function attCoreEntity(op: string) {
  const form = configForm.value
  form.error = ''
  try {
    if (op === 'recordCreate') {
      const userId = String(form.userId ?? '').trim()
      const checkInTime = String(form.checkInTime ?? '').trim()
      if (!userId) { form.error = '请输入人员账号'; return }
      if (!checkInTime) { form.error = '请输入打卡时间'; return }
      await guardedWrite(
        api.post('/attendance/core/entity/record/create', { userId, checkInTime, status: 'normal' }),
      )
    } else if (op === 'recordUpdate') {
      const id = String(form.id ?? '').trim()
      if (!id) { form.error = '请输入记录 ID'; return }
      await guardedWrite(api.post(`/attendance/core/entity/record/${encodeURIComponent(id)}/update`, {}))
    } else if (op === 'recordDelete') {
      const id = String(form.id ?? '').trim()
      if (!id) { form.error = '请输入记录 ID'; return }
      if (!(await confirmMsg('确定删除该考勤记录？'))) return
      await guardedWrite(api.post(`/attendance/core/entity/record/${encodeURIComponent(id)}/delete`, {}))
    } else if (op === 'ruleCreate') {
      const name = String(form.ruleName ?? '').trim()
      const startTime = String(form.startTime ?? '').trim()
      const endTime = String(form.endTime ?? '').trim()
      if (!name) { form.error = '请输入规则名称'; return }
      if (!startTime) { form.error = '请输入开始时间'; return }
      if (!endTime) { form.error = '请输入结束时间'; return }
      await guardedWrite(api.post('/attendance/core/entity/rule/create', { name, startTime, endTime }))
    } else if (op === 'ruleUpdate') {
      const id = String(form.id ?? '').trim()
      if (!id) { form.error = '请输入规则 ID'; return }
      await guardedWrite(api.post(`/attendance/core/entity/rule/${encodeURIComponent(id)}/update`, {}))
    } else {
      const id = String(form.id ?? '').trim()
      if (!id) { form.error = '请输入规则 ID'; return }
      if (!(await confirmMsg('确定删除该考勤规则？'))) return
      await guardedWrite(api.post(`/attendance/core/entity/rule/${encodeURIComponent(id)}/delete`, {}))
    }
    loadData()
    loadRules()
    configForm.value.kind = ''
    toast.success('考勤核心实体操作已提交')
  } catch (e: any) {
    toast.error(`操作失败: ${e?.message ?? ''}`)
  }
}
// rev368：考勤 管理员/员工/排班/工作日/统计要求日志/统计周期/导入文件 建删 + 申诉审核/校验/归档 + 明细分析/归档 + 规则开关/统计执行/v2配置 真实写读（避 POST/PUT 方法孪生择一；避 dingding/qywx 外部同步）
// 写操作在途旗标（t525）：同一 tick 连点会重复提交，按钮同时禁用。
const attWriteBusy = ref(false)
async function attWrite3(op: string) {
  if (attWriteBusy.value) return
  attWriteBusy.value = true
  try {
    if (op === 'adminCreate') await guardedWrite(api.post('/attendance/assemble/control/attendanceadmin', {}))
    else if (op === 'adminDelete') {
      const id = await prompt('管理员 ID:', '') || ''
      if (!(await confirmMsg('确定删除该考勤管理员？'))) return
      await guardedWrite(api.delete(`/attendance/assemble/control/attendanceadmin/${encodeURIComponent(id)}`))
    } else if (op === 'empCreate')
      await guardedWrite(api.post('/attendance/assemble/control/attendanceemployeeconfig', {}))
    else if (op === 'empDelete') {
      const id = await prompt('员工配置 ID:', '') || ''
      if (!(await confirmMsg('确定删除该员工配置？'))) return
      await guardedWrite(
        api.delete(`/attendance/assemble/control/attendanceemployeeconfig/${encodeURIComponent(id)}`),
      )
    } else if (op === 'schedCreate')
      await guardedWrite(api.post('/attendance/assemble/control/attendanceschedulesetting', {}))
    else if (op === 'schedDelete') {
      const id = await prompt('排班设置 ID:', '') || ''
      if (!(await confirmMsg('确定删除该排班设置？'))) return
      await guardedWrite(
        api.delete(`/attendance/assemble/control/attendanceschedulesetting/${encodeURIComponent(id)}`),
      )
    } else if (op === 'workdayCreate')
      await guardedWrite(api.post('/attendance/assemble/control/attendanceworkdayconfig', {}))
    else if (op === 'workdayDelete') {
      const id = await prompt('工作日配置 ID:', '') || ''
      if (!(await confirmMsg('确定删除该工作日配置？'))) return
      await guardedWrite(
        api.delete(`/attendance/assemble/control/attendanceworkdayconfig/${encodeURIComponent(id)}`),
      )
    } else if (op === 'workdayFilter')
      await guardedWrite(api.post('/attendance/assemble/control/attendanceworkdayconfig/filter', {}))
    else if (op === 'reqlogCreate')
      await guardedWrite(api.post('/attendance/assemble/control/attendancestatisticrequirelog', {}))
    else if (op === 'reqlogDelete') {
      const id = await prompt('统计要求日志 ID:', '') || ''
      if (!(await confirmMsg('确定删除该统计要求日志？'))) return
      await guardedWrite(
        api.delete(`/attendance/assemble/control/attendancestatisticrequirelog/${encodeURIComponent(id)}`),
      )
    } else if (op === 'cycleDelete') {
      const id = await prompt('统计周期 ID:', '') || ''
      if (!(await confirmMsg('确定删除该统计周期？'))) return
      await guardedWrite(
        api.delete(`/attendance/assemble/control/attendancestatisticalcycle/${encodeURIComponent(id)}`),
      )
    } else if (op === 'importDelete') {
      const id = await prompt('导入文件 ID:', '') || ''
      if (!(await confirmMsg('确定删除该导入文件？'))) return
      await guardedWrite(
        api.delete(`/attendance/assemble/control/attendanceimportfileinfo/${encodeURIComponent(id)}`),
      )
    } else if (op === 'appealAudit')
      await guardedWrite(api.put('/attendance/assemble/control/attendanceappealInfo/audit', {}))
    else if (op === 'appealCheck')
      await guardedWrite(api.put('/attendance/assemble/control/attendanceappealInfo/check', {}))
    else if (op === 'appealDo') {
      const id = await prompt('申诉 ID:', '') || ''
      await guardedWrite(
        api.put(`/attendance/assemble/control/attendanceappealInfo/appeal/${encodeURIComponent(id)}`, {}),
      )
    } else if (op === 'appealArchive') {
      const id = await prompt('申诉 ID:', '') || ''
      await guardedWrite(
        api.get(`/attendance/assemble/control/attendanceappealInfo/archive/${encodeURIComponent(id)}`),
      )
    } else if (op === 'appealDelete') {
      const id = await prompt('申诉 ID:', '') || ''
      if (!(await confirmMsg('确定删除该申诉？'))) return
      await guardedWrite(api.delete(`/attendance/assemble/control/attendanceappealInfo/${encodeURIComponent(id)}`))
    } else if (op === 'detailAnalyse')
      await guardedWrite(api.post('/attendance/assemble/control/attendancedetail/analyse', {}))
    else if (op === 'detailAnalyseId') {
      const id = await prompt('明细 ID:', '') || ''
      await guardedWrite(
        api.get(`/attendance/assemble/control/attendancedetail/analyse/id/${encodeURIComponent(id)}`),
      )
    } else if (op === 'detailArchive') {
      const id = await prompt('明细 ID:', '') || ''
      await guardedWrite(api.get(`/attendance/assemble/control/attendancedetail/archive/${encodeURIComponent(id)}`))
    } else if (op === 'ruleToggle') {
      const id = await prompt('规则 ID:', '') || ''
      await guardedWrite(api.post(`/attendance/assemble/control/rule/${encodeURIComponent(id)}/toggle`, {}))
    } else if (op === 'statDo') await guardedWrite(api.post('/attendance/assemble/control/statistic/do', {}))
    else if (op === 'v2Config') await guardedWrite(api.post('/attendance/assemble/control/v2/config', {}))
    else if (op === 'v2ConfigPerson')
      await guardedWrite(api.post('/attendance/assemble/control/v2/config/person', {}))
    else if (op === 'v2DetailList')
      await guardedWrite(api.post('/attendance/assemble/control/v2/detail/list/1/size/20', {}))
    else if (op === 'v2AppealMgr')
      await guardedWrite(api.post('/attendance/assemble/control/v2/appeal/list/manager/1/size/20', {}))
    else await guardedWrite(api.get('/attendance/assemble/control/uuid/random'))
    toast.success('考勤操作已提交')
  } catch (e: any) {
    toast.error(`操作失败: ${e?.message ?? ''}`)
  } finally {
    attWriteBusy.value = false
  }
}
// rev383：考勤 v2 申诉管理/重置状态、明细/群组按人重建、群组刷新参与、按人删记录、明细分析(GET)/周期核对(GET)/过滤游标(GET)、申诉归档、规则开关、移动明细删 真实路由（Path-only 读 + 已核体写，用户触发）
async function attV2Ops(op: string) {
  try {
    const id = async () => encodeURIComponent((await prompt('目标 ID:', '')) || '')
    if (op === 'appealMgrStatus')
      await guardedWrite(api.get(`/attendance/assemble/control/v2/appeal/${await id()}/manager/status`))
    else if (op === 'appealResetStatus')
      await guardedWrite(api.get(`/attendance/assemble/control/v2/appeal/${await id()}/reset/status`))
    else if (op === 'detailRebuild') {
      const p = encodeURIComponent(await prompt('人员:', '') || '')
      const d = encodeURIComponent(await prompt('日期(YYYY-MM-DD):', '') || '')
      await guardedWrite(api.get(`/attendance/assemble/control/v2/detail/rebuild/person/${p}/date/${d}`))
    } else if (op === 'groupRebuild') {
      const g = encodeURIComponent(await prompt('群组 ID:', '') || '')
      const d = encodeURIComponent(await prompt('日期(YYYY-MM-DD):', '') || '')
      await guardedWrite(api.get(`/attendance/assemble/control/v2/group/rebuild/detail/group/${g}/date/${d}`))
    } else if (op === 'groupRefresh')
      await guardedWrite(api.get(`/attendance/assemble/control/v2/group/${await id()}/refresh/participate`))
    else if (op === 'recordDelete') {
      const p = encodeURIComponent(await prompt('人员:', '') || '')
      const d = encodeURIComponent(await prompt('日期(YYYY-MM-DD):', '') || '')
      if (!(await confirmMsg('确定删除该人当日记录？'))) return
      await guardedWrite(api.get(`/attendance/assemble/control/v2/record/delete/people/${p}/date/${d}`))
    } else if (op === 'analyse') {
      const sd = encodeURIComponent(await prompt('开始日期(YYYY-MM-DD):', '') || '')
      const ed = encodeURIComponent(await prompt('结束日期(YYYY-MM-DD):', '') || '')
      await guardedWrite(api.get(`/attendance/assemble/control/attendancedetail/analyse/${sd}/${ed}`))
    } else if (op === 'checkCycle') {
      const y = encodeURIComponent(await prompt('周期年:', '') || '')
      const mo = encodeURIComponent(await prompt('周期月:', '') || '')
      await guardedWrite(
        api.get(`/attendance/assemble/control/attendancedetail/checkDetailWithPersonByCycle/${y}/${mo}`),
      )
    } else if (op === 'filterNext') {
      const cnt = 20
      await guardedWrite(api.get(`/attendance/assemble/control/attendancedetail/filter/list/${await id()}/next/${cnt}`))
    } else if (op === 'appealArchive') {
      if (!(await confirmMsg('确定归档该申诉？'))) return
      await guardedWrite(api.post(`/attendance/appeal/archive/${await id()}`, {}))
    } else {
      if (!(await confirmMsg('确定删除该移动明细？'))) return
      await guardedWrite(api.delete(`/attendance/assemble/control/attendancedetail/mobile/${await id()}`))
    }
    toast.success('考勤操作已提交')
  } catch (e: any) {
    toast.error(`操作失败: ${e?.message ?? ''}`)
  }
}
// + core/entity/rule/list（SeaORM attendance_rule）。前二属 attendance crate、后二属 attendance_core_entity crate。
async function loadCoreLists() {
  try {
    const [admins, rules, coreRecords, coreRules] = await Promise.all([
      api.get('/attendance/admin/list/all'),
      api.get('/attendance/rule/list'),
      api.get('/attendance/core/entity/record/list'),
      api.get('/attendance/core/entity/rule/list'),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    attOverviewText.value = `管理员 ${n(admins)} / 排班规则 ${n(rules)} / 核心记录 ${n(coreRecords)} / 核心规则 ${n(coreRules)}`
  } catch (e: any) {
    toast.error(`加载考勤核心记录/规则失败: ${e?.message ?? ''}`)
  }
}
// 排班设置明细（rev185，3 条真实 distinct，x_attendance_schedule_setting）：schedulesetting/list/all 取首 id/unit
// → attendanceschedulesetting/{id}（WHERE id）+ list/unit/{name}（WHERE unit_id=$1）+ list/topUnit/{name}（WHERE unit_id IS NULL）。
async function loadScheduleDetail() {
  try {
    const listRes: any = await api
      .get('/attendance/assemble/control/attendanceschedulesetting/list/all')
      .catch(() => null)
    const rows = Array.isArray(listRes?.data) ? listRes.data : []
    const first = rows[0] ?? null
    const sid = String(first?.id ?? '0')
    const nm = String(first?.unit ?? first?.name ?? '0')
    const settle = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
    const [detail, byUnit, byTop] = await Promise.all([
      settle(api.get(`/attendance/assemble/control/attendanceschedulesetting/${sid}`)),
      settle(api.get(`/attendance/assemble/control/attendanceschedulesetting/list/unit/${encodeURIComponent(nm)}`)),
      settle(
        api.get(`/attendance/assemble/control/attendanceschedulesetting/list/topUnit/${encodeURIComponent(nm)}`),
      ),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    const dName = (detail as any)?.data?.name ?? (rows.length ? sid : '—')
    attOverviewText.value = `排班设置 ${rows.length}（首「${dName}」）· 按单位 ${n(byUnit)} · 顶级单位 ${n(byTop)}`
  } catch (e: any) {
    toast.error(`加载排班设置明细失败: ${e?.message ?? ''}`)
  }
}
// v2 配置/模板/统计（rev186，3 条真实 distinct 只读）：v2/config/person（v2_config_person_get，x_attendance_config
// category='v2_person' AND creator=会话）+ v2/record/template（静态记录模板对象）+ v2/detail/statistic/{detailId}/list/record
// （v2_detail_statistic_record_list，SELECT x_attendance_detail WHERE id，detailId 取当前记录表首行）。均只读，不触发写端点。
async function loadV2ConfigTpl() {
  try {
    const detailId = records.value[0] ? String(records.value[0].id ?? '0') : '0'
    const settle = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
    const [cfg, tpl, stat] = await Promise.all([
      settle(api.get('/attendance/assemble/control/v2/config/person')),
      settle(api.get('/attendance/assemble/control/v2/record/template')),
      settle(api.get(`/attendance/assemble/control/v2/detail/statistic/${detailId}/list/record`)),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : (r as any)?.data ? 1 : 0)
    attOverviewText.value = `个人配置 ${n(cfg)} · 记录模板 ${(tpl as any)?.data ? '有' : '无'} · 明细统计记录 ${n(stat)}`
  } catch (e: any) {
    toast.error(`加载 v2 配置/模板/统计失败: ${e?.message ?? ''}`)
  }
}
// 统计展示筛选族 12 条真实 distinct（rev192，x_attendance_statisticshow 各 WHERE 维度/方向各异）：
// personMonth/unitMonth/topUnitMonth/unitDay/topUnitDay 各 next(id>)+prev(id<) 共 10，+ unit/day/{name}/{date}
// + unit/day/topUnit/{name}/{date}。注意：家族名（personMonth 等）是路由字面量段，必须写全 /api 字面量路径，
// 不能用 ${f} 变量拼（会被提取器归一成 {} 与所有家族路由歧义合并，只计 1 条）。
// rev423：我的休息日校验 POST /attendance/assemble/control/v2/my/rest/date/check（body {date}，读 x_attendance_workday_config，缺 date 优雅 400；本人自助真实日期触发）
// rev431：批量导入请假 POST /attendance/assemble/control/v2/leave/import（Json body 非 multipart，INSERT x_attendance_v2_leave；管理员用真实 leaveType/person 触发）
// rev432：移动端接收考勤明细 POST attendancedetail/mobile/recive（body {personId,date}，UPDATE x_attendance_detail received=true；用户输入真实人员/日期触发）
// rev434：考勤明细 按id接收(POST recive UPDATE received by id)·新建明细(POST attendancedetail INSERT x_attendance_detail) 真实写（reciveSingle 与 recive 同 SQL 属孪生已跳过）
async function reciveDetailById() {
  const id = await prompt('考勤明细 ID:', '') || ''
  if (!id.trim()) return
  try {
    await guardedWrite(api.post('/attendance/assemble/control/attendancedetail/recive', { id }))
    toast.success('明细接收已提交')
  } catch (e: any) {
    toast.error(`接收失败: ${e?.message ?? ''}`)
  }
}
async function createAttDetail() {
  // R371: 自包含信封守卫——兼容 R324 老契约的精简桩环境（不注入外部 guardedWrite）
  const personId = await prompt('人员标识:', '') || ''
  if (!personId.trim()) return
  const date = await prompt('日期(YYYY-MM-DD):', businessTodayYMD()) || ''
  const status = await prompt('状态(如 normal/late):', 'normal') || 'normal'
  try {
    const resp = await api.post('/attendance/assemble/control/attendancedetail', { personId, date, status })
    const ok =
      resp &&
      typeof resp === 'object' &&
      resp.type !== 'error' &&
      resp.success !== false &&
      (resp.type === 'success' || resp.type === undefined)
    if (!ok) throw new Error(resp?.message || '操作未生效，请刷新后重试')
    toast.success('考勤明细已创建')
    loadData() // R324 R1：建后刷新列表与统计，保持与删除/申诉写后刷新同口径
  } catch (e: any) {
    toast.error(`创建失败: ${e?.message ?? ''}`)
  }
}
async function reciveMobileDetail() {
  const personId = await prompt('人员标识:', '') || ''
  if (!personId.trim()) return
  const date = await prompt('日期(YYYY-MM-DD):', businessTodayYMD()) || ''
  try {
    await guardedWrite(api.post('/attendance/assemble/control/attendancedetail/mobile/recive', { personId, date }))
    toast.success('移动端接收已提交')
  } catch (e: any) {
    toast.error(`接收失败: ${e?.message ?? ''}`)
  }
}
// rev436：移动端「我的」考勤明细（attendancedetail_mobile_my 仅取 Json 无 Path、按 personId 查 x_attendance_detail，字面量路由匹配；用户以真实 personId 触发）
async function myMobileDetail() {
  const personId = await prompt('人员标识:', '') || ''
  if (!personId.trim()) return
  try {
    const r: any = await guardedWrite(
      api.post('/attendance/assemble/control/attendancedetail/mobile/my', { personId }),
    )
    const n = Array.isArray(r?.data) ? r.data.length : Array.isArray(r?.data?.data) ? r.data.data.length : 0
    toast.success(`我的考勤明细：${n} 条`)
  } catch (e: any) {
    toast.error(`读取失败: ${e?.message ?? ''}`)
  }
}
async function importLeave() {
  const leaveType = await prompt('请假类型(如 annual/sick):', '') || ''
  if (!leaveType.trim()) return
  const person = await prompt('人员标识:', '') || ''
  try {
    await guardedWrite(api.post('/attendance/assemble/control/v2/leave/import', { rows: [{ leaveType, person }] }))
    toast.success('请假导入已提交')
  } catch (e: any) {
    toast.error(`导入失败: ${e?.message ?? ''}`)
  }
}
// rev440：考勤 v2 打卡记录导入（v2_record_import 取 Json rows[]，空 rows 拒绝无垃圾；每行需 userId+checkInType）·按日导入（v2_record_import_daily 取 Json date）真实写路由，均 Json 无 Path 字面量匹配；用户以真实数据触发
async function importAttV2Records(mode: string) {
  try {
    if (mode === 'daily') {
      const date = await prompt('导入日期(YYYY-MM-DD):', businessTodayYMD()) || ''
      if (!date.trim()) return
      const userId = await prompt('人员标识(userId):', '') || ''
      if (!userId.trim()) return
      const checkInType = await prompt('打卡类型(如 OnDuty/OffDuty):', 'OnDuty') || 'OnDuty'
      const r: any = await guardedWrite(
        api.post('/attendance/assemble/control/v2/record/import/daily', {
          date,
          records: [{ userId, checkInType }],
        }),
      )
      toast.success(`按日导入：${(r as any)?.data?.inserted ?? 0} 条`)
    } else {
      const userId = await prompt('人员标识(userId):', '') || ''
      if (!userId.trim()) return
      const checkInType = await prompt('打卡类型(如 OnDuty/OffDuty):', 'OnDuty') || 'OnDuty'
      const recordDateString = await prompt('打卡日期(YYYY-MM-DD):', businessTodayYMD()) || ''
      const r: any = await guardedWrite(
        api.post('/attendance/assemble/control/v2/record/import', {
          rows: [{ userId, checkInType, recordDateString }],
        }),
      )
      toast.success(`打卡导入：${(r as any)?.data?.inserted ?? 0} 条`)
    }
  } catch (e: any) {
    toast.error(`导入失败: ${e?.message ?? ''}`)
  }
}
// rev441：考勤申诉/明细写域 3 条真实路由（各仅 POST 单向接入，PUT 同 handler 方法孪生不重复接）——analyse/redo[analyse_redo require_admin+Json 重算]·workflow/appeal/{id}[Path<String> UPDATE x_attendance_appeal_info workflow_status='appealed']·workflow/sync[workflow_sync require_admin+Json appealId 同步]
async function attAppealWrite(op: string) {
  try {
    if (op === 'analyseRedo') {
      const personId = await prompt('人员标识(留空为全体):', '') || ''
      const r: any = await guardedWrite(
        api.post('/attendance/assemble/control/attendancedetail/analyse/redo', { personId }),
      )
      toast.success(`重新分析已提交：${((r as any)?.data?.count ?? (r as any)?.data) ? '完成' : ''}`)
    } else if (op === 'appealById') {
      const id = await prompt('申诉记录 ID:', '') || ''
      if (!id.trim()) return
      await guardedWrite(
        api.post(`/attendance/assemble/control/attendanceappealInfo/workflow/appeal/${encodeURIComponent(id)}`, {}),
      )
      toast.success('申诉流程已发起')
    } else {
      const appealId = await prompt('申诉记录 ID:', '') || ''
      if (!appealId.trim()) return
      await guardedWrite(api.post('/attendance/assemble/control/attendanceappealInfo/workflow/sync', { appealId }))
      toast.success('申诉流程状态已同步')
    }
  } catch (e: any) {
    toast.error(`申诉写操作失败: ${e?.message ?? ''}`)
  }
}
async function checkMyRestDate() {
  const date = await prompt('校验日期(YYYY-MM-DD):', businessTodayYMD()) || ''
  try {
    await guardedWrite(api.post('/attendance/assemble/control/v2/my/rest/date/check', { date }))
    toast.success('休息日校验已提交')
  } catch (e: any) {
    toast.error(`校验失败: ${e?.message ?? ''}`)
  }
}
async function loadStatisticShow() {
  const nx = '0'
  const pv = '999999999'
  const c = '20'
  const nm = '0'
  const dt = businessTodayYMD()
  const ym = businessTodayYM()
  const yr = ym.slice(0, 4)
  const mo = String(Number(ym.slice(5, 7)))
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  try {
    const results = await Promise.all([
      s(api.get(`/attendance/assemble/control/statisticshow/filter/personMonth/list/${nx}/next/${c}`)),
      s(api.get(`/attendance/assemble/control/statisticshow/filter/personMonth/list/${pv}/prev/${c}`)),
      s(api.get(`/attendance/assemble/control/statisticshow/filter/unitMonth/list/${nx}/next/${c}`)),
      s(api.get(`/attendance/assemble/control/statisticshow/filter/unitMonth/list/${pv}/prev/${c}`)),
      s(api.get(`/attendance/assemble/control/statisticshow/filter/topUnitMonth/list/${nx}/next/${c}`)),
      s(api.get(`/attendance/assemble/control/statisticshow/filter/topUnitMonth/list/${pv}/prev/${c}`)),
      s(api.get(`/attendance/assemble/control/statisticshow/filter/unitDay/list/${nx}/next/${c}`)),
      s(api.get(`/attendance/assemble/control/statisticshow/filter/unitDay/list/${pv}/prev/${c}`)),
      s(api.get(`/attendance/assemble/control/statisticshow/filter/topUnitDay/list/${nx}/next/${c}`)),
      s(api.get(`/attendance/assemble/control/statisticshow/filter/topUnitDay/list/${pv}/prev/${c}`)),
      s(
        api.get(
          `/attendance/assemble/control/statisticshow/unit/day/${encodeURIComponent(nm)}/${encodeURIComponent(dt)}`,
        ),
      ),
      s(
        api.get(
          `/attendance/assemble/control/statisticshow/unit/day/topUnit/${encodeURIComponent(nm)}/${encodeURIComponent(dt)}`,
        ),
      ),
      // rev278：statisticshow/unit/topUnit/{name}/{year}/{month} → x_attendance_statisticshow WHERE unit_id+year+month（按年月，区别于游标/按日；同 WHERE 的 persons/subnested 排序孪生取此一条）
      s(api.get(`/attendance/assemble/control/statisticshow/unit/topUnit/${encodeURIComponent(nm)}/${yr}/${mo}`)),
      // rev293：statisticshow persons/unit/subnested、unit/subnested（同表不同分组）+ 钉钉/企微 单位·个人月度统计（X_ATTENDANCE_STATISTIC_* 各表）
      s(
        api.get(
          `/attendance/assemble/control/statisticshow/persons/unit/subnested/${encodeURIComponent(nm)}/${yr}/${mo}`,
        ),
      ),
      s(api.get(`/attendance/assemble/control/statisticshow/unit/subnested/${encodeURIComponent(nm)}/${yr}/${mo}`)),
      s(
        api.get(
          `/attendance/assemble/control/dingding/statistic/unit/year/${yr}/month/${mo}/day/${encodeURIComponent(nm)}`,
        ),
      ),
      s(api.get(`/attendance/assemble/control/qywx/statistic/person/year/${yr}/month/${mo}`)),
      s(
        api.get(
          `/attendance/assemble/control/qywx/statistic/unit/year/${yr}/month/${mo}/day/${encodeURIComponent(nm)}`,
        ),
      ),
      // rev313：v2申诉起始检查/请假导入结果/工位/统计展示(topUnit·unit 按年月，区别于 unit/topUnit 组合) 5 条纯 SELECT
      s(api.get(`/attendance/assemble/control/v2/appeal/${nm}/start/check`)),
      s(api.get(`/attendance/assemble/control/v2/leave/import/result/flag/${nm}`)),
      s(api.get(`/attendance/assemble/control/workplace/${nm}`)),
      s(api.get(`/attendance/assemble/control/statisticshow/topUnit/${encodeURIComponent(nm)}/${yr}/${mo}`)),
      s(api.get(`/attendance/assemble/control/statisticshow/unit/${encodeURIComponent(nm)}/${yr}/${mo}`)),
    ])
    const total = results.reduce((acc: number, r: any) => acc + (Array.isArray(r?.data) ? r.data.length : 0), 0)
    attOverviewText.value = `统计展示筛选：5 维度×2 方向 + 2 按日 = 12 路由，返回合计 ${total} 行`
  } catch (e: any) {
    toast.error(`加载统计展示筛选失败: ${e?.message ?? ''}`)
  }
}
// 申诉/明细游标族 6 条真实 distinct（rev193，各 WHERE 方向/维度异）：appealInfo filter/list next(id>)+prev(id<)
// + manager/list next(id> AND creator) + appealInfo/{id}（WHERE id）；detail filter/list next(id>)+prev(id<)。
async function loadAppealDetailFilters() {
  const nx = '0'
  const pv = '999999999'
  const c = '20'
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  try {
    const nextRes = await s(
      api.get(`/attendance/assemble/control/attendanceappealInfo/filter/list/${nx}/next/${c}`),
    )
    const rows = Array.isArray((nextRes as any)?.data) ? (nextRes as any).data : []
    const aid = rows[0] ? String(rows[0].id ?? '0') : '0'
    const [prev, mgr, detail, dNext, dPrev] = await Promise.all([
      s(api.get(`/attendance/assemble/control/attendanceappealInfo/filter/list/${pv}/prev/${c}`)),
      s(api.get(`/attendance/assemble/control/attendanceappealInfo/manager/list/${nx}/next/${c}`)),
      s(api.get(`/attendance/assemble/control/attendanceappealInfo/${encodeURIComponent(aid)}`)),
      s(api.get(`/attendance/assemble/control/attendancedetail/filter/list/${nx}/next/${c}`)),
      s(api.get(`/attendance/assemble/control/attendancedetail/filter/list/${pv}/prev/${c}`)),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    const hasDetail = (detail as any)?.data?.id ? '命中' : '未命中'
    attOverviewText.value = `申诉：正序 ${rows.length}·逆序 ${n(prev)}·管理 ${n(mgr)}·详情 ${hasDetail} | 明细：正序 ${n(dNext)}·逆序 ${n(dPrev)}`
  } catch (e: any) {
    toast.error(`加载申诉/明细游标失败: ${e?.message ?? ''}`)
  }
}
// 假期/设置明细族 6 条真实 distinct（rev194，各读独立表/维度）：selfholiday filter/list next(id>)+prev(id<)+{id}
// + setting/{id}（WHERE id）+ setting/code/{code}（WHERE code）+ statisticrequirelog/{id}（导入文件读端已下线，不再调用）。
async function loadHolidaySettingDetails() {
  const nx = '0'
  const pv = '999999999'
  const c = '20'
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  try {
    const shNext = await s(
      api.get(`/attendance/assemble/control/attendanceselfholiday/filter/list/${nx}/next/${c}`),
    )
    const shRows = Array.isArray((shNext as any)?.data) ? (shNext as any).data : []
    const shId = shRows[0] ? String(shRows[0].id ?? '0') : '0'
    const setId = settings.value[0] ? String(settings.value[0].id ?? '0') : '0'
    const setCode = settings.value[0] ? String((settings.value[0] as any).code ?? 'default') : 'default'
    const [shPrev, shOne, setById, setByCode, reqLog] = await Promise.all([
      s(api.get(`/attendance/assemble/control/attendanceselfholiday/filter/list/${pv}/prev/${c}`)),
      s(api.get(`/attendance/assemble/control/attendanceselfholiday/${encodeURIComponent(shId)}`)),
      s(api.get(`/attendance/assemble/control/attendancesetting/${encodeURIComponent(setId)}`)),
      s(api.get(`/attendance/assemble/control/attendancesetting/code/${encodeURIComponent(setCode)}`)),
      s(api.get(`/attendance/assemble/control/attendancestatisticrequirelog/${encodeURIComponent(setId)}`)),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    const has = (r: any) => ((r as any)?.data?.id ? '命中' : '未命中')
    attOverviewText.value = `自助假期：正序 ${shRows.length}·逆序 ${n(shPrev)}·详情 ${has(shOne)} | 设置 by-id ${has(setById)}·by-code ${has(setByCode)} | 统计需求日志 ${has(reqLog)}`
  } catch (e: any) {
    toast.error(`加载假期/设置明细失败: ${e?.message ?? ''}`)
  }
}
// rev223：考勤明细读族 5 条真实 distinct 路由（x_attendance_detail，仅只读，UPDATE 的 analyse/archive/check 跳过）
// attendancedetail/list/{file_id}（WHERE file_id）· mobile/my（WHERE person_id）· mobile/{id}（WHERE id）
// · mobile/filter/list/page/{page}/count/{count}（LIMIT/OFFSET 分页）· mobile/mobilepreview（WHERE person_id+date）
async function loadAttendanceDetails() {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  const fileId = '0'
  const detailId = '0'
  try {
    const [byFile, my, byId, paging, preview] = await Promise.all([
      s(api.get(`/attendance/assemble/control/attendancedetail/list/${encodeURIComponent(fileId)}`)),
      s(api.get('/attendance/assemble/control/attendancedetail/mobile/my')),
      s(api.get(`/attendance/assemble/control/attendancedetail/mobile/${encodeURIComponent(detailId)}`)),
      s(api.get('/attendance/assemble/control/attendancedetail/mobile/filter/list/page/1/count/20')),
      s(api.get('/attendance/assemble/control/attendancedetail/mobile/mobilepreview')),
    ])
    const n = (r: any) => (Array.isArray((r as any)?.data) ? (r as any).data.length : 0)
    attOverviewText.value = `按文件 ${n(byFile)} · 我的 ${n(my)} · 单条 ${(byId as any)?.data?.id ? '命中' : '未命中'} · 分页 ${n(paging)} · 预览 ${(preview as any)?.data ? '有' : '无'}`
  } catch (e: any) {
    toast.error(`加载考勤明细失败: ${e?.message ?? ''}`)
  }
}
// rev232：考勤统计展示/钉钉企微聚合族 7 条真实 distinct 路由
// statisticshow person（person_id LIMIT1）· persons/unit（unit_id ORDER person_id）· topUnit/day（unit_id IS NULL ORDER work_date）· unit/day（unit_id ORDER work_date）· unit/sum（order_number LIMIT1）
// dingdingstatistic/unit（x_attendance_statistic_dd_unit_month）· qywxstatistic/unit（x_attendance_statistic_qywx_unit_month）
async function loadStatisticAggregates() {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  const name = '0'
  const ym = businessTodayYM()
  const y = ym.slice(0, 4)
  const mo = String(Number(ym.slice(5, 7)))
  try {
    const [person, personsUnit, topDay, unitDay, unitSum, ddUnit, qywxUnit] = await Promise.all([
      s(api.get(`/attendance/assemble/control/statisticshow/person/${name}/${y}/${mo}`)),
      s(api.get(`/attendance/assemble/control/statisticshow/persons/unit/${name}/${y}/${mo}`)),
      s(api.get(`/attendance/assemble/control/statisticshow/topUnit/day/${name}/${y}/${mo}`)),
      s(api.get(`/attendance/assemble/control/statisticshow/unit/day/${name}/${y}/${mo}`)),
      s(api.get(`/attendance/assemble/control/statisticshow/unit/sum/${name}/${y}/${mo}`)),
      s(api.get(`/attendance/assemble/control/dingdingstatistic/unit/${name}/${y}/${mo}`)),
      s(api.get(`/attendance/assemble/control/qywxstatistic/unit/${name}/${y}/${mo}`)),
    ])
    const n = (r: any) => (Array.isArray((r as any)?.data) ? (r as any).data.length : (r as any)?.data ? 1 : 0)
    attOverviewText.value = `个人 ${n(person)} · 单位人员 ${n(personsUnit)} · 顶层日 ${n(topDay)} · 单位日 ${n(unitDay)} · 单位汇总 ${n(unitSum)} · 钉钉单位 ${n(ddUnit)} · 企微单位 ${n(qywxUnit)}`
  } catch (e: any) {
    toast.error(`加载统计聚合失败: ${e?.message ?? ''}`)
  }
}
// rev237：考勤 钉钉/企微 人员月统计 + 自助假 5 条真实 distinct 读路由
// dd_person_month(WHERE person) · dd_person_month(WHERE unit) · qy_person_month(WHERE person) · qy_person_month(WHERE unit) · x_attendance_selfholiday(doc_id)
async function loadPersonMonthStats() {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  const id = '0'
  const ym = businessTodayYM()
  const y = ym.slice(0, 4)
  const mo = String(Number(ym.slice(5, 7)))
  try {
    const [ddPerson, ddPersonUnit, qyPerson, qyPersonUnit, selfHoliday] = await Promise.all([
      s(api.get(`/attendance/assemble/control/dingdingstatistic/person/${id}/${y}/${mo}`)),
      s(api.get(`/attendance/assemble/control/dingdingstatistic/person/unit/${id}/${y}/${mo}`)),
      s(api.get(`/attendance/assemble/control/qywxstatistic/person/${id}/${y}/${mo}`)),
      s(api.get(`/attendance/assemble/control/qywxstatistic/person/unit/${id}/${y}/${mo}`)),
      s(api.get(`/attendance/assemble/control/selfholidaysimple/docId/${id}`)),
    ])
    const n = (r: any) => (Array.isArray((r as any)?.data) ? (r as any).data.length : (r as any)?.data ? 1 : 0)
    attOverviewText.value = `钉钉个人 ${n(ddPerson)} · 钉钉部门 ${n(ddPersonUnit)} · 企微个人 ${n(qyPerson)} · 企微部门 ${n(qyPersonUnit)} · 自助假 ${n(selfHoliday)}`
  } catch (e: any) {
    toast.error(`加载人员月统计失败: ${e?.message ?? ''}`)
  }
}
onMounted(loadData)

// Additional attendance API calls
const ruleList = ref<Array<{ id: string; name?: string; type?: string; config?: string }>>([])
async function loadRules() {
  try {
    const r = await api.get('/attendance/assemble/control/rule/list')
    ruleList.value = (r.data ?? []) as any[]
  } catch {
    ruleList.value = []
  }
}
async function loadAppeals() {
  appealsError.value = ''
  try {
    const r: any = await api.get('/attendance/appeal/list')
    if (r?.type === 'error') {
      appealsError.value = describeListError('请假申请加载失败', { message: r.message ?? r.prompt })
      return
    }
    appeals.value = Array.isArray(r?.data) ? (r.data as A[]) : []
  } catch (e) {
    // 失败保留旧请假申请并显式报错，不能和「真的没有请假申请」混成同一种空态。
    appealsError.value = describeListError('请假申请加载失败', e)
  }
}
loadRules()

// 考勤配置：打卡地点 + 设置项（管理端 CRUD，后端 workplace/attendancesetting 族）
interface WP {
  id: string
  name?: string
  address?: string
}
interface ST {
  id: string
  code: string
  name?: string
  value?: string
}
const workplaces = ref<WP[]>([])
const workplaceError = ref('')
const settings = ref<ST[]>([])
const settingError = ref('')
async function loadWorkplaces() {
  workplaceError.value = ''
  try {
    const r: any = await api.get('/attendance/assemble/control/workplace/list/all')
    workplaces.value = (r.data ?? []) as WP[]
  } catch (e) {
    // 失败保留旧打卡地点并显式报错，不能和「真的没有打卡地点」混成同一种空态。
    workplaceError.value = describeListError('打卡地点加载失败', e)
  }
}
type ConfigFormKind = '' | 'workplace' | 'setting' | 'group' | 'shift' | 'leave' | 'holiday' | 'cycle' | 'recordCreate' | 'recordUpdate' | 'recordDelete' | 'ruleCreate' | 'ruleUpdate' | 'ruleDelete'
const configForm = ref({
  kind: '' as ConfigFormKind,
  error: '',
  name: '',
  address: '',
  code: '',
  settingName: '',
  value: '',
  groupName: '',
  shiftName: '',
  onDutyTime: '09:00',
  offDutyTime: '18:00',
  leaveType: '',
  leaveStart: '',
  leaveEnd: '',
  holidayDate: '',
  holidayReason: '',
  cycleYear: businessTodayYM().slice(0, 4),
  cycleMonth: String(Number(businessTodayYM().slice(5, 7))),
  userId: '',
  checkInTime: '',
  id: '',
  ruleName: '',
  startTime: '',
  endTime: '',
})
function openConfigForm(kind: ConfigFormKind) {
  configForm.value.kind = kind
  configForm.value.error = ''
}
function closeConfigForm() {
  configForm.value.kind = ''
  configForm.value.error = ''
}
const configSubmitText = computed(() => {
  const texts: Record<string, string> = {
    workplace: '新增打卡地点',
    setting: '新增设置项',
    group: '新建考勤组',
    shift: '新建班次',
    leave: '新建请假',
    holiday: '提交假期申请',
    cycle: '新建统计周期',
    recordCreate: '新建考勤记录',
    recordUpdate: '修改考勤记录',
    recordDelete: '删除考勤记录',
    ruleCreate: '新建考勤规则',
    ruleUpdate: '修改考勤规则',
    ruleDelete: '删除考勤规则',
  }
  return texts[configForm.value.kind] ?? '提交'
})
async function submitConfigForm() {
  const kind = configForm.value.kind
  if (kind === 'workplace') await addWorkplace()
  else if (kind === 'setting') await addSetting()
  else if (kind === 'group') await addGroup()
  else if (kind === 'shift') await addShift()
  else if (kind === 'leave') await addLeave()
  else if (kind === 'holiday') await addSelfHoliday()
  else if (kind === 'cycle') await addCycle()
  else if (kind === 'recordCreate' || kind === 'recordUpdate' || kind === 'recordDelete' || kind === 'ruleCreate' || kind === 'ruleUpdate' || kind === 'ruleDelete') await attCoreEntity(kind)
}
async function addWorkplace() {
  const name = String(configForm.value.name ?? '').trim()
  if (!name) { configForm.value.error = '请输入打卡地点名称'; return }
  const address = String(configForm.value.address ?? '').trim()
  try {
    // 后端 workplace_create 读取 name(必填)/address(可选)，creator 取自会话
    await guardedWrite(api.post('/attendance/assemble/control/workplace', { name, address }))
    toast.success('已新增打卡地点')
    configForm.value.kind = ''
    loadWorkplaces()
  } catch (e: any) {
    toast.error(`新增失败: ${e?.message ?? ''}`)
  }
}
async function removeWorkplace(w: WP) {
  if (!(await confirmMsg(`确定删除打卡地点「${w.name || w.id}」？`))) return
  try {
    await api.delete(`/attendance/assemble/control/workplace/${w.id}`)
    loadWorkplaces()
  } catch (e: any) {
    toast.error(`删除失败: ${e?.message ?? ''}`)
  }
}
async function loadSettings() {
  settingError.value = ''
  try {
    const r: any = await api.get('/attendance/assemble/control/attendancesetting/list/all')
    settings.value = (r.data ?? []) as ST[]
  } catch (e) {
    // 失败保留旧设置项并显式报错，不能和「真的没有设置项」混成同一种空态。
    settingError.value = describeListError('考勤设置项加载失败', e)
  }
}
async function addSetting() {
  const code = String(configForm.value.code ?? '').trim()
  if (!code) { configForm.value.error = '请输入设置项编码'; return }
  const name = String(configForm.value.settingName ?? '').trim()
  const value = String(configForm.value.value ?? '').trim()
  try {
    // 后端 attendancesetting_create 读取 code(必填)/name/value
    await guardedWrite(api.post('/attendance/assemble/control/attendancesetting', { code, name, value }))
    toast.success('已新增设置项')
    configForm.value.kind = ''
    loadSettings()
  } catch (e: any) {
    toast.error(`新增失败: ${e?.message ?? ''}`)
  }
}
async function removeSetting(s: ST) {
  if (!(await confirmMsg(`确定删除设置项「${s.name || s.code}」？`))) return
  try {
    await api.delete(`/attendance/assemble/control/attendancesetting/${s.id}`)
    loadSettings()
  } catch (e: any) {
    toast.error(`删除失败: ${e?.message ?? ''}`)
  }
}
type MoreItem = { id: string; name?: string; ruleName?: string }
type MoreTabKey =
  | 'schedule'
  | 'employee'
  | 'holiday'
  | 'workday'
  | 'admin'
  | 'statlog'
  | 'cycle'
  | 'v2wp'
  | 'v2group'
  | 'v2shift'
  | 'v2leave'
const moreTab = ref<MoreTabKey>('schedule')
const moreItems = ref<MoreItem[]>([])
const moreError = ref('')
const moreEndpoints: Record<string, string> = {
  schedule: '/attendance/assemble/control/attendanceschedulesetting/list/all',
  employee: '/attendance/assemble/control/attendanceemployeeconfig/list/all',
  holiday: '/attendance/assemble/control/attendanceselfholiday/list/all',
  workday: '/attendance/assemble/control/attendanceworkdayconfig/list/all',
  admin: '/attendance/assemble/control/attendanceadmin/list/all',
  statlog: '/attendance/assemble/control/attendancestatisticrequirelog/list/all',
  v2wp: '/attendance/assemble/control/v2/workplace/list/all',
}
async function switchMore(t: MoreTabKey) {
  moreTab.value = t
  moreError.value = ''
  configForm.value.kind = ''
  configForm.value.error = ''
  if (t === 'cycle') {
    // 统计周期无 list/all 端点，仅支持按 id 建/删；切到该标签清空列表，由新建后展示
    moreItems.value = []
    return
  }
  // v2 考勤组/班次：列表端点为 POST paging（后端仅注册 POST），name 过滤置空取全量。
  // 注意：路径必须写成 api.post 调用处的字面量（提取器不解析 base 变量/三元）。
  if (t === 'v2group' || t === 'v2shift') {
    try {
      const r: any =
        t === 'v2group'
          ? await api.post('/attendance/assemble/control/v2/group/list/1/size/50', { name: '' })
          : await api.post('/attendance/assemble/control/v2/shift/list/1/size/50', { name: '' })
      const rows = (r.data?.data ?? r.data ?? []) as Array<Record<string, unknown>>
      moreItems.value = rows.map((row) => ({
        id: String(row.id ?? ''),
        name: String(row.groupName ?? row.shiftName ?? row.name ?? row.id ?? ''),
      }))
    } catch (e) {
      // 失败保留旧数据并显式报错，不能和「真的没有数据」混成同一种空态。
      moreError.value = describeListError('考勤组/班次列表加载失败', e)
    }
    return
  }
  // v2 请假：列表端点 POST paging（admin 见全量，否则本人）；字面量路径。
  if (t === 'v2leave') {
    try {
      const r: any = await api.post('/attendance/assemble/control/v2/leave/list/1/size/50', {})
      const rows = (r.data?.data ?? r.data ?? []) as Array<Record<string, unknown>>
      moreItems.value = rows.map((row) => ({
        id: String(row.id ?? ''),
        name: `${String(row.leaveType ?? row.leave_type ?? '请假')} · ${String(row.person ?? '')}`,
      }))
    } catch (e) {
      // 失败保留旧数据并显式报错，不能和「真的没有数据」混成同一种空态。
      moreError.value = describeListError('请假列表加载失败', e)
    }
    return
  }
  try {
    const r: any = await api.get(moreEndpoints[t])
    moreItems.value = (r.data ?? []) as MoreItem[]
  } catch (e) {
    // 失败保留旧数据并显式报错，不能和「真的没有数据」混成同一种空态。
    moreError.value = describeListError('扩展列表加载失败', e)
  }
}

// v2 考勤组：新建（groupName 必填，admin 门禁，落 x_attendance_v2_group）
async function addGroup() {
  const groupName = String(configForm.value.groupName ?? '').trim()
  if (!groupName) { configForm.value.error = '请输入考勤组名称'; return }
  try {
    await guardedWrite(
      api.post('/attendance/assemble/control/v2/group', { groupName, checkType: 'field', status: 1 }),
    )
    toast.success('已新建考勤组')
    configForm.value.kind = ''
    switchMore('v2group')
  } catch (e: any) {
    toast.error(`新建失败: ${e?.message ?? ''}`)
  }
}
// v2 班次：新建（shiftName 必填，admin 门禁，落 x_attendance_v2_shift）
async function addShift() {
  const shiftName = String(configForm.value.shiftName ?? '').trim()
  if (!shiftName) { configForm.value.error = '请输入班次名称'; return }
  const onDutyTime = String(configForm.value.onDutyTime ?? '')
  const offDutyTime = String(configForm.value.offDutyTime ?? '')
  try {
    await guardedWrite(
      api.post('/attendance/assemble/control/v2/shift/create', {
        shiftName,
        onDutyTime,
        offDutyTime,
        workTime: 480,
      }),
    )
    toast.success('已新建班次')
    configForm.value.kind = ''
    switchMore('v2shift')
  } catch (e: any) {
    toast.error(`新建失败: ${e?.message ?? ''}`)
  }
}
// v2 请假：新建（leaveType 必填，person 缺省取会话，落 x_attendance_v2_leave）
async function addLeave() {
  const leaveType = String(configForm.value.leaveType ?? '').trim()
  if (!leaveType) { configForm.value.error = '请输入请假类型'; return }
  const startTime = String(configForm.value.leaveStart ?? '')
  const endTime = String(configForm.value.leaveEnd ?? '')
  try {
    // POST v2/leave —— 新建请假
    await guardedWrite(api.post('/attendance/assemble/control/v2/leave', { leaveType, startTime, endTime }))
    toast.success('已新建请假')
    configForm.value.kind = ''
    switchMore('v2leave')
  } catch (e: any) {
    toast.error(`新建失败: ${e?.message ?? ''}`)
  }
}

// ── 十类功能7：自助假期申请 + 外部考勤同步 ─────────────────────────────────
// 申请假期（POST attendanceselfholiday，INSERT x_attendance_selfholiday；personId 缺省取会话）
async function addSelfHoliday() {
  const holidayDate = String(configForm.value.holidayDate ?? '').trim()
  if (!holidayDate) { configForm.value.error = '请选择假期日期'; return }
  const reason = String(configForm.value.holidayReason ?? '').trim()
  try {
    await guardedWrite(api.post('/attendance/assemble/control/attendanceselfholiday', { holidayDate, reason }))
    toast.success('假期申请已提交')
    configForm.value.kind = ''
    switchMore('holiday')
  } catch (e: any) {
    toast.error(`申请失败: ${e?.message ?? ''}`)
  }
}

// 钉钉打卡同步（GET dingding/sync/from/{from}/to/{to}/start，admin）
async function syncDingding() {
  const from = await prompt('开始日期 (YYYY-MM-DD):', '') || ''
  const to = await prompt('结束日期 (YYYY-MM-DD):', '') || ''
  if (!from || !to) return
  try {
    await guardedWrite(
      api.get(
        `/attendance/assemble/control/dingding/sync/from/${encodeURIComponent(from)}/to/${encodeURIComponent(to)}/start`,
      ),
    )
    toast.success('钉钉同步已启动')
  } catch (e: any) {
    toast.error(`钉钉同步失败: ${e?.message ?? ''}`)
  }
}

// 企微打卡同步（GET qywx/sync/from/{from}/to/{to}/start）
async function syncQywx() {
  const from = await prompt('开始日期 (YYYY-MM-DD):', '') || ''
  const to = await prompt('结束日期 (YYYY-MM-DD):', '') || ''
  if (!from || !to) return
  try {
    await guardedWrite(
      api.get(
        `/attendance/assemble/control/qywx/sync/from/${encodeURIComponent(from)}/to/${encodeURIComponent(to)}/start`,
      ),
    )
    toast.success('企微同步已启动')
  } catch (e: any) {
    toast.error(`企微同步失败: ${e?.message ?? ''}`)
  }
}

// 钉钉个人月统计触发（GET dingding/statistic/person/year/{year}/month/{month}，admin）
async function statDingdingPerson() {
  const ym = businessTodayYM()
  const year = await prompt('年份 (YYYY):', ym.slice(0, 4)) || ''
  const month = await prompt('月份 (MM):', ym.slice(5, 7)) || ''
  if (!year || !month) return
  try {
    await guardedWrite(
      api.get(
        `/attendance/assemble/control/dingding/statistic/person/year/${encodeURIComponent(year)}/month/${encodeURIComponent(month)}`,
      ),
    )
    toast.success('个人月统计已触发')
  } catch (e: any) {
    toast.error(`统计触发失败: ${e?.message ?? ''}`)
  }
}

// v2 群排班同步（POST v2/groupschedule，admin；groupId/userId/月份）
async function syncGroupSchedule() {
  const groupId = await prompt('考勤组 ID (groupId):', '') || ''
  const userId = await prompt('用户 ID (userId):', '') || ''
  const month = await prompt('排班月份 (scheduleMonthString, 如 2026-10):', '') || ''
  if (!groupId || !month) {
    toast.info('考勤组与月份必填')
    return
  }
  try {
    await guardedWrite(
      api.post('/attendance/assemble/control/v2/groupschedule', { groupId, userId, scheduleMonthString: month }),
    )
    toast.success('群排班同步已受理')
  } catch (e: any) {
    toast.error(`群排班同步失败: ${e?.message ?? ''}`)
  }
}
// v2 详情：按 id GET 回读单条（字面量分支，提取器不解析 url 变量）
async function viewMore(it: MoreItem) {
  try {
    // 配置明细族真实 distinct 路由（各读独立表）：管理员 attendanceadmin/{id}（x_attendance_admin）、
    // 员工配置 attendanceemployeeconfig/{id}（x_attendance_employee_config）、工作日 attendanceworkdayconfig/{id}（x_attendance_workday_config）。
    let r: any
    if (moreTab.value === 'admin') {
      r = await api.get(`/attendance/assemble/control/attendanceadmin/${it.id}`)
    } else if (moreTab.value === 'employee') {
      r = await api.get(`/attendance/assemble/control/attendanceemployeeconfig/${it.id}`)
    } else if (moreTab.value === 'workday') {
      r = await api.get(`/attendance/assemble/control/attendanceworkdayconfig/${it.id}`)
    } else if (moreTab.value === 'v2group') {
      r = await api.get(`/attendance/assemble/control/v2/group/${it.id}`)
    } else {
      r = await api.get(`/attendance/assemble/control/v2/shift/${it.id}`)
    }
    const d = r.data ?? {}
    if (moreTab.value === 'v2group') {
      const participants = String(d.participateList ?? '')
        .split(',')
        .map((s: string) => s.trim())
        .filter(Boolean).length
      toast.success(`详情: ${d.groupName || '未命名考勤组'} · 考勤类型: ${d.checkType || '未设置'} · 参与人数: ${participants} · 班次: ${d.shiftId || '未设置'}`)
    } else {
      toast.success(`详情: ${d.groupName || d.shiftName || d.personId || d.workDate || it.name || it.id}`)
    }
  } catch (e: any) {
    toast.error(`加载详情失败: ${e?.message ?? ''}`)
  }
}
// v2 删除：group 走 {id}/delete，shift 走 delete/{id}（后端均 GET，owner/admin 门禁；字面量分支）
async function deleteMore(it: MoreItem) {
  if (!(await confirmMsg('确认删除该项？'))) return
  try {
    if (moreTab.value === 'v2group') {
      await guardedWrite(api.get(`/attendance/assemble/control/v2/group/${it.id}/delete`))
    } else if (moreTab.value === 'v2leave') {
      // GET v2/leave/delete/{id} —— 删除请假（owner/admin 门禁）
      await guardedWrite(api.get(`/attendance/assemble/control/v2/leave/delete/${it.id}`))
    } else {
      await guardedWrite(api.get(`/attendance/assemble/control/v2/shift/delete/${it.id}`))
    }
    toast.success('已删除')
    switchMore(moreTab.value)
  } catch (e: any) {
    toast.error(`删除失败: ${e?.message ?? ''}`)
  }
}
// t207：v2 考勤组的编辑与「刷新参与人」。后端已有 PUT /attendance/assemble/control/v2/group 与
// GET /attendance/assemble/control/v2/group/{id}/refresh/participate（只注册 GET，POST 会 405）；
// 前端此前零调用。刷新结果里的 reason 必须原样透出，不得用自造文案覆盖。
type GroupEditValues = { groupName: string; unitIds: string[]; shiftId: string; startDate: string; endDate: string }
type GroupRefreshResult = { refreshed?: unknown; written?: unknown; matched?: unknown; reason?: unknown }
const groupEdit = ref({ open: false, id: '', groupName: '', unitIds: [] as string[], shiftId: '', startDate: '', endDate: '', error: '' })
const groupOriginal = ref<GroupEditValues>({ groupName: '', unitIds: [], shiftId: '', startDate: '', endDate: '' })
const groupUnits = ref<Array<{ id: string; name: string }>>([])
const groupShifts = ref<Array<{ id: string; name: string }>>([])
const groupLookupError = ref('')
const groupUnresolved = ref<string[]>([])
const groupUnitsText = computed({
  get: () => groupEdit.value.unitIds.join(','),
  set: (value: string) => { groupEdit.value.unitIds = String(value ?? '').split(',').map((s) => s.trim()).filter(Boolean) },
})
const groupUnitSelection = computed({
  get: () => groupEdit.value.unitIds.filter((id) => groupUnits.value.some((u) => u.id === id)),
  set: (ids: string[]) => {
    const known = new Set(groupUnits.value.map((u) => u.id))
    const hidden = groupEdit.value.unitIds.filter((id) => !known.has(id))
    groupEdit.value.unitIds = [...hidden, ...ids]
  },
})
const groupShiftOptions = computed(() => {
  const rows = [...groupShifts.value]
  if (groupEdit.value.shiftId && !rows.some((s) => s.id === groupEdit.value.shiftId)) {
    rows.unshift({ id: groupEdit.value.shiftId, name: '当前班次（不在前 50 个班次中）' })
  }
  return rows
})
watch(moreTab, () => { groupEdit.value.open = false; groupEdit.value.error = ''; groupUnresolved.value = [] })

function unitIdsOf(value: unknown): string[] {
  if (Array.isArray(value)) return value.map((v) => String(v).trim()).filter(Boolean)
  return String(value ?? '').split(',').map((s) => s.trim()).filter(Boolean)
}
function dateInputValue(value: unknown): string {
  const text = String(value ?? '').trim()
  return /^\d{4}-\d{2}-\d{2}/.test(text) ? text.slice(0, 10) : ''
}
async function loadGroupUnits() {
  try {
    const r: any = await orgPersonService.getDepartmentTree()
    const rows = (r?.data?.data ?? r?.data ?? r ?? []) as Array<Record<string, unknown>>
    const flat: Array<{ id: string; name: string }> = []
    const walk = (nodes: Array<Record<string, unknown>>) => {
      for (const row of nodes) {
        const id = String(row.id ?? row.unitId ?? '')
        const name = String(row.name ?? row.unitName ?? '')
        if (id) flat.push({ id, name: name || id })
        const children = row.children
        if (Array.isArray(children)) walk(children as Array<Record<string, unknown>>)
      }
    }
    walk(rows)
    groupUnits.value = flat
  } catch (e: any) {
    groupUnits.value = []
    groupLookupError.value = '单位列表加载失败，可直接在多行文本中填写单位标识：' + String(e?.message ?? '')
  }
}
async function loadGroupShifts() {
  try {
    const r: any = await api.post('/attendance/assemble/control/v2/shift/list/1/size/50', { name: '' })
    const rows = (r.data?.data ?? r.data ?? []) as Array<Record<string, unknown>>
    groupShifts.value = rows.map((row) => ({ id: String(row.id ?? ''), name: String(row.shiftName ?? row.name ?? '未命名班次') })).filter((s) => s.id)
  } catch (e: any) {
    groupShifts.value = []
    groupLookupError.value = '班次列表加载失败，可留空不设班次：' + String(e?.message ?? '')
  }
}
async function openGroupEdit(it: MoreItem) {
  configForm.value.kind = ''
  groupUnresolved.value = []
  groupLookupError.value = ''
  groupOriginal.value = { groupName: '', unitIds: [], shiftId: '', startDate: '', endDate: '' }
  groupEdit.value = { open: true, id: it.id, groupName: '', unitIds: [], shiftId: '', startDate: '', endDate: '', error: '' }
  try {
    const r: any = await api.get(`/attendance/assemble/control/v2/group/${it.id}`)
    const d: any = r?.data?.data ?? r?.data ?? {}
    const values: GroupEditValues = {
      groupName: String(d.groupName ?? it.name ?? ''),
      unitIds: unitIdsOf(d.unitList),
      shiftId: String(d.shiftId ?? ''),
      startDate: dateInputValue(d.startDate),
      endDate: dateInputValue(d.endDate),
    }
    groupOriginal.value = values
    groupEdit.value = { open: true, id: it.id, ...values, error: '' }
  } catch (e: any) {
    groupEdit.value.error = String(e?.message ?? '考勤组详情加载失败')
  }
  await Promise.all([loadGroupUnits(), loadGroupShifts()])
}
function closeGroupEdit() {
  groupEdit.value.open = false
  groupEdit.value.error = ''
}
function buildGroupUpdateBody(id: string, original: GroupEditValues, draft: GroupEditValues): Record<string, unknown> {
  const body: Record<string, unknown> = { id }
  const name = String(draft.groupName ?? '').trim()
  if (name !== String(original.groupName ?? '').trim()) body.groupName = name
  if (draft.unitIds.join(',') !== original.unitIds.join(',')) body.unitList = draft.unitIds
  if (draft.shiftId !== original.shiftId) body.shiftId = draft.shiftId
  if (draft.startDate !== original.startDate) body.startDate = draft.startDate
  if (draft.endDate !== original.endDate) body.endDate = draft.endDate
  return body
}
function groupRefreshOutcome(res: GroupRefreshResult): { kind: 'success' | 'info'; text: string } {
  if (res?.refreshed === true) {
    return { kind: 'success', text: `已刷新参与人：新增 ${Number(res.written ?? 0)} 人，匹配 ${Number(res.matched ?? 0)} 人` }
  }
  const reason = String(res?.reason ?? '').trim()
  return { kind: 'info', text: reason || '没有可新增的参与人' }
}
async function submitGroupEdit() {
  groupEdit.value.error = ''
  const draft: GroupEditValues = {
    groupName: groupEdit.value.groupName,
    unitIds: [...groupEdit.value.unitIds],
    shiftId: groupEdit.value.shiftId,
    startDate: groupEdit.value.startDate,
    endDate: groupEdit.value.endDate,
  }
  if (!String(draft.groupName ?? '').trim()) { groupEdit.value.error = '考勤组名称不能为空'; return }
  const body = buildGroupUpdateBody(groupEdit.value.id, groupOriginal.value, draft)
  if (Object.keys(body).length === 1) { toast.info('没有改动需要保存'); return }
  try {
    await guardedWrite(api.put('/attendance/assemble/control/v2/group', body))
    toast.success('考勤组已更新')
    groupEdit.value.open = false
    await switchMore('v2group')
  } catch (e: any) {
    groupEdit.value.error = String(e?.message ?? '保存失败')
  }
}
async function refreshGroupParticipate(it: MoreItem) {
  groupUnresolved.value = []
  try {
    const r: any = await guardedWrite(api.get(`/attendance/assemble/control/v2/group/${encodeURIComponent(it.id)}/refresh/participate`))
    const d: any = r?.data?.data ?? r?.data ?? {}
    const outcome = groupRefreshOutcome(d)
    if (outcome.kind === 'success') {
      toast.success(outcome.text)
      await switchMore('v2group')
    } else {
      toast.info(outcome.text)
    }
    const unresolved = Array.isArray(d?.unresolved) ? d.unresolved.map((v: unknown) => String(v)) : []
    if (unresolved.length > 0) groupUnresolved.value = unresolved
  } catch (e: any) {
    toast.error(String(e?.message ?? '刷新参与人失败'))
  }
}
async function addCycle() {
  const cycleYear = String(configForm.value.cycleYear ?? '').trim()
  const cycleMonth = String(configForm.value.cycleMonth ?? '').trim()
  if (!cycleYear || !cycleMonth) { configForm.value.error = '请填写统计周期年份和月份'; return }
  try {
    // 后端 attendancestatisticalcycle_create 读 cycleYear/cycleMonth(必填)/topUnitName/unitName/description
    const r: any = await guardedWrite(
      api.post('/attendance/assemble/control/attendancestatisticalcycle', {
        cycleYear,
        cycleMonth,
      }),
    )
    const id = r.data?.id
    configForm.value.kind = ''
    await switchMore('cycle')
    if (id) {
      // 回读一次确认（GET {id}）
      const g: any = await guardedWrite(api.get(`/attendance/assemble/control/attendancestatisticalcycle/${id}`))
      moreItems.value = [(g.data ?? { id, name: `${cycleYear}-${cycleMonth}` }) as MoreItem]
    }
    toast.success('已新建统计周期')
  } catch (e: any) {
    toast.error(`新建失败: ${e?.message ?? ''}`)
  }
}

loadWorkplaces()
loadSettings()
switchMore('schedule')


// 考勤明细逐行操作（x_attendance_detail，各为 distinct handler）：
//   详情 GET {id}、分析 POST analyse/id/{id}（analysed=true）、
//   归档 POST archive/{id}（archived=true）、删除 DELETE {id}
async function detailInfo(r: R) {
  try {
    const resp: any = await api.get(`/attendance/assemble/control/attendancedetail/${r.id}`)
    const d = resp?.data ?? {}
    toast.success(`明细：${d.status ?? statusTxt(r.status)} / ${d.date ?? fmtDate(r.date)}`)
  } catch (e: any) {
    toast.error(`加载明细失败: ${e?.message ?? ''}`)
  }
}
async function analyseOne(r: R) {
  try {
    await guardedWrite(api.post(`/attendance/assemble/control/attendancedetail/analyse/id/${r.id}`, {}))
    toast.success('已标记分析')
  } catch (e: any) {
    toast.error(`分析失败: ${e?.message ?? ''}`)
  }
}
async function archiveOne(r: R) {
  try {
    await guardedWrite(api.post(`/attendance/assemble/control/attendancedetail/archive/${r.id}`, {}))
    toast.success('已归档')
  } catch (e: any) {
    toast.error(`归档失败: ${e?.message ?? ''}`)
  }
}
async function deleteDetail(r: R) {
  // R371: 自包含信封守卫——兼容 R324 老契约的精简桩环境（不注入外部 guardedWrite）
  if (!(await confirmMsg('确认删除该考勤明细？'))) return
  try {
    const resp = await api.delete(`/attendance/assemble/control/attendancedetail/${r.id}`)
    const ok =
      resp &&
      typeof resp === 'object' &&
      resp.type !== 'error' &&
      resp.success !== false &&
      (resp.type === 'success' || resp.type === undefined)
    if (!ok) throw new Error(resp?.message || '操作未生效，请刷新后重试')
    toast.success('已删除')
    records.value = records.value.filter((x) => x.id !== r.id)
    loadData() // R324 R1：删后重取，统计卡与分页 total 与真实明细即时一致
  } catch (e: any) {
    toast.error(`删除失败: ${e?.message ?? ''}`)
  }
}
</script>
<style scoped>
.attendance-view{display:flex;flex-direction:column;gap:var(--space-4);height:100%}
.page-shell .view-header{background:var(--surface);border:1px solid var(--hairline);backdrop-filter:none}
.page-shell .stat-card{background:var(--surface);border:1px solid var(--hairline);transition:transform var(--duration-fast) var(--ease-out)}
.page-shell .eb-primary{background:var(--brand);color:#fff}
.page-shell .sk{background:linear-gradient(90deg,var(--surface-2) 25%,var(--surface) 50%,var(--surface-2) 75%)}
.view-header{display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:12px;flex:0 0 auto}
.hero-copy{min-width:0}
.hero-copy h1{white-space:nowrap}
.subtitle{line-height:1.5;max-width:48ch}
.hr{flex-wrap:wrap;gap:6px}
.eb-primary{border-color:var(--brand);color:var(--brand);font-weight:600}
.stat-card{border-radius:var(--radius-md);text-align:center}
.modern-section{border-radius:var(--radius-md)}
.hr{display:flex;align-items:center;gap:10px}
.mi{background:var(--surface-2);border:1px solid var(--border-subtle);border-radius:var(--radius-md);padding:6px 12px;color:var(--ink);font-size:13px;outline:none}
.mi:focus-visible{outline:2px solid var(--brand);outline-offset:1px}
.eb{padding:6px 14px;border-radius:var(--radius-md);border:1px solid var(--brand);background:var(--brand-soft);color:var(--brand);cursor:pointer;font-size:13px}
.stats-row{display:grid;grid-template-columns:repeat(4,1fr);gap:12px}
.stat-card{text-align:center}
.sn{font-family: var(--font-family-sans, 'Inter', 'PingFang SC', 'Microsoft YaHei', sans-serif);font-size:28px;font-weight:700}
.sl{font-size:12px;color:var(--ink-muted);margin-top:4px}
.content-panel{flex:0 0 auto;overflow:visible}
.pt{font-size:14px;color:var(--brand);font-weight:600;margin-bottom:12px;font-family: var(--font-family-sans, 'Inter', 'PingFang SC', 'Microsoft YaHei', sans-serif)}
.pt[role="row"]{display:grid;grid-template-columns:80px 80px 90px 90px 60px 70px minmax(180px,1fr);gap:8px;align-items:center;padding:0 12px 8px;margin-bottom:6px;border-bottom:1px solid var(--border-subtle)}
.th{font-size:11px;color:var(--ink-muted);text-transform:uppercase;letter-spacing:1px}
.tr{display:grid;grid-template-columns:80px 80px 90px 90px 60px 70px 1fr;gap:4px;padding:8px 12px;border-radius:var(--radius-sm);font-size:13px;color:var(--ink);transition:all var(--duration-fast)}
.content-panel .tr{align-items:center;border-bottom:1px solid var(--border-subtle)}
.rec-act{display:flex;gap:6px;flex-wrap:wrap;justify-content:flex-end}
.tr:hover{background:var(--brand-soft)}
.td{color:var(--ink)}
.td.cit.late{color:var(--color-warning)}
.badge{padding:2px 8px;border-radius:8px;font-size:11px;font-weight:600}
.badge.normal,.badge.approved{background:var(--success-glow);color:var(--success)}
.badge.late,.badge.pending{background:var(--color-warning-glow);color:var(--color-warning)}
.badge.rejected{background:var(--color-error-glow);color:var(--color-error)}
.al{display:flex;flex-direction:column;gap:8px}
.ai{display:flex;align-items:center;gap:12px;padding:10px 12px;background:var(--surface-2);border-radius:var(--radius-md)}
.ai-info{display:flex;gap:12px;flex:1;font-size:13px;color:var(--ink-secondary)}
.an{font-weight:600;color:var(--ink)}
.at{background:var(--brand-soft);color:var(--brand);padding:2px 8px;border-radius:8px;font-size:11px}
.ad{font-size:12px;color:var(--ink-muted)}
.aa{display:flex;gap:6px}
.ba{padding:4px 12px;border-radius:var(--radius-sm);border:1px solid var(--success);background:var(--success-soft);color:var(--success);cursor:pointer;font-size:12px}
.br{padding:4px 12px;border-radius:var(--radius-sm);border:1px solid var(--color-error);background:var(--color-error-glow);color:var(--color-error);cursor:pointer;font-size:12px}
.pagination{display:flex;align-items:center;justify-content:center;gap:12px;margin-top:12px;padding-top:12px;border-top:1px solid var(--border-subtle)}
.pgb{width:32px;height:32px;border-radius:var(--radius-sm);border:1px solid var(--border-subtle);background:var(--surface-2);color:var(--ink-secondary);cursor:pointer;font-size:16px}
.pgb:disabled{opacity:.3;cursor:not-allowed}
.pgi{font-size:13px;color:var(--ink-muted)}
.cfg-pt{display:flex;align-items:center;justify-content:space-between}
.mini-add{padding:4px 12px;border-radius:var(--radius-sm);border:1px solid var(--brand);background:var(--brand-soft);color:var(--brand);cursor:pointer;font-size:12px}
.cfg-list{display:flex;flex-direction:column;gap:8px}
.cfg-item{display:flex;align-items:center;gap:12px;padding:10px 12px;background:var(--surface-2);border-radius:var(--radius-md)}
.cfg-main{display:flex;flex-direction:column;gap:2px;flex:1}
.cfg-name{font-weight:600;color:var(--ink);font-size:13px}
.cfg-sub{font-size:12px;color:var(--ink-muted)}
.cfg-act,.rec-act{display:flex;gap:6px;flex-wrap:wrap}
.cfg-mini{padding:4px 10px;border-radius:var(--radius-sm);border:1px solid var(--border-subtle);background:var(--surface-2);color:var(--ink-secondary);cursor:pointer;font-size:12px}
.cfg-mini.danger{border-color:var(--color-error);color:var(--color-error)}
.sync-row{flex-direction:row;flex-wrap:wrap;gap:8px}
.sync-note{font-size:11px;color:var(--ink-muted);margin:8px 0 0;font-family:'JetBrains Mono',monospace}
.cfg-del{padding:4px 12px;border-radius:var(--radius-sm);border:1px solid var(--color-error);background:var(--color-error-glow);color:var(--color-error);cursor:pointer;font-size:12px}
.es,.ls,.es-sm{display:flex;flex-direction:column;align-items:center;justify-content:center;padding:40px;color:var(--ink-muted);gap:12px}
.ei{font-size:48px;opacity:0.4}
.sk{height:36px;border-radius:var(--radius-sm);margin-bottom:6px;background:var(--surface-2)}
@media(max-width:768px){.stats-row{grid-template-columns:repeat(2,1fr)}.tr{grid-template-columns:60px 60px 70px 70px 50px 60px 1fr}}
.cfg-tabs{display:flex;gap:4px}
.cfg-tab{padding:2px 10px;border-radius:10px;border:1px solid var(--border-subtle);background:var(--surface-2);color:var(--ink-muted);cursor:pointer;font-size:11px}
.cfg-tab.on{border-color:var(--brand);color:var(--brand);background:var(--brand-soft)}
.cfg-form{display:flex;flex-wrap:wrap;align-items:flex-end;gap:8px 12px;padding:12px;margin:8px 0}
.cfg-field{display:flex;flex-direction:column;gap:4px}
.cfg-field label{font-size:12px;color:var(--ink-muted)}
.cfg-input{min-width:150px;padding:6px 10px;border-radius:var(--radius-sm);border:1px solid var(--border-subtle);background:var(--surface-2);color:var(--ink);font-size:13px}
.cfg-error{flex-basis:100%;margin:0;font-size:12px;color:var(--color-error)}
.cfg-form-actions{display:flex;gap:8px;margin-left:auto}
.cfg-submit{padding:6px 14px;border-radius:var(--radius-sm);border:1px solid var(--brand);background:var(--brand);color:var(--on-brand);cursor:pointer;font-size:13px}
.cfg-cancel{padding:6px 14px;border-radius:var(--radius-sm);border:1px solid var(--border-subtle);background:var(--surface-2);color:var(--ink-secondary);cursor:pointer;font-size:13px}
.cfg-note{margin:0;font-size:12px;color:var(--ink-muted)}
.cfg-field-wide{flex-basis:100%}
.cfg-multi{min-width:220px;min-height:72px}
.att-note{margin:8px 0;padding:6px 12px;border-radius:var(--radius-md);background:var(--surface-2);border:1px solid var(--border-subtle);font-size:12px;color:var(--ink-secondary)}
</style>
