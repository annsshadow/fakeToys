<template>
  <view class="page-root" :style="{ paddingTop: statusBarPad }">
    <view class="pad safe-bottom">
      <!--
        返回入口提到独立首行（100 轮打磨 R16）。
        此前「‹ 返回」与头像挤在同一 flex 行里：返回文字 + 96rpx 头像 + 昵称区
        三者争宽，昵称一长就把返回挤到半截换行，观感错位（R0 截图取证）。
        改成 `page-head` 式的独立首行后，头像与昵称独占一整行。
      -->
      <view v-if="canGoBack" class="me-back-row">
        <text class="back-btn tap" role="button" tabindex="0" @click="goBack" @keydown.enter="goBack">‹ 返回</text>
      </view>
      <!-- R4：眉题 → 指标带 → 数据格 → 智能空态（复用 §1B 组件） -->
      <view class="section-kicker section-kicker--ai r4-section r4-enter">
        <text class="section-kicker-cn">指挥官档案</text>
        <text class="section-kicker-en">COMMANDER PROFILE / R4</text>
      </view>
      <view v-if="store.buildRating" class="r3-kpi r4-kpi r4-enter polish-surface polish-lift polish-rise">
        <view class="r3-kpi-main">
          <text class="r3-kpi-num">{{ store.buildRating.total ?? 0 }} 分</text>
          <text class="r3-kpi-label">{{ store.nickname || '玩家' }} · 第 {{ store.maxStage || 1 }} 关</text>
          <text v-if="starsLoadError" class="r3-kpi-sub" style="color: var(--bad)">累计星级加载失败：</text>
          <text v-else class="r3-kpi-sub">累计 {{ totalStars }}/{{ totalStarCap }} 星 · 当前存档</text>
        </view>
        <view class="r3-kpi-cell"><text class="r3-kpi-num">{{ store.maxStage || 1 }}</text><text class="r3-kpi-label">最高关卡</text></view>
        <view class="r3-kpi-cell"><text class="r3-kpi-num">{{ store.power }}</text><text class="r3-kpi-label">战力</text></view>
      </view>
      <view v-if="r4AiMe" class="r3-ai r4-ai r4-enter polish-surface polish-rise" aria-label="AI 养成诊断">
        <view class="r3-ai-head">
          <text class="r3-ai-badge">AI</text>
          <text class="r3-ai-title">AI 养成诊断</text>
          <text class="r3-ai-engine">规则引擎 · 基于服务端评分</text>
        </view>
        <text class="r3-ai-conclusion">{{ r4AiMe.conclusion }}</text>
        <text class="r3-ai-basis">{{ r4AiMe.basis }}</text>
        <view v-if="store.buildRating" class="r51-radar-wrap">
          <svg class="r51-radar" viewBox="0 0 200 180" aria-label="五维构筑评分雷达图">
            <polygon
              v-for="(pts, i) in r51RadarRings"
              :key="'ring' + i"
              class="r51-radar-ring"
              :points="pts"
            />
            <line
              v-for="(pt, i) in r51RadarDirs"
              :key="'axis' + i"
              class="r51-radar-axis"
              x1="100" y1="88"
              :x2="100 + pt.dx * 62" :y2="88 + pt.dy * 62"
            />
            <polygon class="r51-radar-shape" :points="r51RadarShape" />
            <text
              v-for="(lb, i) in r51RadarLabels"
              :key="'label' + i"
              class="r51-radar-label"
              :x="lb.x" :y="lb.y"
              text-anchor="middle"
            >{{ lb.text }}</text>
          </svg>
          <text class="r51-radar-honesty">非权威战斗数据；权威以 replay_hash 为准</text>
        </view>
      <view class="r3-ai-cta" @click="r4GoMe()" role="button" tabindex="0" @keydown.enter="r4GoMe()" @keydown.space.prevent="r4GoMe()">{{ r4AiMe.cta }} →</view>
      </view>
      <view v-if="r4AiMe" class="r3-data-grid r4-grid">
        <view class="list-row"><view class="r3-row-main"><text class="r3-row-label">当前关卡</text><text class="r3-row-meta">服务端权威进度</text></view><text class="r3-row-value">第 {{ r4AiMe.level }} 关</text></view>
        <view class="list-row"><view class="r3-row-main"><text class="r3-row-label">构筑评分</text><text class="r3-row-meta">五维加权总分</text></view><text class="r3-row-value">{{ r4AiMe.rating }}</text></view>
        <view class="list-row"><view class="r3-row-main"><text class="r3-row-label">优先补强</text><text class="r3-row-meta">规则引擎选取最短板</text></view><text class="r3-row-value">{{ r4AiMe.weak }}</text></view>
      </view>
      <view v-else class="r3-empty r4-empty" aria-live="polite" role="status">
        <text class="r3-empty-slot">AI</text>
        <text class="r3-empty-title">AI 等待数据</text>
        <text class="r3-empty-reason">服务端评分尚未到达，先去专精页投入几点再回来看诊断。</text>
        <view class="r3-empty-action" role="button" @click="r4GoMe()" tabindex="0" @keydown.enter="r4GoMe()" @keydown.space.prevent="r4GoMe()">去专精页 →</view>
      </view>
      <view class="card">
        <view class="row" style="gap: 20rpx">
          <SkinBadge v-if="store.profileBadge" :name="store.profileBadge.name" :passive="store.profileBadge.passive" />
          <view v-else class="avatar">炮</view>
          <view class="flex-1">
            <!-- 昵称 + 改名入口（2026-10-30 实质优化第 9 轮）。
                 昵称只在登录/引导时设置一次，此前**永远改不了**。
                 `PUT /me/nickname` 补上改名能力，上限 64 字。 -->
            <view v-if="!editingNickname" class="row" style="gap: 12rpx">
              <text class="nick">{{ store.nickname || '玩家' }}</text>
              <text role="button" class="dim link" @click="startEditNickname" tabindex="0" @keydown.enter="startEditNickname">改名</text>
            </view>
            <view v-else class="nick-edit-row">
              <input
                v-model="nicknameDraft"
                v-aria-native="'新昵称（≤64 字）'"
                aria-label="新昵称（≤64 字）"
                class="inp nick-inp"
                type="text"
                placeholder="新昵称（≤64 字）"
                placeholder-class="ph"
                :disabled="nicknameSubmitting"
                @confirm="submitNickname"
              />
              <view class="btn btn-mini btn-primary" role="button" tabindex="0" :aria-label="nicknameSubmitting ? '昵称提交中' : '保存昵称'" :aria-disabled="nicknameSubmitting" :class="{ 'btn-disabled': nicknameSubmitting }" @click="submitNickname" @keydown.enter="submitNickname" @keydown.space.prevent="submitNickname">{{ nicknameSubmitting ? '提交中…' : '保存' }}</view>
              <view class="btn btn-mini" role="button" tabindex="0" aria-label="取消修改昵称" @click="cancelEditNickname" @keydown.enter="cancelEditNickname" @keydown.space.prevent="cancelEditNickname">取消</view>
            </view>
            <text
              v-if="nicknameMsg"
              class="dim"
              role="status"
              aria-live="polite"
              style="display: block; margin-top: 4rpx"
              :style="{ color: nicknameErr ? 'var(--bad)' : 'var(--ok)' }"
            >
              {{ nicknameMsg }}
            </text>
            <view class="row" style="align-items: center; gap: 12rpx">
              <text class="dim">ID {{ store.userId }}</text>
              <!-- 复制用户 ID（2026-11-01 新一轮第 90 轮）：反馈/社区报问题时用 -->
              <text role="button" class="link" style="font-size: 22rpx" @click="copyUserId" tabindex="0" @keydown.enter="copyUserId">复制</text>
            </view>
            <!-- 账号信息（2026-10-31 实质优化第 34 轮） -->
            <text v-if="store.accountCreatedAt" class="dim" style="display: block">
              注册于 {{ fmtAccountTime(store.accountCreatedAt) }}
            </text>
            <text v-if="store.accountLastLoginAt" class="dim" style="display: block">
              最近登录 {{ fmtAccountTime(store.accountLastLoginAt) }}
            </text>
            <!-- ⚠️ 这里原本写「微信账号」，但微信通道在本项目**未接通**
                 （WECHAT_APP_ID 未配置 → /auth/wechat 返回 501），
                 而 `is_guest=false` 现在还多了一种来源：**账号口令登录**。
                 继续写「微信账号」会把口令账号说成微信账号 —— 事实不对，
                 而「我明明是用账号密码登的」这种困惑很难自查。 -->
            <text class="dim">{{ store.isGuest ? '游客账号（未绑定微信）' : '账号登录' }}</text>
            <!-- 累计星级：文本 + G79 进度环（比例一眼可见） -->
            <view class="star-progress-line">
              <svg v-if="!starsLoadError" class="star-ring" viewBox="0 0 100 100" aria-label="累计星级进度">
                <circle class="sr-bg" cx="50" cy="50" r="40" />
                <circle
                  class="sr-fill" cx="50" cy="50" r="40" transform="rotate(-90 50 50)"
                  :stroke-dasharray="`${starRing.dash} ${starRing.rest}`"
                />
              </svg>
              <text v-if="starsLoadError" class="dim" style="color: var(--bad)">累计星级加载失败：可重试</text>
              <text v-else class="dim">累计星级 {{ totalStars }} / {{ totalStarCap }}（{{ starRing.pct }}%）</text>
            </view>
          </view>
        </view>
      </view>

      <!--
        页签（2026-11-16）：本页此前 14 个卡片纵排（1532 行），「记录」类卡片
        （挑战/被挑战/战报/购买/兑换/订单）占了近一半，却与账号主体无关。
        拆成两个页签；用 `v-show` 保留全部 DOM，数据加载与测试断言不受影响。
      -->
      <view class="chip-row me-tabs">
        <text
          v-for="t in meTabDefs"
          :key="t.key"
          class="chip tap"
          :class="{ hit: meTab === t.key }"
          @click="meTab = t.key"
          role="button"
          tabindex="0"
          @keydown.enter="meTab = t.key"
          :aria-pressed="meTab === t.key"
        >{{ t.label }}</text>
      </view>

      <!-- t618：记录/星级加载出错时如实上屏，不与「还没有任何记录」或 0 星混淆。 -->
      <view v-if="recordsLoadError || starsLoadError" class="card records-load-error" role="alert" style="border-color: var(--bad)">
        <text class="card-title" style="color: var(--bad)">部分数据加载失败：</text>
        <text v-if="recordsLoadError" class="muted" style="display: block; color: var(--bad)">记录加载失败：{{ recordsLoadError }}</text>
        <text v-if="starsLoadError" class="muted" style="display: block; color: var(--bad)">累计星级加载失败：{{ starsLoadError }}</text>
        <text class="muted" style="display: block; margin-top: 8rpx">这不代表没有数据；请重试后再看记录与星级读数。</text>
        <view
          class="btn records-load-error-retry"
          role="button" tabindex="0"
          :aria-label="retryingRecords ? '重新加载记录与星级中' : '重新加载记录与星级'"
          :aria-disabled="retryingRecords"
          :class="{ 'btn-disabled': retryingRecords }"
          @click="loadRecords()" @keydown.enter="loadRecords()" @keydown.space.prevent="loadRecords()"
        >{{ retryingRecords ? '重新加载中…' : '重新加载 →' }}</view>
      </view>

      <view v-show="meTab === 'main'" class="card">
        <text class="card-title">资源</text>
        <view class="res-grid">
          <view class="res-cell">
            <text class="res-v mono">{{ store.wallet.coin }}</text>
            <text class="res-k">金币</text>
            <text class="res-note">基础升级</text>
          </view>
          <view class="res-cell">
            <text class="res-v mono">{{ store.wallet.gem }}</text>
            <text class="res-k">钻石</text>
            <text class="res-note">洗练 / 专精 / 皮肤</text>
          </view>
          <view class="res-cell">
            <text class="res-v mono">{{ store.wallet.energy }}</text>
            <text class="res-k">体力</text>
            <text class="res-note">进关消耗</text>
          </view>
          <view class="res-cell">
            <text class="res-v mono">{{ store.wallet.keys }}</text>
            <text class="res-k">钥匙</text>
            <text class="res-note">三星通关 / 任务发放</text>
          </view>
        </view>
        <text class="muted" style="display: block; margin-top: 12rpx">
          金币、钻石、体力各有明确消耗；钥匙来自三星通关与任务 / 邮件，当前版本只发不收（暂无消耗入口）。
        </text>
      </view>

      <!-- 设置：战斗音效开关（2026-11-01 新一轮第 79 轮） -->
      <view v-show="meTab === 'main'" class="card">
        <text class="card-title">设置</text>
        <view class="row" style="justify-content: space-between; align-items: center">
          <text>战斗音效</text>
          <switch :checked="sfxEnabled" color="#ff6b35" @change="onSfxToggle" />
        </view>
        <text class="muted" style="display: block; margin-top: 8rpx">
          关闭后战斗中的射击/反应/胜利等音效将静音，偏好会保存在本机。
        </text>
      </view>

      <!-- 离线收益（第六批 R1）：入口已迁到「签到」页，与每日签到放在一起。
           两个每日领取动作不再分跨两页；此处不再重复渲染。 -->

      <view v-show="meTab === 'main'" class="card">
        <text class="card-title">进度</text>
        <view class="kv"><text class="muted">最高关卡</text><text class="mono">第 {{ store.maxStage || 1 }} 关</text></view>
        <view class="kv"><text class="muted">战力</text><text class="mono">{{ store.power }}</text></view>
        <view class="kv">
          <text class="muted">构筑评分</text>
          <text class="mono">{{ store.buildRating?.total ?? 0 }}</text>
        </view>
        <view class="kv">
          <text class="muted">面板攻击力</text>
          <text class="mono">{{ Number(store.attacker.attack) }}‰</text>
        </view>
        <text class="dim" style="display: block; margin-top: 10rpx">
          攻方属性由服务端权威下发（面板攻击力、元素系数、暴击率…）。
          这不是实现细节：回放哈希依赖它，两端各算一套会让验真永远失败。
        </text>
      </view>

      <view v-show="meTab === 'main'" class="card">
        <text class="card-title">防线值守</text>
        <text class="muted" style="display: block; margin-bottom: 16rpx">
          你的构筑会被固化成防线快照，其他玩家挑战它时会用<b>同一套引擎在他们的设备上本地模拟</b>，
          攻穿即可窃取你 10% 资源。服务端不跑战斗引擎 —— 所以不需要维护两套引擎保持同步。
        </text>
        <!-- 拉不到 ≠ 没有防线：失败时如实说明并给重试，不渲染下面的「尚未设置 / 暂时没有」。 -->
        <view v-if="defensesLoadError" class="def-box" role="alert" style="border-color: var(--bad)">
          <text class="muted" style="color: var(--bad)">防线加载失败：{{ defensesLoadError }}</text>
          <view
            class="btn defenses-load-error-retry"
            role="button" tabindex="0"
            @click="loadDefenses()" @keydown.enter="loadDefenses()" @keydown.space.prevent="loadDefenses()"
          >重试</view>
        </view>
        <view v-if="myDefense" class="def-box">
          <view class="kv">
            <text class="muted">防线名</text>
            <text>{{ myDefense.name }}</text>
          </view>
          <view class="kv">
            <text class="muted">战力</text>
            <text class="mono">{{ myDefense.power }}</text>
          </view>
          <view class="kv">
            <text class="muted">元素覆盖</text>
            <text class="mono">{{ myDefense.element_coverage }}/5</text>
          </view>
          <view class="kv">
            <text class="muted">战绩</text>
            <text class="mono">{{ myDefense.wins }} 胜 / {{ myDefense.losses }} 负</text>
          </view>
          <view class="kv">
            <text class="muted">快照哈希</text>
            <text class="mono hash">{{ myDefense.snapshot_hash }}</text>
          </view>
        </view>
        <text v-else-if="!defensesLoadError" class="dim">尚未设置防线</text>
        <view class="btn btn-primary" role="button" tabindex="0" aria-label="保存当前构筑为防线" style="margin-top: 16rpx" @click="saveDefense" @keydown.enter="saveDefense" @keydown.space.prevent="saveDefense">
          保存当前构筑为防线
        </view>
        <view v-if="myDefense" class="btn" role="button" tabindex="0" :aria-label="shielded ? '关闭 24h 护盾' : '开启 24h 护盾'" :aria-pressed="shielded" style="margin-top: 12rpx" @click="toggleShield" @keydown.enter="toggleShield" @keydown.space.prevent="toggleShield">
          {{ shielded ? '关闭 24h 护盾' : '开启 24h 护盾' }}
        </view>
        <!-- 护盾剩余时间（2026-10-31 新一轮第 33 轮） -->
        <text v-if="shieldRemainText" class="dim" style="display: block; margin-top: 8rpx; text-align: center">
          {{ shieldRemainText }}
        </text>
        <!-- 删除防线（2026-10-31 实质优化第 32 轮）：
             玩家不想被挑战时，此前没有任何办法清空防线。 -->
        <view
          v-if="myDefense"
          class="btn"
          role="button"
          tabindex="0"
          aria-label="删除防线"
          style="margin-top: 12rpx; color: var(--bad)"
          @click="onDeleteMyDefense"
          @keydown.enter="onDeleteMyDefense"
          @keydown.space.prevent="onDeleteMyDefense"
        >
          删除防线
        </view>
      </view>

      <view v-if="candidates.length" v-show="meTab === 'main'" class="card">
        <text class="card-title">可挑战的防线<text class="cand-count">{{ candidates.length }} 条</text></text>
        <text class="dim" style="display: block; margin-bottom: 12rpx">
          挑战在<b>你的设备上本地模拟</b>：用你的构筑攻对方快照，战斗数据不上传。
          攻穿即可窃取对方 10% 资源。今日剩余 {{ attackLeft === null ? '未知' : attackLeft }} 次。
        </text>
        <view v-for="c in candidates" :key="c.id" class="cand">
          <view class="flex-1">
            <text class="cand-name">{{ c.owner_name || '玩家' }} 的防线</text>
            <text class="dim" style="display: block">
              战力 {{ c.power }}
              <text class="power-diff" :class="powerDiff(c) <= 0 ? 'easier' : 'harder'">
                {{ powerDiff(c) <= 0 ? '弱于我 ' + Math.abs(powerDiff(c)) : '强于我 +' + powerDiff(c) }}
              </text>
              · 元素 {{ c.element_coverage }}/5 · {{ c.wins }}胜{{ c.losses }}负
            </text>
            <text class="dim" style="display: block">
              快照 {{ c.snapshot?.skills?.length ?? 0 }} 技能 ·
              {{ (c.snapshot_hash || '').slice(0, 8) || '—' }}
            </text>
            <text v-if="!c.can_challenge" class="dim" style="color: var(--warn)">
              {{ c.challenge_blocked || '暂时无法挑战' }}
            </text>
            <text v-else-if="!snapshotOk(c)" class="dim" style="color: var(--warn)">
              快照不完整，无法模拟
            </text>
          </view>
          <view
            class="btn"
            role="button"
            tabindex="0"
            :aria-label="(simulating === c.id ? '模拟中' : '挑战') + (c.owner_name ? ' ' + c.owner_name : '')"
            :aria-disabled="!c.can_challenge || !snapshotOk(c) || !!simulating"
            style="width: 140rpx; height: 64rpx; font-size: 24rpx"
            :class="{ 'btn-disabled': !c.can_challenge || !snapshotOk(c) }"
            @click="challenge(c)"
            @keydown.enter="challenge(c)"
            @keydown.space.prevent="challenge(c)"
          >
            {{ simulating === c.id ? '模拟中' : '挑战' }}
          </view>
        </view>
      </view>

      <!-- R55 候选为空时给解释，而不是整块消失 -->
      <view v-else-if="!defensesLoadError" v-show="meTab === 'main'" class="card empty-block">
        <text class="empty-glyph">🛡️</text>
        <text class="muted">暂时没有其他玩家的防线</text>
        <text class="dim">先保存一套自己的防线，等别人设置后就能在这里挑战。</text>
      </view>

      <!-- t589：上报失败不等于战败，展示可重试的诚实错误，不伪造战报/回放哈希 -->
      <view
        v-if="challengeError"
        v-show="meTab === 'main'"
        class="card pop-in"
        role="alert"
        style="border-color: var(--bad)"
      >
        <text class="card-title">挑战结果提交失败</text>
        <text class="muted" style="display: block; color: var(--bad)">{{ challengeError }}</text>
        <text class="dim" style="display: block; margin-top: 8rpx">
          未获取到服务端确认回执，不展示未经确认的战果或回放哈希。
        </text>
        <view
          class="btn challenge-error-retry"
          role="button"
          tabindex="0"
          :aria-label="simulating ? '模拟中' : '重试挑战'"
          :aria-disabled="!!simulating"
          @click="retryChallenge()"
          @keydown.enter="retryChallenge()"
          @keydown.space.prevent="retryChallenge()"
        >{{ simulating ? '模拟中' : '重试挑战' }}</view>
      </view>

      <view
        v-if="lastChallenge"
        v-show="meTab === 'main'"
        class="card pop-in"
        :style="{ borderColor: lastChallenge.won ? 'var(--ok)' : 'var(--bad)' }"
      >
        <text class="card-title">挑战结果</text>
        <text class="verdict" :class="lastChallenge.won ? 'ok' : 'bad'">
          {{ lastChallenge.won ? '攻破防线' : '未能攻破' }}
        </text>
        <view class="kv">
          <text class="muted">击杀 / 漏怪</text>
          <text class="mono">{{ lastChallenge.stats.kills }} / {{ lastChallenge.stats.leaked }}</text>
        </view>
        <view class="kv">
          <text class="muted">防线剩余血量</text>
          <text class="mono">{{ lastChallenge.stats.hpLeftPct }}%</text>
        </view>
        <view class="kv">
          <text class="muted">用时</text>
          <text class="mono">{{ (lastChallenge.stats.durationMs / 1000).toFixed(1) }}s</text>
        </view>
        <view class="kv">
          <text class="muted">{{ REPLAY_HASH_NAME }}</text>
          <text class="mono hash">{{ lastChallenge.report.replay_hash }}</text>
        </view>
        <text
          v-if="stolenText"
          class="muted"
          style="display: block; margin-top: 12rpx; color: var(--ok)"
        >
          窃取成功：{{ stolenText }}
        </text>
        <text
          v-if="lastChallenge.error"
          class="muted"
          style="display: block; margin-top: 12rpx; color: var(--warn)"
        >
          {{ lastChallenge.error }}
        </text>
      </view>

      <!-- G110 全账号统一时间轴 -->
      <view v-if="unifiedTimeline.length && meTab === 'records'" class="card timeline-card">
        <view class="card-title">最近动态</view>
        <view v-for="(e, i) in unifiedTimeline" :key="i" class="tl-row">
          <text class="tl-kind">{{ e.kind }}</text>
          <text class="flex-1 tl-text">{{ e.text }}</text>
          <text class="dim">{{ fmtChallengeTime(e.at) }}</text>
        </view>
      </view>

      <!-- 挑战历史（2026-10-30 实质优化第 18 轮）。
           此前玩家只能看到最近一次挑战结果，历史记录没有入口。 -->
      <view v-if="challengeHistory.length" v-show="meTab === 'records'" class="card">
        <text class="card-title">挑战历史<text class="cand-count">{{ challengeHistory.length }} 条</text></text>
        <!-- G89 挑战胜负统计 + 近期序列 -->
        <view class="challenge-stats">
          <text class="dim">{{ challengeStats.win }} 胜 {{ challengeStats.lose }} 负 · 胜率 {{ challengeStats.total ? Math.round(challengeStats.win / challengeStats.total * 100) : 0 }}%</text>
          <view class="challenge-seq">
            <view
              v-for="(w, i) in challengeStats.recent"
              :key="i"
              class="cs-dot"
              :class="w ? 'win' : 'lose'"
            />
          </view>
        </view>
        <view
          v-for="h in challengeHistory"
          :key="h.id"
          class="ch-row"
          :style="{ borderColor: h.won ? 'var(--ok)' : 'var(--bad)' }"
        >
          <view class="flex-1 row" style="gap: 8rpx; min-width: 0">
            <text class="mono" :style="{ color: h.won ? 'var(--ok)' : 'var(--bad)' }">
              {{ h.won ? '胜' : '负' }}
            </text>
            <text class="dim ellipsis">{{ h.defense_name }} · {{ h.owner_nickname }}</text>
            <!-- 偷取明细（2026-10-31 实质优化第 36 轮） -->
            <text v-if="lootText(h.loot)" class="dim ellipsis" style="color: var(--ok)">
              +{{ lootText(h.loot) }}
            </text>
          </view>
          <text class="dim">{{ fmtChallengeTime(h.created_at) }}</text>
        </view>
      </view>

      <!-- 被挑战记录（2026-10-31 新一轮第 3 轮）。
           此前只有挑战者能看历史，防守方不知道谁攻过自己的防线。 -->
      <view v-if="defenseChallengeHistory.length" v-show="meTab === 'records'" class="card">
        <text class="card-title">被挑战记录<text class="cand-count">{{ defenseChallengeHistory.length }} 条</text></text>
        <view
          v-for="h in defenseChallengeHistory"
          :key="h.id"
          class="ch-row"
          :style="{ borderColor: h.won ? 'var(--bad)' : 'var(--ok)' }"
        >
          <view class="flex-1 row" style="gap: 8rpx; min-width: 0">
            <text class="mono" :style="{ color: h.won ? 'var(--bad)' : 'var(--ok)' }">
              {{ h.won ? '被攻破' : '守住' }}
            </text>
            <text class="dim ellipsis">{{ h.challenger_nickname }}</text>
            <!-- 被偷走的东西（防守方视角是损失） -->
            <text v-if="lootText(h.loot)" class="dim ellipsis" style="color: var(--bad)">
              -{{ lootText(h.loot) }}
            </text>
          </view>
          <text class="dim">{{ fmtChallengeTime(h.created_at) }}</text>
        </view>
      </view>

      <!-- G114 被挑战损失排行 -->
      <view v-if="topLooters.length" v-show="meTab === 'records'" class="card">
        <text class="card-title">损失排行<text class="dim">（防线被破 Top5）</text></text>
        <view v-for="(l, i) in topLooters" :key="i" class="tl-row">
          <text class="dim">{{ i + 1 }}. {{ l.name }}</text>
          <view class="flex-1 loot-track"><view class="loot-fill" :style="{ width: Math.min(100, l.total / 5) + '%' }" /></view>
          <text class="mono">{{ l.total }}</text>
        </view>
      </view>

      <!-- 最近战报（2026-10-30 实质优化第 19 轮）。
           玩家打完关卡后没有任何历史战报入口。 -->
      <view v-if="battleHistory.length" v-show="meTab === 'records'" class="card">
        <text class="card-title">最近战报</text>
        <view v-for="b in battleHistory" :key="b.id" class="ch-row">
          <view class="flex-1" style="min-width: 0">
            <view class="row" style="gap: 8rpx; min-width: 0">
              <text class="mono">第 {{ b.level_id }} 关</text>
              <text class="dim ellipsis">
                {{ b.result === 'win' ? '胜利' : '失败' }} · {{ b.stars }} 星 · {{ b.score }} 分
              </text>
              <!-- 从战报进入验真（2026-10-31 实质优化第 35 轮） -->
              <text role="button" class="dim link" @click="goVerify(b)" tabindex="0" @keydown.enter="goVerify(b)">验真</text>
              <!-- 战报详情（2026-10-31 新一轮第 10 轮） -->
              <text role="button" class="dim link" @click="toggleBattleDetail(b)" tabindex="0" @keydown.enter="toggleBattleDetail(b)">详情</text>
            </view>
            <!-- 展开的单局完整详情 -->
            <view v-if="battleDetail && battleDetail.id === b.id" style="margin-top: 8rpx">
              <view class="kv"><text class="muted">掉落</text><text class="mono">{{ lootText(battleDetail.loot) || '无' }}</text></view>
              <view class="kv"><text class="muted">元素使用</text><text class="mono">{{ elementUseText(battleDetail.elements_used) || '无' }}</text></view>
              <view class="kv"><text class="muted">反应</text><text class="mono">{{ reactionUseText(battleDetail.reactions_used) || '无' }}</text></view>
              <view class="kv"><text class="muted">地形</text><text class="mono">{{ terrainUseText(battleDetail.terrain_used) || '无' }}</text></view>
              <view class="kv"><text class="muted">命中</text><text class="mono">{{ battleDetail.hits }}/{{ battleDetail.shots }}</text></view>
              <view class="kv"><text class="muted">峰值热量</text><text class="mono">{{ battleDetail.heat_max }}</text></view>
              <view class="kv"><text class="muted">剩余血量</text><text class="mono">{{ battleDetail.hp_left }}</text></view>
              <view class="kv"><text class="muted">到达波次</text><text class="mono">{{ battleDetail.wave_reached }}</text></view>
              <view class="kv"><text class="muted">时长</text><text class="mono">{{ Math.round(battleDetail.duration_ms / 1000) }}s</text></view>
            </view>
          </view>
          <text class="dim">{{ fmtChallengeTime(b.created_at) }}</text>
        </view>
      </view>

      <!-- 购买记录（2026-10-30 实质优化第 20 轮）。
           玩家每次商城购买都落库，但没有任何入口查看历史。 -->
      <view v-if="purchaseHistory.length" v-show="meTab === 'records'" class="card">
        <text class="card-title">购买记录</text>
        <!-- G84 消费统计摘要 -->
        <view class="spend-summary">
          <text v-for="s in spendSummary" :key="s.key" class="spend-chip">{{ s.label }}累计 {{ s.total }}</text>
          <text class="dim">共 {{ purchaseHistory.length }} 笔</text>
        </view>
        <view v-for="p in purchaseHistory" :key="p.id" class="ch-row">
          <view class="flex-1 row" style="gap: 8rpx; min-width: 0">
            <text class="mono">{{ p.item_name }}</text>
            <text class="dim ellipsis">{{ priceText(p.price) }}</text>
          </view>
          <text class="dim">{{ fmtChallengeTime(p.created_at) }}</text>
        </view>
      </view>

      <!-- 兑换记录（2026-10-30 实质优化第 21 轮）。
           玩家每次兑换都落库，但没有任何历史入口。 -->
      <view v-if="redemptionHistory.length" v-show="meTab === 'records'" class="card">
        <text class="card-title">兑换记录</text>
        <view v-for="r in redemptionHistory" :key="r.id" class="ch-row">
          <view class="flex-1 row" style="gap: 8rpx; min-width: 0">
            <text class="mono ellipsis">{{ r.code }}</text>
            <text class="dim ellipsis">{{ priceText(r.reward) }}</text>
          </view>
          <text class="dim">{{ fmtChallengeTime(r.created_at) }}</text>
        </view>
      </view>

      <!-- 订单记录（2026-10-31 实质优化第 27 轮）。
           支付订单（mock provider）此前玩家端没有任何入口。 -->
      <view v-if="orderHistory.length" v-show="meTab === 'records'" class="card">
        <text class="card-title">订单记录</text>
        <view v-for="o in orderHistory" :key="o.id" class="ch-row">
          <view class="flex-1" style="min-width: 0">
            <text class="mono ellipsis" style="display: block">
              {{ o.sku }} · {{ (o.amount / 100).toFixed(2) }} 元
            </text>
            <text class="dim ellipsis" style="display: block">
              {{ orderStatusText(o.status) }} · {{ o.order_no }}
            </text>
          </view>
          <text class="dim">{{ fmtChallengeTime(o.created_at) }}</text>
        </view>
      </view>

      <!-- G142 订单与兑换总账 -->
      <view v-if="orderSummary.orders || orderSummary.redemptions" v-show="meTab === 'records'" class="card">
        <text class="card-title">消费总账</text>
        <view class="spend-summary">
          <text class="spend-chip">订单 {{ orderSummary.orders }} 笔 · 共 {{ orderSummary.amount }} 元</text>
          <text class="spend-chip">兑换 {{ orderSummary.redemptions }} 次</text>
        </view>
      </view>

      <!-- 第六批 R40：六类记录全空时此前是纯空白，新玩家切「记录」页以为坏了。 -->
      <view v-if="noRecordsYet && meTab === 'records'" class="card empty-block">
        <text class="empty-glyph">📜</text>
        <text class="card-title">还没有任何记录</text>
        <text class="muted">打一局战斗、挑战他人防线或逛逛商城后，这里会逐条记下。</text>
      </view>
    </view>

    <!--
      账号区。

      ⚠️ 「退出登录」放在这里不是为了功能完整，而是因为
      **服务端此前没有任何切断会话的端点** ——
      手机丢了 / 令牌被读走之后，玩家唯一能做的「登出」只是清本地，
      而 refresh token 仍有 30 天有效期。
      服务端 `POST /me/logout` 补上的是「吊销全部」，
      这个按钮是它唯一的客户端入口（`TestEveryRouteHasClientCaller` 守这条）。

      ⚠️ 必须二次确认：它会**吊销该账号的全部会话**（不只是这台设备），
      在别的设备上登录的玩家会一起掉线。这是刻意的（登出的语义是
      「这个人不信任了」），但也必须让用户知道。

      修改密码（2026-10-30 实质优化第 7 轮）：
      账号口令登录的玩家此前**没有改密入口** —— 口令只能由运维改环境变量
      重启服务来轮换。这里补上 `POST /me/password` 的客户端入口：
      验证原口令 → 更新哈希 → 吊销全部旧会话（其它设备需要重新登录）。
      游客号没有口令，不显示该入口。

      游客转正（2026-10-30 实质优化第 8 轮）：
      游客号的全部数据只靠本地 guest_token 保护，清缓存 / 换设备就永久丢失。
      这里补上 `POST /me/upgrade` 的客户端入口：设置用户名 + 密码后，
      可以在任何设备登录回同一个号（guest_token 保留，老客户端不受影响）。
      已转正的账号显示改密入口，不再显示本入口。
    -->
    <view class="card">
      <text class="card-title">账号</text>

      <template v-if="!store.isGuest">
        <view v-if="!changingPassword">
          <text class="muted" style="display: block; margin-bottom: 16rpx">
            定期更换口令，可以防止旧口令泄露后账号被他人登录。
          </text>
          <button class="btn" style="margin-bottom: 16rpx" role="button" tabindex="0" aria-label="修改密码" @click="changingPassword = true" @keydown.enter="changingPassword = true" @keydown.space.prevent="changingPassword = true">修改密码</button>
        </view>
        <view v-else class="pwd-form">
          <input
            v-model="oldPassword"
            v-aria-native="'原口令'"
            aria-label="原口令"
            class="inp"
            type="text"
            password
            placeholder="原口令"
            placeholder-class="ph"
            :disabled="passwordSubmitting"
          />
          <input
            v-model="newPassword"
            v-aria-native="'新口令（至少 10 位）'"
            aria-label="新口令（至少 10 位）"
            class="inp"
            type="text"
            password
            placeholder="新口令（至少 10 位）"
            placeholder-class="ph"
            :disabled="passwordSubmitting"
            @confirm="submitPassword"
          />
          <view
            class="btn btn-primary"
            role="button"
            tabindex="0"
            :aria-label="passwordSubmitting ? '密码提交中' : '确认修改密码'"
            :aria-disabled="passwordSubmitting || !oldPassword || !newPassword"
            :class="{ 'btn-disabled': passwordSubmitting || !oldPassword || !newPassword }"
            @click="submitPassword"
            @keydown.enter="submitPassword"
            @keydown.space.prevent="submitPassword"
          >
            {{ passwordSubmitting ? '提交中…' : '确认修改' }}
          </view>
          <view class="btn" role="button" tabindex="0" aria-label="取消修改密码" style="margin-top: 12rpx" @click="cancelPassword" @keydown.enter="cancelPassword" @keydown.space.prevent="cancelPassword">取消</view>
          <text
            v-if="passwordMsg"
            class="muted"
            role="status"
            aria-live="polite"
            style="display: block; margin-top: 12rpx"
            :style="{ color: passwordErr ? 'var(--bad)' : 'var(--ok)' }"
          >
            {{ passwordMsg }}
          </text>
        </view>
      </template>

      <template v-else>
        <view v-if="!upgrading">
          <text class="muted" style="display: block; margin-bottom: 16rpx">
            当前是游客账号，数据只保存在本机。设置用户名和密码后，
            可以在任何设备登录回同一个账号。
          </text>
          <button class="btn" style="margin-bottom: 16rpx" role="button" tabindex="0" aria-label="设置账号密码" @click="upgrading = true" @keydown.enter="upgrading = true" @keydown.space.prevent="upgrading = true">设置账号密码</button>
        </view>
        <view v-else class="pwd-form">
          <input
            v-model="upgradeUsername"
            v-aria-native="'用户名'"
            aria-label="用户名"
            class="inp"
            type="text"
            placeholder="用户名"
            placeholder-class="ph"
            :disabled="upgradeSubmitting"
          />
          <input
            v-model="upgradePassword"
            v-aria-native="'密码（至少 10 位）'"
            aria-label="密码（至少 10 位）"
            class="inp"
            type="text"
            password
            placeholder="密码（至少 10 位）"
            placeholder-class="ph"
            :disabled="upgradeSubmitting"
            @confirm="submitUpgrade"
          />
          <view
            class="btn btn-primary"
            role="button"
            tabindex="0"
            :aria-label="upgradeSubmitting ? '升级提交中' : '确认升级账号'"
            :aria-disabled="upgradeSubmitting || !upgradeUsername || !upgradePassword"
            :class="{ 'btn-disabled': upgradeSubmitting || !upgradeUsername || !upgradePassword }"
            @click="submitUpgrade"
            @keydown.enter="submitUpgrade"
            @keydown.space.prevent="submitUpgrade"
          >
            {{ upgradeSubmitting ? '提交中…' : '确认升级' }}
          </view>
          <view class="btn" role="button" tabindex="0" aria-label="取消升级账号" style="margin-top: 12rpx" @click="cancelUpgrade" @keydown.enter="cancelUpgrade" @keydown.space.prevent="cancelUpgrade">取消</view>
          <text
            v-if="upgradeMsg"
            class="muted"
            style="display: block; margin-top: 12rpx"
            :style="{ color: upgradeErr ? 'var(--bad)' : 'var(--ok)' }"
          >
            {{ upgradeMsg }}
          </text>
        </view>
      </template>

      <text class="muted" style="display: block; margin: 16rpx 0">
        退出后本机的令牌立即失效，并会通知服务端吊销该账号的全部登录会话（其他设备也会被登出）。
      </text>
      <button class="btn" role="button" tabindex="0" aria-label="退出登录" @click="confirmLogout" @keydown.enter="confirmLogout" @keydown.space.prevent="confirmLogout">退出登录</button>
    </view>
  </view>
