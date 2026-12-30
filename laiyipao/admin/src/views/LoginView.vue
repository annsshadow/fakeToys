<script setup lang="ts">
/**
 * 管理员登录。
 *
 * 刻意做得极简：只有一个表单。
 * 管理后台是内部工具，登录页不需要展示任何游戏内容 ——
 * 多一个能渲染的模块，就多一处可能泄漏信息的地方。
 */
import { ref, onMounted } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { adminLogin } from '@/api'
import { setToken, confirmTokenValid, invalidateTokenVerification } from '@/api/client'

const route = useRoute()
const router = useRouter()
const username = ref('')
const password = ref('')
const loading = ref(false)
const errMsg = ref('')

/**
 * 守卫 `toLogin(to)` 把目标路径写进 `?redirect=`。登录成功后应跳回那里。
 *
 * ⚠️ 第 155 轮起消费它。但 `redirect` 是**用户可改**的 query 参数，
 * 若不限制，`/admin/login?redirect=https://evil.com` 就成了开放重定向。
 * 判据：必须**以 `/admin` 开头**（后台路由都在这个前缀下），
 * 或精确匹配壳外文档站 `/wiki`（可带 query 深链，如 `?tab=enemies&focus=...`）。
 * 其余（外部 URL、协议相对 `//evil.com`、`/wiki.evil.com` 这类前缀伪装）一律落到看板。
 * 这是「同源约束 + 一个显式壳外例外」，不是开放白名单。
 *
 * ⚠️ R9-WIKI：`/wiki` 此前被误归为「壳外不合法」，
 * 但侧栏 wiki-link 指的就是它，守卫对无令牌 `/wiki` 会写 `redirect=/wiki`；
 * 登录成功后旧逻辑落在 dashboard，运营永远点不开文档站。
 * 用 `pathname === '/wiki'` 而非 `startsWith('/wiki')` 放行，
 * 保证 `/wiki.evil.com` 仍被拒（开放重定向防护不回退）。
 */