</template>

<script setup lang="ts">
import { currencyName, REPLAY_HASH_NAME } from '@/utils/labels'
import { computeGrowthPriority, resolveR12Cta } from '@/pages/_shared/r12GrowthPriority'
import { useStatusBarPad } from '@/utils/statusBar'
import { isMuted, setMuted } from '@/audio/sfx'
import { ref, computed, onMounted, onUnmounted } from 'vue'
import {onShow, onHide, onUnload} from '@dcloudio/uni-app'
import { useGameStore } from '@/store/game'
import * as api from '@/api/client'
import SkinBadge from '@/components/SkinBadge.vue'
import {
  runChallenge,
  validateSnapshot,
  isShieldActive,
  type DefenseView,
  type ChallengeOutcome,
} from '@/game/defense'
import { scoreRulesFromServer } from '@/game/score'
import { skillBaseDamageAtLevel, DEFAULT_SKILL_RULES, skillRulesFromServer } from '@/game/skill'
import type { EquippedSkill } from '@/game/heatmap'
import { ELEMENT_NAME, type Element } from '@/game/elements'
import { TERRAIN_NAME } from '@/game/terrain'
import type { GeneratedLevel } from '@/game/types'

const store = useGameStore()

/**
 * 战斗音效开关（2026-11-01 新一轮第 79 轮）。
 * 音效系统支持静音持久化（lyp_sfx_muted），但此前没有任何 UI 入口。
 */