function redirectTarget(): string {
  const r = route.query.redirect
  if (typeof r === 'string') {
    if (r.startsWith('/admin')) return r
    // 仅放行 /wiki 本身及其 query/fragment，不允许 /wiki.xxx 前缀伪装
    if (/^\/wiki(?:[?#]|$)/.test(r)) return r
  }
  return '/admin/dashboard'
}

async function submit() {
  if (!username.value.trim() || !password.value) {
    errMsg.value = '请填写用户名与密码'
    return
  }
  loading.value = true
  errMsg.value = ''
  try {
    const res = await adminLogin(username.value.trim(), password.value)
    setToken(res.access_token)
    // 登进来自成一次「重新验真」：把上一次会话留下的验真缓存作废，
    // 否则换号登录后会直接拿到上一个账号的「已验过」结论。
    invalidateTokenVerification()
    // 顺手把新令牌验一次，失败就停在登录页而不是进壳后才报错。
    if (await confirmTokenValid()) {
      ElMessage.success(`欢迎回来，${res.admin.username}`)
      router.replace(redirectTarget())
    } else {
      // 凭据已通过，但 /admin/me 没验过（500/断网，或令牌刚被吊销）。
      // 不加这句的话页面**什么都不发生**：按钮退出 loading，运营不知道是成功了还是失败了。
      errMsg.value = '登录成功，但会话校验失败，请重试'
    }
  } catch (e) {
    errMsg.value = (e as Error).message
  } finally {
    loading.value = false
  }
}

onMounted(async () => {
  // 已有令牌就直接验一次，验过就跳过登录页。
  // 与路由守卫同一个判据（confirmTokenValid）—— 之前这里各自写一份，
  // 而守卫那份只看「有没有字符串」，于是两种入口行为不一致。
  if (!(await confirmTokenValid())) return
  router.replace(redirectTarget())
})
</script>

<template>
  <div class="pct-login">
    <section class="pct-login__card" aria-labelledby="pct-login-title">
      <div class="pct-login__brand">
        <div class="pct-login__mark" aria-hidden="true">炮</div>
        <div>
          <div class="pct-login__name">laiyipao-admin</div>
          <div class="pct-login__sub">管理后台</div>
        </div>
      </div>
      <div class="pct-login__head">
        <h1 id="pct-login-title" class="pct-login__title">管理员登录</h1>
        <p class="pct-login__desc">使用管理员凭据进入管理后台</p>
      </div>

      <el-form label-position="top" @submit.prevent="submit">
        <el-form-item label="用户名">
          <el-input v-model="username" placeholder="admin" autocomplete="username" />
        </el-form-item>
        <el-form-item label="密码">
          <el-input
            v-model="password"
            type="password"
            placeholder="至少 10 位"
            autocomplete="current-password"
            show-password
            @keyup.enter="submit"
          />
        </el-form-item>

        <el-alert
          v-if="errMsg"
          type="error"
          :closable="false"
          show-icon
          :title="errMsg" class="mb-2"
        />

        <el-button type="primary" class="pct-login__submit" :loading="loading" @click="submit">
          登录
        </el-button>
      </el-form>

      <p class="hint">
        默认账号 <code>admin</code>。密码由环境变量
        <code>BOOTSTRAP_ADMIN_PASS</code> 决定，<strong>少于 10 位会被拒绝引导</strong>。
      </p>
      <p class="ai-login-note" role="note">AI 提示：登录后可在各业务页查看「规则引擎」基于真实数据给出的运营洞察；本页不收集任何玩家数据。</p>
    </section>
  </div>
</template>

<style scoped>
/* s1 §5.1：统一 PC 登录骨架（无独立橙色卡，令牌唯一真源） */
.pct-login {
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 100vh;
  padding: var(--pct-space-6) var(--pct-space-4);
}
.pct-login__card {
  width: min(420px, 100%);
  padding: var(--pct-space-8);
  border: 1px solid var(--pct-border-hairline);
  border-radius: var(--pct-radius-lg);
  background: var(--pct-surface-solid);
  box-shadow: var(--pct-shadow-1);
}
.pct-login__brand {
  display: flex;
  align-items: center;
  gap: var(--pct-space-3);
  margin-bottom: var(--pct-space-5);
}
.pct-login__mark {
  display: grid;
  place-items: center;
  width: 40px;
  height: 40px;
  border-radius: var(--pct-radius-md);
  background: var(--pct-accent-fill);
  color: var(--pct-on-accent);
  font-weight: 700;
  font-size: var(--pct-fs-md);
}
.pct-login__name {
  font-size: var(--pct-fs-lg);
  font-weight: 600;
  color: var(--pct-text-primary);
}
.pct-login__sub {
  font-size: var(--pct-fs-xs);
  color: var(--pct-text-secondary);
}
.pct-login__head {
  margin-bottom: var(--pct-space-4);
}
.pct-login__title {
  margin: 0;
  font-size: var(--pct-fs-lg);
  font-weight: 600;
  color: var(--pct-text-primary);
}
.pct-login__desc {
  margin: var(--pct-space-1) 0 0;
  font-size: var(--pct-fs-sm);
  color: var(--pct-text-secondary);
}
.pct-login__submit {
  width: 100%;
  min-height: var(--pct-control-lg);
}
.hint {
  margin: var(--pct-space-4) 0 0;
  font-size: var(--pct-fs-xs);
  color: var(--pct-text-tertiary);
  line-height: 1.6;
}
.ai-login-note {
  margin: var(--pct-space-3) 0 0;
  font-size: var(--pct-fs-xs);
  color: var(--pct-text-secondary);
  line-height: 1.6;
}
code {
  font-family: var(--pct-font-mono);
  background: var(--pct-bg-subtle);
  padding: 1px 4px;
  border-radius: var(--pct-radius-xs);
}
</style>