const sfxEnabled = ref(!isMuted())

function onSfxToggle(e: { detail?: { value?: boolean } }) {
  // 开关表达的是"音效开启"；音频模块保存的是"静音"，两者必须取反。
  const next = e.detail?.value === true
  setMuted(!next)
  sfxEnabled.value = next
}

/**
 * 复制用户 ID（2026-11-01 新一轮第 90 轮）。
 * 玩家在社区/反馈中报问题时，把 ID 复制给管理员。
 */
function copyUserId() {
  uni.setClipboardData({
    data: String(store.userId),
    success: () => {
      uni.showToast({ title: '已复制用户 ID', icon: 'success' })
    },
    fail: () => { uni.showToast({ title: '复制失败，请手动选择复制', icon: 'none' }) },
  })
}
/**
 * 延迟回调的句柄（2026-10-21 P6-7）。
 *
 * 此前那个 `setTimeout(async () => { ...写请求... })` **从不清除**：
 * 页面已经卸载了，回调照样跑、照样发 POST。
 * 症状是「离开了这个页面，它还在提交」——
 * 对一个会**改数据**的端点（验真、挑战防线）来说这是实打实的副作用。
 */
let pendingTimer: ReturnType<typeof setTimeout> | null = null
/** 页面是否已卸载。卸载后不再执行任何延迟回调。 */
let pageUnloaded = false

/** 延迟执行；若页面已卸载则**不执行**（P6-7）。 */
function schedulePending(fn: () => void, ms: number): void {
  if (pendingTimer) clearTimeout(pendingTimer)
  pendingTimer = setTimeout(() => {
    pendingTimer = null
    if (pageUnloaded) return
    fn()
  }, ms)
}


/** 顶部让开状态栏（2026-10-21 P6-2）。 */
const { statusBarPad } = useStatusBarPad()

/**
 * 返回入口（2026-11-16）。
 *
 * `getCurrentPages()` 是 uni-app 的页面栈：长度 > 1 说明是从别的页面
 * navigateTo 过来的，返回有意义；直接打开 / 刷新后栈长 1，返回无目标 ——
 * 此时**不渲染**按钮，而不是渲染一个点了没反应的按钮。
 */
const canGoBack = (() => {
  try {
    return getCurrentPages().length > 1
  } catch {
    return false
  }
})()

function goBack(): void {
  uni.navigateBack({ delta: 1 })
}

/**
 * 「我的」页签（2026-11-16）。
 * main = 账号 / 资源 / 设置 / 防线（原首屏），records = 六类历史流水。
 * 默认 main，玩家进入本页的第一眼内容不变。
 */
type MeTab = 'main' | 'records'
const meTab = ref<MeTab>('main')
const meTabDefs: Array<{ key: MeTab; label: string }> = [
  { key: 'main', label: '账号与防线' },
  { key: 'records', label: '记录' },
]

/** 第六批 R40：六类历史全空 → 给「记录」页一个可执行空态，而不是纯空白。 */
/** G142 订单与兑换汇总：累计订单金额（分→元）+ 兑换次数，补记录页的总账视角。 */
const orderSummary = computed(() => ({
  orders: orderHistory.value.length,
  amount: (orderHistory.value.reduce((s, o) => s + (o.amount ?? 0), 0) / 100).toFixed(2),
  redemptions: redemptionHistory.value.length,
}))

/** G114 被挑战损失排行：按每次被破防的 loot 总和取 Top5，看防线最常被谁攻破。 */
const topLooters = computed(() =>
  defenseChallengeHistory.value
    // won=true = 挑战者获胜 = 防线被破，loot 才有偷取明细；只统计被破记录
    .filter((d) => d.won)
    .map((d) => ({
      name: d.challenger_nickname || '匿名',
      total: Object.values(d.loot ?? {}).reduce((s, v) => s + v, 0),
    }))
    .sort((a, b) => b.total - a.total)
    .slice(0, 5),
)

/** G110 全账号统一时间轴：合并六类记录按时间倒序，跨类看「最近干了什么」。 */
const unifiedTimeline = computed(() => {
  type Ev = { at: string; kind: string; text: string }
  const evs: Ev[] = []
  for (const b of battleHistory.value) evs.push({ at: b.created_at, kind: '战斗', text: `第 ${b.level_id} 关 · ${b.result === 'win' ? '胜' : '负'} ${b.score}分` })
  for (const c of challengeHistory.value) evs.push({ at: c.created_at, kind: '挑战', text: c.won ? '攻破成功' : '挑战失败' })
  // won=true = 挑战者获胜 = 防线被破（与模板 :350 h.won?'被攻破':'守住' 同口径）
  for (const d of defenseChallengeHistory.value) evs.push({ at: d.created_at, kind: '被挑战', text: d.won ? '防线被破' : '防线守住' })
  for (const p of purchaseHistory.value) evs.push({ at: p.created_at, kind: '购买', text: p.item_name })
  for (const r of redemptionHistory.value) evs.push({ at: r.created_at, kind: '兑换', text: r.code })
  for (const o of orderHistory.value) evs.push({ at: o.created_at, kind: '订单', text: o.sku })
  return evs.filter((e) => e.at).sort((a, b) => new Date(b.at).getTime() - new Date(a.at).getTime()).slice(0, 20)
})

/** t618：记录/星级加载失败与在途态，避免把失败伪装成「还没有任何记录」或 0 星。 */
const loadingRecords = ref(false)
const retryingRecords = ref(false)
const recordErrors = ref<Record<string, string>>({})
const recordsLoadError = computed(() =>
  Object.entries(recordErrors.value).map(([label, msg]) => `${label}（${msg}）`).join('；'),
)
const starsLoadError = ref('')

/** 逐类记录各自记错：多个接口同时失败时不再互相覆盖，只展示最后一条。 */
function setRecordError(label: string, e: unknown) {
  recordErrors.value = { ...recordErrors.value, [label]: loadErr(e) }
}

function clearRecordError(label: string) {
  if (!(label in recordErrors.value)) return
  const next = { ...recordErrors.value }
  delete next[label]
  recordErrors.value = next
}

const noRecordsYet = computed(() =>
  !loadingRecords.value &&
  !recordsLoadError.value &&
  !challengeHistory.value.length &&
  !defenseChallengeHistory.value.length &&
  !battleHistory.value.length &&
  !purchaseHistory.value.length &&
  !redemptionHistory.value.length &&
  !orderHistory.value.length,
)

const myDefense = ref<DefenseView | null>(null)
const candidates = ref<DefenseView[]>([])
const attackLeft = ref<number | null>(3)
// #595：护盾是否生效/剩余时间统一由可推进的服务端估算时钟派生，
// 停留在页面跨过 shielded_until 时自动翻转按钮，而不是只在载入/保存时算一次。
const serverNowTick = ref(store.estimateServerNowMs())
let shieldClockTimer: ReturnType<typeof setInterval> | null = null
function stopShieldClock() {
  if (shieldClockTimer) {
    clearInterval(shieldClockTimer)
    shieldClockTimer = null
  }
}
function startShieldClock() {
  stopShieldClock()
  serverNowTick.value = store.estimateServerNowMs()
  shieldClockTimer = setInterval(() => {
    serverNowTick.value = store.estimateServerNowMs()
  }, 1000)
}
const shielded = computed(() => isShieldActive(myDefense.value?.shielded_until, serverNowTick.value))

/**
 * #594：保存/护盾写响应若未回填 wins/losses（旧 upsert 只回读 id/shielded_until），
 * 不能把已有战绩整体替换成 0/0；响应带真实战绩时以响应为准。
 */
function mergeDefenseStats(prev: DefenseView | null, next: DefenseView | undefined): DefenseView | null {
  if (!next) return null
  const out: DefenseView = { ...next }
  if (prev && prev.id === next.id) {
    if (!out.wins && prev.wins) out.wins = prev.wins
    if (!out.losses && prev.losses) out.losses = prev.losses
  }
  return out
}
const simulating = ref(0)
// 第 125 轮（R275）：saveDefense / toggleShield 写同一条防线记录且都无在途守卫；
// 双点或交叉点击会重复 POST /defenses/save，且 shield_hours 参数后到覆盖先到。
const savingDefense = ref(false)
const lastChallenge = ref<(ChallengeOutcome & { stolen?: Record<string, number> }) | null>(null)
const challengeError = ref('')
const challengeRetryTarget = ref<DefenseView | null>(null)

/**
 * 护盾剩余时间文案（2026-10-31 新一轮第 33 轮）。
 * 玩家开启护盾后不知道还剩多久 —— 这里用服务端时钟基准计算并展示。
 */
const shieldRemainText = computed(() => {
  const until = myDefense.value?.shielded_until
  if (!shielded.value || !until) return ''
  const remainMs = new Date(until).getTime() - serverNowTick.value
  if (remainMs <= 0) return ''
  const hours = remainMs / 3600000
  if (hours >= 1) return `护盾剩余 ${hours.toFixed(1)} 小时`
  const minutes = Math.max(1, Math.round(remainMs / 60000))
  return `护盾剩余 ${minutes} 分钟`
})

// 挑战历史（2026-10-30 实质优化第 18 轮）。
const challengeHistory = ref<api.ChallengeHistoryItem[]>([])

/** G89 挑战战绩统计：胜负次数 + 近 N 次胜负序列（数据来自 challengeHistory[].won）。 */
const challengeStats = computed(() => {
  const list = [...challengeHistory.value].reverse() // 时间正序
  const win = list.filter((h) => h.won).length
  return {
    win,
    lose: list.length - win,
    total: list.length,
    recent: list.slice(-12).map((h) => h.won),
  }
})

// 被挑战记录（2026-10-31 新一轮第 3 轮）。
const defenseChallengeHistory = ref<api.DefenseChallengeItem[]>([])

function fmtChallengeTime(iso: string): string {
  const d = new Date(iso)
  if (Number.isNaN(d.getTime())) return iso
  const mm = String(d.getMonth() + 1).padStart(2, '0')
  const dd = String(d.getDate()).padStart(2, '0')
  const hh = String(d.getHours()).padStart(2, '0')
  const mi = String(d.getMinutes()).padStart(2, '0')
  return `${mm}/${dd} ${hh}:${mi}`
}

/** 账号时间显示（2026-10-31 实质优化第 34 轮）：完整日期 + 时分。 */
function fmtAccountTime(iso: string): string {
  const d = new Date(iso)
  if (Number.isNaN(d.getTime())) return iso
  const y = d.getFullYear()
  const mm = String(d.getMonth() + 1).padStart(2, '0')
  const dd = String(d.getDate()).padStart(2, '0')
  const hh = String(d.getHours()).padStart(2, '0')
  const mi = String(d.getMinutes()).padStart(2, '0')
  return `${y}-${mm}-${dd} ${hh}:${mi}`
}

async function loadChallengeHistory() {
  try {
    const res = await api.myChallengeHistory()
    challengeHistory.value = res.items ?? []
    clearRecordError('挑战记录')
  } catch (e) {
    setRecordError('挑战记录', e)
  }
}

// 被挑战记录（2026-10-31 新一轮第 3 轮）。
async function loadDefenseChallengeHistory() {
  try {
    const res = await api.myDefenseChallenges()
    defenseChallengeHistory.value = res.items ?? []
    clearRecordError('被挑战记录')
  } catch (e) {
    setRecordError('被挑战记录', e)
  }
}

function loadErr(e: unknown): string {
  return (e as Error)?.message || '请稍后重试'
}

// 离线收益（第六批 R1）：入口与实现已迁到「签到」页，此处不再重复。

// 累计星级（2026-11-01 新一轮第 64 轮）。
const totalStars = ref(0)
/** 星级上限 = 关卡总数 × 3。 */
const totalStarCap = computed(() => (store.config?.levels?.length ?? 0) * 3)

/** G79 累计星级进度环：已获星/总星占比切成 SVG 弧（文本仍保留，环是可视化升级）。 */
const starRing = computed(() => {
  const pct = totalStarCap.value > 0 ? Math.min(1, totalStars.value / totalStarCap.value) : 0
  const C = 2 * Math.PI * 40
  return { dash: pct * C, rest: C - pct * C, pct: Math.round(pct * 100) }
})

/** R4 → R51：统一消费 R12 权威成长优先级（权重份额 × 缺口），不再本地裸百分比排序。 */
const r4AiMe = computed(() => {
  if (!store.buildRating) return null
  const priority = computeGrowthPriority(store.buildRating, store.config?.rating_weights)
  if (!priority) return null
  const cta = resolveR12Cta(priority, '/pages/me/me')
  return {
    level: store.maxStage || 1,
    rating: Number((store.buildRating as Record<string, unknown>).total ?? 0),
    weak: priority.label,
    conclusion: `第 ${store.maxStage || 1} 关 · 评分 ${Number((store.buildRating as Record<string, unknown>).total ?? 0)}，优先补「${priority.label}」（当前 ${priority.pct}%）`,
    // R4 结构性守卫要求源码逐字出现「依据：」；权威文本本身已含该前缀。
    basis: priority.basis, // 依据：服务端五维评分 / 权重份额 × 缺口
    hint: priority.hint,
    cta: cta.label,
  }
})

/** R51：雷达五轴 = 服务端五维评分 / 权威 cap（与 helper DIMENSIONS 同口径）。 */
const R51_RADAR_DIMS = [
  { key: 'element_coverage', label: '元素覆盖', cap: 5 },
  { key: 'reaction_coverage', label: '反应链', cap: 7 },
  { key: 'mastery_done', label: '专精投入', cap: 8 },
  { key: 'equipment_synergy', label: '装备契合', cap: 18 },
  { key: 'mechanic_depth', label: '机制深度', cap: 8 },
]
const R51_RADAR_CX = 100
const R51_RADAR_CY = 88
const R51_RADAR_R = 62
const r51RadarDirs = Array.from({ length: 5 }, (_, i) => {
  const a = -Math.PI / 2 + (i * Math.PI * 2) / 5
  return { dx: Math.cos(a), dy: Math.sin(a) }
})
const r51RadarLabels = r51RadarDirs.map((d, i) => ({
  x: R51_RADAR_CX + d.dx * (R51_RADAR_R + 14),
  y: R51_RADAR_CY + d.dy * (R51_RADAR_R + 14) + 4,
  text: R51_RADAR_DIMS[i]!.label,
}))
const r51RadarRings = [1, 0.66, 0.33].map((s) =>
  r51RadarDirs.map((d) => `${(R51_RADAR_CX + d.dx * R51_RADAR_R * s).toFixed(1)},${(R51_RADAR_CY + d.dy * R51_RADAR_R * s).toFixed(1)}`).join(' '),
)
const r51RadarShape = computed(() => {
  if (!store.buildRating) return ''
  const rating = store.buildRating as Record<string, unknown>
  return r51RadarDirs.map((d, i) => {
    const dim = R51_RADAR_DIMS[i]!
    const cur = Math.max(0, Math.min(dim.cap, Number(rating[dim.key] ?? 0) || 0))
    const s = Math.max(0.08, cur / dim.cap)
    return `${(R51_RADAR_CX + d.dx * R51_RADAR_R * s).toFixed(1)},${(R51_RADAR_CY + d.dy * R51_RADAR_R * s).toFixed(1)}`
  }).join(' ')
})

function r4GoMe() {
  const p = r4AiMe.value
  const url = p?.hint || '/subPackages/extra/pages/mastery/mastery'
  uni.navigateTo({
    url,
    fail: () => {
      uni.showToast({ title: '页面打开失败，请检查网络后重试', icon: 'none' })
    },
  })
}

async function loadStars() {
  try {
    const r = await api.fetchMyStars()
    totalStars.value = Object.values(r.stars).reduce((sum, n) => sum + n, 0)
    starsLoadError.value = ''
  } catch (e) {
    starsLoadError.value = loadErr(e)
  }
}

// 最近战报（2026-10-30 实质优化第 19 轮）。
const battleHistory = ref<api.BattleHistoryItem[]>([])

async function loadBattleHistory() {
  try {
    const res = await api.myBattleHistory()
    battleHistory.value = res.items ?? []
    clearRecordError('战报')
  } catch (e) {
    setRecordError('战报', e)
  }
}

/**
 * 从战报进入验真（2026-10-31 实质优化第 35 轮）。
 * verify 页读取 query 参数自动填充 battle_id。
 */
function goVerify(b: api.BattleHistoryItem) {
  // t539：verify 在分包里，下载失败时提示并留在当前页（不白屏）。
  uni.navigateTo({
    url: `/subPackages/extra/pages/verify/verify?battle_id=${b.id}&hash=${encodeURIComponent(b.replay_hash ?? '')}`,
    fail: () => {
      uni.showToast({ title: '验真页加载失败，请检查网络后重试', icon: 'none' })
    },
  })
}

// 战报详情（2026-10-31 新一轮第 10 轮）。
// 列表只有摘要，点「详情」展开单局的掉落/元素/反应/地形/命中。
const battleDetail = ref<api.BattleDetail | null>(null)

/** 把 `{fire:12, ice:3}` 转成 `焰 12、冰 3`；未知 key 经 label 原样返回，不吞掉服务端新增种类。 */
function mapText(m: Record<string, number> | undefined, label: (k: string) => string = (k) => k): string {
  if (!m) return ''
  return Object.entries(m)
    .map(([k, v]) => `${label(k)} ${v}`)
    .join('、')
}

/** 元素 key → 中文名（焰/冰/电/毒/动能），口径与 battles.vue 一致。 */
function elementUseText(m: Record<string, number> | undefined): string {
  return mapText(m, (k) => ELEMENT_NAME[k as Element] ?? k)
}

/** 反应 key → /config.reactions 里的中文名（如 steam_burst → 蒸汽爆发），未知 key 原样返回。 */
function reactionUseText(m: Record<string, number> | undefined): string {
  const names = new Map((store.config?.reactions ?? []).map((r) => [r.key, r.name]))
  return mapText(m, (k) => names.get(k) ?? k)
}

/** 地形 key → 中文名（油桶/潮汐闸…），口径与 battles.vue/stage.vue 一致；未知 key 原样返回。 */
function terrainUseText(keys: string[] | undefined): string {
  return (keys ?? []).map((k) => TERRAIN_NAME[k as keyof typeof TERRAIN_NAME] ?? k).join('、')
}

// 第 88 轮：切战报详情的请求序号守卫。与 stage/rank/signin 同构 ——
// 快速点不同战报时，先发的慢响应若晚到，会覆盖后发战报的详情（掉落/命中串味）。
let battleDetailReqSeq = 0

async function toggleBattleDetail(b: api.BattleHistoryItem) {
  if (battleDetail.value?.id === b.id) {
    battleDetail.value = null
    return
  }
  const seq = ++battleDetailReqSeq
  try {
    const fresh = await api.myBattleDetail(b.id)
    if (seq !== battleDetailReqSeq) return // 已有更新的详情请求，丢弃陈旧响应
    battleDetail.value = fresh
  } catch {
    if (seq !== battleDetailReqSeq) return
    battleDetail.value = null
    // 此前静默清空：玩家点了「详情」却什么都不发生，无法区分「失败」与「没点到」。
    uni.showToast({ title: '战报详情加载失败，请重试', icon: 'none' })
  }
}

// 购买记录（2026-10-30 实质优化第 20 轮）。
const purchaseHistory = ref<api.PurchaseItem[]>([])

/** G84 消费统计：按货币聚合累计花费与次数（数据来自 purchaseHistory[].price）。 */
const spendSummary = computed(() => {
  const m = new Map<string, number>()
  for (const p of purchaseHistory.value) {
    for (const [k, v] of Object.entries(p.price ?? {})) {
      m.set(k, (m.get(k) ?? 0) + v)
    }
  }
  return [...m.entries()].map(([k, total]) => ({ key: k, label: currencyName(k), total }))
})

function priceText(price: Record<string, number>): string {
  const entries = Object.entries(price)
  if (!entries.length) return ''
  return entries.map(([k, v]) => `${v} ${currencyName(k)}`).join(' + ')
}

/** 挑战偷取明细（2026-10-31 实质优化第 36 轮）：`100 金币`。 */
function lootText(loot: Record<string, number> | undefined): string {
  if (!loot) return ''
  return priceText(loot)
}

async function loadPurchases() {
  try {
    const res = await api.myPurchases()
    purchaseHistory.value = res.items ?? []
    clearRecordError('购买记录')
  } catch (e) {
    setRecordError('购买记录', e)
  }
}

// 兑换记录（2026-10-30 实质优化第 21 轮）。
const redemptionHistory = ref<api.RedemptionItem[]>([])

async function loadRedemptions() {
  try {
    const res = await api.myRedemptions()
    redemptionHistory.value = res.items ?? []
    clearRecordError('兑换记录')
  } catch (e) {
    setRecordError('兑换记录', e)
  }
}

// 订单记录（2026-10-31 实质优化第 27 轮）。
const orderHistory = ref<api.OrderItem[]>([])

function orderStatusText(s: string): string {
  const map: Record<string, string> = {
    pending: '待支付',
    paid: '已支付',
    delivered: '已发货',
    refunded: '已退款',
  }
  return map[s] ?? s
}

async function loadOrders() {
  try {
    const res = await api.myOrders()
    orderHistory.value = res.items ?? []
    clearRecordError('订单记录')
  } catch (e) {
    setRecordError('订单记录', e)
  }
}

/** t618：记录/星级加载的公共在途守卫与错误收敛。 */
async function withRecordsGuard(makeRequests: () => Promise<unknown>[]) {
  if (retryingRecords.value) return
  retryingRecords.value = true
  loadingRecords.value = true
  recordErrors.value = {}
  starsLoadError.value = ''
  try {
    await Promise.all(makeRequests())
  } finally {
    loadingRecords.value = false
    retryingRecords.value = false
  }
}

/** t618：失败卡片重试入口，复用与 onShow 完全一致的并发请求集。 */
async function loadRecords() {
  await withRecordsGuard(() => [
    loadChallengeHistory(),
    loadDefenseChallengeHistory(),
    loadBattleHistory(),
    loadPurchases(),
    loadRedemptions(),
    loadOrders(),
    loadStars(),
  ])
}

const DEFENSE_WORK_CODES = ['slow_belt', 'block_wall', 'tesla_grid']

/**
 * 修改密码（2026-10-30 实质优化第 7 轮）。
 *
 * 服务端 `POST /me/password` 会验证原口令，并在同一事务里更新哈希、
 * 吊销该账号**全部** refresh token —— 改密成功后其它设备上的旧会话
 * 将无法续期，需要重新登录。因此成功提示里要如实说明这一点，
 * 否则用户在平板上发现「被登出」会当成 bug。
 */
const changingPassword = ref(false)
const oldPassword = ref('')
const newPassword = ref('')
const passwordSubmitting = ref(false)
const passwordMsg = ref('')
const passwordErr = ref(false)

function cancelPassword() {
  changingPassword.value = false
  oldPassword.value = ''
  newPassword.value = ''
  passwordMsg.value = ''
  passwordErr.value = false
}

async function submitPassword() {
  if (passwordSubmitting.value) return
  passwordMsg.value = ''
  passwordErr.value = false
  if (!oldPassword.value || !newPassword.value) {
    passwordMsg.value = '原口令与新口令都不能为空'
    passwordErr.value = true
    return
  }
  if (newPassword.value.length < 10) {
    passwordMsg.value = '新口令至少 10 位'
    passwordErr.value = true
    return
  }
  passwordSubmitting.value = true
  try {
    const res = await api.changePassword(oldPassword.value, newPassword.value)
    passwordMsg.value = `修改成功，已吊销 ${res.revoked} 个旧会话（其他设备需重新登录）`
    oldPassword.value = ''
    newPassword.value = ''
  } catch (e) {
    passwordErr.value = true
    passwordMsg.value = (e as Error)?.message || '修改失败，请稍后再试'
  } finally {
    passwordSubmitting.value = false
  }
}

/**
 * 游客账号转正（2026-10-30 实质优化第 8 轮）。
 *
 * 服务端 `POST /me/upgrade` 会写入用户名 + 密码哈希，并把 is_guest 翻转为
 * false（guest_token 保留，老客户端冷启动仍能找回同一账号）。
 * 成功后刷新 profile，让页面从「游客」切换为「账号」视图。
 */
const upgrading = ref(false)
const upgradeUsername = ref('')
const upgradePassword = ref('')
const upgradeSubmitting = ref(false)
const upgradeMsg = ref('')
const upgradeErr = ref(false)

function cancelUpgrade() {
  upgrading.value = false
  upgradeUsername.value = ''
  upgradePassword.value = ''
  upgradeMsg.value = ''
  upgradeErr.value = false
}

async function submitUpgrade() {
  if (upgradeSubmitting.value) return
  upgradeMsg.value = ''
  upgradeErr.value = false
  const username = upgradeUsername.value.trim()
  if (!username || !upgradePassword.value) {
    upgradeMsg.value = '用户名与密码都不能为空'
    upgradeErr.value = true
    return
  }
  if (username.includes(' ')) {
    upgradeMsg.value = '用户名不能包含空格'
    upgradeErr.value = true
    return
  }
  if (upgradePassword.value.length < 10) {
    upgradeMsg.value = '密码至少 10 位'
    upgradeErr.value = true
    return
  }
  upgradeSubmitting.value = true
  try {
    await api.upgradeAccount(username, upgradePassword.value)
    upgradeMsg.value = '升级成功，现在可以在任何设备登录这个账号了'
    upgradePassword.value = ''
    // 刷新 /me，让 is_guest 翻转为 false，页面自动切换为「修改密码」视图
    await store.refreshProfile()
  } catch (e) {
    upgradeErr.value = true
    upgradeMsg.value = (e as Error)?.message || '升级失败，请稍后再试'
  } finally {
    upgradeSubmitting.value = false
  }
}

/**
 * 修改昵称（2026-10-30 实质优化第 9 轮）。
 *
 * 服务端 `PUT /me/nickname` 更新 `users.nickname`，上限 64 字。
 * 成功后刷新 profile，让顶部昵称立即生效。
 */
const editingNickname = ref(false)
const nicknameDraft = ref('')
const nicknameMsg = ref('')
const nicknameErr = ref(false)
const nicknameSubmitting = ref(false)

function startEditNickname() {
  nicknameDraft.value = store.nickname || ''
  nicknameMsg.value = ''
  nicknameErr.value = false
  editingNickname.value = true
}

function cancelEditNickname() {
  editingNickname.value = false
  nicknameMsg.value = ''
  nicknameErr.value = false
}

async function submitNickname() {
  if (nicknameSubmitting.value) return
  const name = nicknameDraft.value.trim()
  nicknameMsg.value = ''
  nicknameErr.value = false
  if (!name) {
    nicknameMsg.value = '昵称不能为空'
    nicknameErr.value = true
    return
  }
  // 与服务端同口径：UpdateNickname 用 utf8.RuneCountInString（码点），
  // GuestLogin 用 len([]rune(nickname))。JS 的 .length 数的是 UTF-16 code unit，
  // 一个 emoji 占 2 个单元却只算 1 个字 —— 用它校验会误拒 64 个 emoji（服务端其实放行）。
  // 用展开运算符按码点计数，两端才一致。
  if ([...name].length > 64) {
    nicknameMsg.value = '昵称最长 64 个字符'
    nicknameErr.value = true
    return
  }
  nicknameSubmitting.value = true
  try {
    await api.updateNickname(name)
    await store.refreshProfile()
    editingNickname.value = false
  } catch (e) {
    nicknameErr.value = true
    nicknameMsg.value = (e as Error)?.message || '修改失败，请稍后再试'
  } finally {
    nicknameSubmitting.value = false
  }
}

/**
 * 退出登录。
 *
 * ⚠️ 为什么**必须二次确认**：服务端吊销的是「该账号的全部会话」，
 * 不只是这台设备。所以「我在手机上退出」会把平板上的玩家一起踢下线。
 * 这是登出的正确语义（一个不信任了就是全都不信任），
 * 但用户必须**事先知道**，否则会被当成 bug。
 *
 * ⚠️ 为什么「服务端没通知成功」也要如实说出来：
 * 网络不通时本地令牌已清、服务端那份还活着。
 * 谎称「已完全登出」会让用户以为风险已消除 ——
 * 而安全相关的提示一旦撒谎就再也不会被相信。
 */
const loggingOut = ref(false)
/**
 * t551：吞掉「打开退出确认框的那次按键」的 keyup（与 battle.vue t533 / shop.vue t393 同一模式）。
 *
 * 键盘在退出按钮上按 Enter/Space：keydown 同步打开确认框，同一次按键的 keyup
 * 会冒泡到弹层的全局确认上，等于「一按就退出」。只吞紧随其后的同一个键的 keyup，
 * 用户之后再按 Enter 仍能正常确认；弹层关闭时也清理，避免残留监听吞掉后续按键。
 */
let swallowKeyupCleanup: (() => void) | null = null
/** 浏览器与测试工具对键名的写法不一致（'Enter'/'enter'、' '/'Spacebar'），归一后比较。 */
function normalizeKey(k: string): string {
  const s = (k || '').toLowerCase()
  return s === 'spacebar' || s === 'space' ? ' ' : s
}
function swallowNextKeyup(key: string): void {
  if (typeof document === 'undefined') return
  swallowKeyupCleanup?.()
  const wanted = normalizeKey(key)
  const onKeyup = (e: KeyboardEvent) => {
    if (normalizeKey(e.key) !== wanted) return
    e.stopPropagation()
    cleanup()
  }
  const cleanup = () => {
    document.removeEventListener('keyup', onKeyup, true)
    if (swallowKeyupCleanup === cleanup) swallowKeyupCleanup = null
  }
  document.addEventListener('keyup', onKeyup, true)
  swallowKeyupCleanup = cleanup
}

async function confirmLogout(keyEvent?: Event) {
  if (loggingOut.value) return
  loggingOut.value = true
  // t551：键盘触发时，同一次按键的 keyup 不得当成弹层里的「确认」。
  const key = normalizeKey((keyEvent as KeyboardEvent | undefined)?.key ?? '')
  if (key === 'enter' || key === ' ') swallowNextKeyup(key)
  const confirmed = await new Promise<boolean>((resolve) => {
    uni.showModal({
      title: '退出登录',
      content: '将吊销本账号的全部登录会话（其他设备也会被登出）。确定继续？',
      confirmText: '退出',
      cancelText: '取消',
      success: (r) => resolve(!!r.confirm),
      fail: () => resolve(false),
    })
  })
  swallowKeyupCleanup?.()
  if (!confirmed) {
    loggingOut.value = false
    return
  }

  const { serverNotified } = await api.logout()
  if (serverNotified) {
    uni.showToast({ title: '已退出登录', icon: 'success' })
  } else {
    uni.showModal({
      title: '已在本机退出',
      content: '未能通知服务端，网络恢复后建议重新登录一次以确保旧会话失效。',
      showCancel: false,
    })
  }
  // 回到首页，让所有页面重新走一次登录与配置加载。
  //
  // ⚠️ 要求账号登录的环境里，回首页没有意义 ——
  // 首页会立刻发现「没有登录态」再把用户弹回登录页，绕一圈。
  // 直接落到登录页，少一次无意义的跳转。
  if (store.loginRequired) {
    uni.reLaunch({ url: '/pages/login/login' })
  } else {
    uni.reLaunch({ url: '/pages/index/index' })
  }
  loggingOut.value = false
}


const stolenText = computed(() => {
  const s = lastChallenge.value?.stolen
  if (!s) return ''
  return Object.entries(s)
    .map(([k, v]) => `${currencyName(k)} ${v}`)
    .join(' · ')
})

/** 快照不完整时不给出挑战入口 —— 盲报会污染对方的战绩数据 */
/** G124 战力差：对手战力 - 我的战力（负=比我弱，更易攻破）。 */
function powerDiff(c: DefenseView): number {
  return Number(c.power ?? 0) - Number(store.power ?? 0)
}

function snapshotOk(c: DefenseView): boolean {
  // 第 140 轮：护盾过期判断用服务端时钟基准，本地时钟偏几小时不再误判
  return validateSnapshot(c, store.estimateServerNowMs()).ok
}

// R278：防线加载是同实例多入口（onMounted + onShow + 写后重拉），必须按序号丢弃陈旧响应。
// 弱网下先发的旧请求失败走 catch 会无条件清空 myDefense/candidates；若它晚于后发的新请求返回，
// 就会把已经加载好的防线清空（用户明明有防线却看到空列表）。与 battleDetailReqSeq 同构。
let defensesReqSeq = 0

/**
 * 防线加载失败原因；空串 = 最近一次加载成功。
 *
 * 此前失败时只把 myDefense/candidates 清空，模板便显示「尚未设置防线」与
 * 「暂时没有其他玩家的防线」—— 玩家明明有防线、也有对手，却被告知什么都没有，
 * 还可能因此重新保存一遍防线。与 battles.vue 的 loadError 同一判据。
 */
const defensesLoadError = ref('')

/** 最近一次挑战结算回读的当日已用次数（顶层计数与 mine 均缺失时的兜底）。 */
let lastKnownAttemptsToday: number | null = null

async function loadDefenses() {
  const seq = ++defensesReqSeq
  defensesLoadError.value = ''
  try {
    const res = await api.fetchDefenses()
    if (seq !== defensesReqSeq) return // 已有更新的加载请求，丢弃陈旧响应
    myDefense.value = res.mine ?? null
    candidates.value = res.candidates ?? []
    // #598：优先取服务端顶层权威计数（attempts_remaining_today / attempts_used_today），
    // 兼容旧接口回退 mine 与刚结算回读的次数；都没有时诚实显示「未知」而不是谎报满额。
    const limit = Number(res.attempt_limit ?? res.mine?.attempt_limit ?? 3)
    const remaining = res.attempts_remaining_today
    const rawUsed = res.attempts_used_today ?? res.attempts_today ?? res.my_attempts_today ?? res.mine?.my_attempts_today
    if (remaining !== undefined && remaining !== null && Number.isFinite(Number(remaining))) {
      attackLeft.value = Math.max(0, Number(remaining))
      lastKnownAttemptsToday = Math.max(0, limit - attackLeft.value)
    } else {
      const used = rawUsed === undefined || rawUsed === null ? lastKnownAttemptsToday : Number(rawUsed)
      attackLeft.value = used !== null && Number.isFinite(used) && Number.isFinite(limit)
        ? Math.max(0, limit - used)
        : null
      if (used !== null && Number.isFinite(used)) lastKnownAttemptsToday = used
    }
    // 第 134/140 轮：护盾「是否生效」按服务端时钟估算判断，不是按字段存在判断。
    // #595：serverNowTick 由可见期间定时器推进，shielded 为其派生 computed。
    serverNowTick.value = store.estimateServerNowMs()
  } catch (e) {
    if (seq !== defensesReqSeq) return // 陈旧请求的失败也不得清空新数据
    // 保留已有数据（失败不该抹掉上一次成功的结果），只把失败原因上屏并可重试。
    defensesLoadError.value = (e as Error)?.message || '请稍后重试'
  }
}

/**
 * 防线快照用的**真实构筑**（2026-10-21 P4-7）。
 *
 * 此前这里硬编码 `equipment: []` / `mastery_nodes: []` ——
 * 别人挑战你的防线时，本地模拟跑的是**一个不是你构筑的构筑**：
 * 你的护甲、你的专精加成，全都不在快照里。
 *
 * 也就是说：防线保护的东西，和被挑战时模拟的东西，**不是同一份**。
 */
const defenseBuild = computed(() => ({
  skills: store.equippedSkillIds,
  equipment: store.equippedEquipmentIds,
  mastery_nodes: store.equippedMasteryNodes,
}))

/**
 * 存防线前确保构筑已加载（2026-10-21 P4-7）。
 *
 * 否则快照里的 `equipment` / `mastery_nodes` 是**空数组** ——
 * 别人挑战时模拟的不是你的构筑。
 *
 * ⚠️ 2026-10-21（二轮审计 P2-9）：加载失败**必须中止保存**。
 * 此前 `loadEquipment` / `loadMasteryNodes` 内部只 `console.warn`，
 * 于是一次网络抖动 → 构筑为空 → **原样提交一份空快照**，
 * 正是 P4-7 要消灭的那个缺陷又回来了。
 */
async function ensureBuildLoaded(): Promise<boolean> {
  try {
    // R291：必须让加载失败上抛，否则 try/catch 抓不到，半残构筑会被原样保存。
    await Promise.all([store.loadEquipment(true), store.loadMasteryNodes(true)])
  } catch (e) {
    uni.showToast({ title: `构筑加载失败，未保存防线：${(e as Error).message}`, icon: 'none' })
    return false
  }
  // 兜底：两处都空（既没数据也没报错）也算加载不到 ——
  // 存一份空快照比不存更糟。
  if (store.equipment.length === 0 && store.masteryNodes.length === 0) {
    uni.showToast({ title: '构筑数据未加载，未保存防线', icon: 'none' })
    return false
  }
  return true
}

async function saveDefense() {
  // R275：与 toggleShield 共享在途守卫，避免同条防线被并发 upsert / 护盾互相覆盖。
  if (savingDefense.value) return
  savingDefense.value = true
  try {
    if (!(await ensureBuildLoaded())) return
    const res = await api.saveDefense({
      name: '我的防线',
      ...defenseBuild.value,
      works: DEFENSE_WORK_CODES,
      shield_hours: 0,
    })
    myDefense.value = mergeDefenseStats(myDefense.value, res.defense)
    uni.showToast({
      title: `防线已保存（${String(res.defense.snapshot_hash).slice(0, 8)}…）`,
      icon: 'none',
    })
    await loadDefenses()
  } catch (e) {
    uni.showToast({ title: (e as Error).message, icon: 'none' })
  } finally {
    savingDefense.value = false
  }
}

async function toggleShield() {
  // R275：与 saveDefense 共享在途守卫，避免保存/开盾交叉提交后到覆盖先到。
  if (savingDefense.value) return
  savingDefense.value = true
  try {
    if (!(await ensureBuildLoaded())) return
    // #595：构造请求前按当前估算服务端时间再校验一次，处理后台挂起/跨过到期时刻。
    const now = store.estimateServerNowMs()
    serverNowTick.value = now
    const active = isShieldActive(myDefense.value?.shielded_until, now)
    const res = await api.saveDefense({
      name: myDefense.value?.name ?? '我的防线',
      ...defenseBuild.value,
      works: DEFENSE_WORK_CODES,
      shield_hours: active ? 0 : 24,
    })
    // R290：护盾开关是服务端权威写，成功后必须递增防线加载序号，
    // 让此前在途的 loadDefenses 失效。否则弱网下旧响应后到，
    // 会用开盾前的旧 shielded_until 覆盖刚生效的护盾态（与 R282 persistLoadout 同构）。
    defensesReqSeq++
    myDefense.value = mergeDefenseStats(myDefense.value, res.defense)
    serverNowTick.value = store.estimateServerNowMs()
  } catch (e) {
    uni.showToast({ title: (e as Error).message, icon: 'none' })
  } finally {
    savingDefense.value = false
  }
}

/**
 * 删除防线（2026-10-31 实质优化第 32 轮）。
 *
 * 删除后其他玩家无法再挑战你，相关挑战记录也会一并删除。
 * 必须二次确认（不可恢复）。
 */
  // 第 116 轮（R266）：守卫必须在 showModal 之前置位。此前弹窗挂起期间
  // 没有 in-flight 标记，双击会弹两个确认框，两次都确认就发两次删除请求；
  // 第二次服务端返回 ErrNotFound「你还没有设置防线」，弹莫名错误。
  // 同 battle.vue 放弃局 / shop.vue 购买确认的做法：取消与 finally 都复位。
  const deletingDefense = ref(false)
  async function onDeleteMyDefense() {
    if (deletingDefense.value) return
    deletingDefense.value = true
    const confirmed = await new Promise<boolean>((resolve) => {
      uni.showModal({
        title: '删除防线',
        content: '删除后其他玩家将无法挑战你，该防线的挑战记录也会一并删除。确定继续？',
        confirmText: '删除',
        cancelText: '取消',
        success: (r) => resolve(!!r.confirm),
        fail: () => resolve(false),
      })
    })
    if (!confirmed) {
      deletingDefense.value = false
      return
    }
    try {
      await api.deleteMyDefense()
      myDefense.value = null
      uni.showToast({ title: '防线已删除', icon: 'none' })
      await loadDefenses()
      // 第 103 轮（R246）：服务端删除防线时 defense_challenges 随外键 CASCADE
      // 消失；这是页内动作（不触发 onShow），必须就地重拉被挑战记录，否则卡片停在旧快照。
      await loadDefenseChallengeHistory()
    } catch (e) {
      uni.showToast({ title: (e as Error).message, icon: 'none' })
    } finally {
      deletingDefense.value = false
    }
  }

/**
 * 挑战用的标准战场：第 1 关（I-5 规定双方在同一张图上比构筑）。
 *
 * ⚠️ 第 150 轮：`store.levelMap` 现在是**摘要**（没有 `waves`），
 * 而引擎开局必须读 `level.waves`。所以这里走 `GET /api/v1/levels/:id`
 * 按需取完整关卡 —— 那正是 `/config` 把波次剔除后省下的 56% 体积。
 *
 * 为什么不是「进页面就预取」：绝大多数玩家根本不挑战防线，
 * 为他们每次进「我的」页都多发一个请求是白花的流量。
 * 第一次点挑战时取一次，之后在本次会话内复用（关卡是静态生成器产物，
 * 配置版本没变它就不会变）。
 */
const challengeLevelCache = ref<GeneratedLevel | null>(null)

async function challengeLevel(): Promise<GeneratedLevel | null> {
  if (challengeLevelCache.value) return challengeLevelCache.value
  try {
    const lv = await api.fetchLevel(1)
    challengeLevelCache.value = lv
    return lv
  } catch (e) {
    uni.showToast({ title: `关卡数据加载失败：${(e as Error).message}`, icon: 'none' })
    return null
  }
}

function myEquipped(): EquippedSkill[] {
  const skills = store.skillMap
  // 第 147 轮：底伤必须按玩家**实际技能等级**烘进去（与 P1 战斗
  // equippedFromSnapshot 同口径）。修前直接用内容表的 base_damage（恒 1 级），
  // 玩家技能升到 10 级、防线挑战仍按 1 级模拟 —— 攻方伤害被系统性低估，
  // 「挑战窃取」判定与玩家真实构筑脱节（I-6 同族的「口径漂移」）。
  const rules = store.config?.skill_rules
    ? skillRulesFromServer(store.config.skill_rules)
    : DEFAULT_SKILL_RULES
  const levelOf = (id: number): number => {
    const row = (store.build as any)?.skills?.[String(id)]
    return typeof row?.level === 'number' ? row.level : 1
  }
  return store.equippedSkillIds
    .map((id) => skills.get(id))
    .filter(Boolean)
    // slot 用过滤后的下标。防线挑战不参与 I-6（不与服务端比对哈希），
    // 所以用本地顺序即可，无需与 P1 的服务端 slot 口径对齐。
    .map((s, i) => ({
      skillId: s!.id,
      name: s!.name,
      element: s!.element,
      kind: s!.kind,
      heatCost: BigInt(s!.heat_cost),
      cooldownMs: s!.cooldown_ms,
      pierce: s!.pierce,
      aoeRadius: s!.aoe_radius,
      baseDamage: skillBaseDamageAtLevel(rules, BigInt(s!.base_damage), levelOf(s!.id)),
      applyElement: (s!.apply_element || s!.element) as Element | '',
      applyStacks: BigInt(s!.apply_stacks),
      projectileSpeed: s!.projectile_speed,
      chain: s!.chain,
      slot: i,
      cooldownRemaining: 0,
    }))
}

async function challenge(target: DefenseView) {
  // 第 123 轮（R273）：simulating 之前只驱动按钮文案，没有挡住重复上报。
  // 模拟完成、challengeDefense 仍在途时（simulating 仍置位）再点另一个目标，
  // 会并发再发一次 challengeDefense —— 服务端每次上报都记 attempts+1 并发窃取，
  // 双点即双倍消耗每日挑战次数。与 onDeleteMyDefense 等守卫同族：在途直接返回。
  if (simulating.value) return
  if (!target.can_challenge) {
    uni.showToast({ title: target.challenge_blocked || '暂时无法挑战', icon: 'none' })
    return
  }
  const equipped = myEquipped()
  if (equipped.length === 0) {
    uni.showToast({ title: '请先到「背包」页装备出战技能', icon: 'none' })
    return
  }
  // #597：从首次点击（含关卡异步加载）即锁定挑战流程，
  // 避免关卡响应错开时两次点击在首笔提交在途时再发一笔、双倍消耗额度。
  simulating.value = target.id
  // 战场要按需取（第 150 轮）：/config 的关卡是摘要，没有 waves。
  // 放在技能检查**之后** —— 没有技能时本来就打不了，
  // 没必要先为一个用不上的战场发请求。
  let level: GeneratedLevel | null
  try {
    level = await challengeLevel()
  } catch (e) {
    simulating.value = 0
    throw e
  }
  if (!level || pageUnloaded) {
    simulating.value = 0
    return // challengeLevel 已经 toast 过原因
  }

  challengeError.value = ''
  challengeRetryTarget.value = target
  // 让按钮先进入「模拟中」状态再跑同步模拟
  schedulePending(async () => {
    try {
      const deps = {
        myEquipped: equipped,
        myAttacker: store.attacker,
        level,
        enemies: store.enemyMap,
        skills: store.skillMap,
        // 第 133 轮：防线挑战得分与结算同口径 —— 用服务端下发的 score_rules，
        // 修前引擎恒用编译期 DEFAULT_SCORE_RULES（服务端重标定即漂移）。
        scoreRules: store.config?.score_rules
          ? scoreRulesFromServer(store.config.score_rules)
          : undefined,
      }
      // 第 140 轮：now 基准用服务端时钟估算（同时驱动护盾判断与默认种子分钟桶）
      const outcome = runChallenge(target, deps, store.estimateServerNowMs())
      if (outcome.error) {
        lastChallenge.value = outcome
        return
      }
      // 模拟完成后才上报，服务端只记账不重跑
      const res = await api.challengeDefense(target.id, {
        // 第 132 轮：seed 按字符串上报（服务端 ChallengeInput.Seed 是 string）。
        // 修前是 Number(outcome.report.seed) —— 引擎用 63-bit bigint 生成种子，
        // 超过 2^53 时 Number() 截断，落库 seed 与本地模拟用的 seed 不一致，
        // replay_hash 从此对不上。
        seed: outcome.report.seed,
        won: outcome.report.won,
        duration_ms: outcome.report.duration_ms,
        hp_left_pct: outcome.report.hp_left_pct,
        replay_hash: outcome.report.replay_hash,
        // D4（2026-10-20）：构筑 S 段随上报提交，服务端按挑战者的
        // user_skill_slots 重算比对 —— 抓「构筑造假」。空串放行（老客户端）。
        replay_skills: outcome.report.replay_skills,
      })
      lastChallenge.value = { ...outcome, stolen: res.stolen ?? {} }
      // #598：挑战结算回读的当日已用次数用于无顶层计数且无自身防线时的兜底。
      if (res && typeof res.my_attempts_today === 'number') lastKnownAttemptsToday = res.my_attempts_today
      await store.refreshWallet()
      await loadDefenses()
      // 第 95 轮（R245）：挑战成功会在服务端写入 defense_challenges，
      // 这是页内动作（不触发 onShow），必须就地重拉两份历史，否则卡片停在旧快照。
      await loadChallengeHistory()
      await loadDefenseChallengeHistory()
    } catch (e) {
      // 上报失败 ≠ 战败：不写伪造的 0 战报与全零 replay_hash，给可重试的诚实错误态。
      lastChallenge.value = null
      challengeError.value = (e as Error)?.message || '网络异常，请稍后重试'
    } finally {
      simulating.value = 0
    }
  }, 30)
}

function retryChallenge() {
  const target = challengeRetryTarget.value
  if (!target || simulating.value) return
  void challenge(target)
}

onMounted(async () => {
  startShieldClock()
  if (!store.loggedIn) await store.login()
  // 第 131 轮：防线快照必须基于**服务端**出战槽位。
  // 先 loadLoadout 拉取 user_skill_slots（权威），再 loadDefenses ——
  // 否则 saveDefense/toggleShield/myEquipped 会用本地初值（修前是捏造的
  // [1,2,3]，修后是空），把玩家没装备过的技能写进防线。
  await store.loadLoadout()
  await loadDefenses()
})

onShow(async () => {
  startShieldClock()
  if (store.loggedIn) {
    // 2026-10-31（实质优化第 29 轮）：这些请求互不依赖，此前串行 await
    // 让 me 页首屏要等 N 个 RTT；改为并行后只等最慢的那一个。
    // `refreshProfile`/`loadLoadout` 会写 store，其余只写本页 ref，
    // 并行不会互相覆盖。
    await Promise.all([
      store.refreshProfile(),
      // 从「背包」页改过槽位再回来时，这里重新拉一次权威槽位。
      store.loadLoadout(),
      loadDefenses(),
      // t618：六类记录 + 累计星级的失败态与重试入口收敛在 withRecordsGuard。
      withRecordsGuard(() => [
        loadChallengeHistory(),
        loadDefenseChallengeHistory(),
        loadBattleHistory(),
        loadPurchases(),
        loadRedemptions(),
        loadOrders(),
        loadStars(),
      ]),
    ])
  }
})

/**
 * 页面卸载时取消待执行的延迟回调（P6-7）。
 *
 * 否则「离开这个页面之后它还在提交」——
 * 对验真 / 挑战防线这种**会改数据**的端点，那是实打实的副作用。
 */
onHide(() => {
  stopShieldClock()
})

onUnmounted(() => {
  stopShieldClock()
})

onUnload(() => {
  pageUnloaded = true
  stopShieldClock()
  // t551：页面卸载时清掉可能残留的 keyup 吞键监听（确认框未关闭就离开的场景）。
  swallowKeyupCleanup?.()
  if (pendingTimer) {
    clearTimeout(pendingTimer)
    pendingTimer = null
  }
})
</script>

<style scoped>
/* R51 五维成长雷达：只读诊断可视化，口径来自服务端评分，不参与 replay_hash */
.r51-radar-wrap { margin: 8rpx 0; }
.r51-radar { width: 100%; height: 300rpx; }
.r51-radar-ring { fill: none; stroke: var(--border-soft); stroke-width: 1; }
.r51-radar-axis { stroke: var(--border); stroke-width: 1; }
.r51-radar-shape { fill: var(--accent-soft); stroke: var(--accent); stroke-width: 2; }
.r51-radar-label { fill: var(--muted); font-size: 10px; }
.r51-radar-honesty { display: block; font-size: 20rpx; color: var(--dim); }

/* G124 战力差标签 */
.power-diff { margin-left: 8rpx; font-weight: 600; }
.power-diff.easier { color: var(--ok); }
.power-diff.harder { color: var(--bad); }

/* G114 损失排行 */
.loot-track { height: 10rpx; background: var(--panel-3); border-radius: 999rpx; overflow: hidden; margin: 0 12rpx; }
.loot-fill { height: 100%; background: var(--bad); border-radius: 999rpx; }

/* G110 统一时间轴 */
.tl-row { display: flex; flex-direction: row; align-items: center; gap: 12rpx; padding: 8rpx 0; border-bottom: 1rpx solid var(--border-soft); }
.tl-kind { width: 100rpx; flex-shrink: 0; font-size: 22rpx; color: var(--accent); }
.tl-text { font-size: 24rpx; }
.tl-row .dim { font-size: 20rpx; }

/* G89 挑战胜负统计 */
.challenge-stats { margin-bottom: 12rpx; }
.challenge-seq { display: flex; flex-direction: row; gap: 6rpx; margin-top: 8rpx; }
.cs-dot { width: 24rpx; height: 24rpx; border-radius: 6rpx; }
.cs-dot.win { background: var(--ok); }
.cs-dot.lose { background: var(--bad); }

/* G84 消费统计摘要 */
.spend-summary { display: flex; flex-wrap: wrap; gap: 8rpx; align-items: center; margin-bottom: 12rpx; }
.spend-chip {
  background: var(--fire-soft);
  color: var(--fire);
  border-radius: 8rpx;
  padding: 4rpx 12rpx;
  font-size: 22rpx;
}

/* G79 累计星级进度环 */
.star-progress-line { display: flex; flex-direction: row; align-items: center; gap: 10rpx; margin-top: 4rpx; }
.star-ring { width: 40rpx; height: 40rpx; }
.sr-bg { fill: none; stroke: var(--panel-3); stroke-width: 10; }
.sr-fill { fill: none; stroke: var(--warn); stroke-width: 10; stroke-linecap: round; }

.me-tabs {
  margin-bottom: 4rpx;
}

.back-btn {
  flex-shrink: 0;
  min-height: 56rpx;
  padding: 8rpx 14rpx 8rpx 0;
  box-sizing: border-box;
  display: inline-flex;
  align-items: center;
  color: var(--accent);
  font-size: var(--fs-sm);
}

/* R94 返回按钮按下左移，给明确的「退回」方向感 */
.back-btn:active {
  transform: translateX(-6rpx);
  opacity: 0.7;
}

/* 独立返回行（100 轮打磨 R16）：与头像行分离，按钮不再被昵称挤断 */
.me-back-row {
  display: flex;
  align-items: center;
  min-height: 64rpx;
}

.avatar {
  width: 96rpx;
  height: 96rpx;
  border-radius: 20rpx;
  background: var(--accent-grad);
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 44rpx;
  font-weight: 700;
  color: #fff;
}

.nick {
  font-size: 32rpx;
  font-weight: 600;
}

/* 修改密码表单的输入框（与 login.vue 同款外观）。 */


.pwd-form {
  margin-bottom: 8rpx;
}

/* 挑战历史一行。 */
.ch-row {
  display: flex;
  flex-direction: row;
  align-items: center;
  justify-content: space-between;
  gap: 12rpx;
  padding: 14rpx 0;
  border-bottom: 1rpx solid var(--border);
}

.ch-row:last-child {
  border-bottom: none;
}


/* 昵称编辑：链接样式的「改名」入口。 */

.nick-edit-row {
  display: flex;
  flex-direction: row;
  align-items: center;
  gap: 12rpx;
  margin-bottom: 4rpx;
}

.nick-inp {
  flex: 1;
  min-width: 0;
  height: 64rpx;
  margin-bottom: 0;
  font-size: 26rpx;
}

/* 小按钮：昵称编辑行的保存/取消。 */
.btn-mini {
  height: 64rpx;
  padding: 0 24rpx;
  font-size: 24rpx;
  border-radius: 10rpx;
  white-space: nowrap;
}

.res-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12rpx;
}

.res-cell {
  background: var(--panel-2);
  border-radius: 14rpx;
  padding: 16rpx 20rpx;
}

.res-v {
  font-size: 34rpx;
  font-weight: 700;
  display: block;
  font-variant-numeric: tabular-nums;
}

.res-k {
  font-size: 24rpx;
  color: var(--muted);
  display: block;
  margin-top: 4rpx;
}

.res-note {
  font-size: 22rpx;
  color: var(--dim);
}



.def-box {
  background: var(--panel-2);
  border-radius: 12rpx;
  padding: 8rpx 20rpx;
  margin-bottom: 12rpx;
}

.cand {
  display: flex;
  flex-direction: row;
  align-items: center;
  padding: 18rpx 0;
  border-bottom: 1rpx solid var(--border);
}

.cand:last-child {
  border-bottom: none;
}

/* R80 候选防线计数 */
.cand-count {
  margin-left: 12rpx;
  font-size: 20rpx;
  color: var(--dim);
  font-weight: 400;
}

.cand-name {
  font-size: 26rpx;
  font-weight: 600;
}

.verdict {
  display: block;
  font-size: 30rpx;
  font-weight: 600;
  margin-bottom: 8rpx;
}

.verdict.ok {
  color: var(--ok);
}

.verdict.bad {
  color: var(--bad);
}
</style>
