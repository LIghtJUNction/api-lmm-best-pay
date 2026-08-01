<template>
  <div class="login-page">
    <div class="login-left">
      <div class="login-brand">
        <div class="brand-line">
          <svg class="brand-icon" viewBox="0 0 42 42" aria-hidden="true">
            <path d="M7 4c9-3 23-2 29 4 3 8 2 20-2 28-9 3-22 2-29-2C2 25 2 12 7 4Z" />
            <path d="M12 13c6-2 13-2 18 0M11 21c6 1 13 1 20-1M14 29c4 2 9 2 14-1" />
          </svg>
          <span>FAST 易支付</span>
        </div>
        <p class="story-kicker">MERCHANT CONSOLE</p>
        <h1 class="brand-title">把收款握在<br>自己手里。</h1>
        <p class="brand-desc">你的账户、你的收款码、你的签名私钥。</p>
      </div>

      <div class="login-illustration" aria-hidden="true">
        <div class="illustration-carrier">
          <svg viewBox="0 0 500 360">
            <path d="M58 252c57-5 95-34 116-87 15-37 33-67 70-82" />
            <path d="M444 256c-54-9-89-38-105-91-11-35-29-66-61-82" />
            <path d="M154 276c61 46 131 48 197 5" />
            <path d="M198 72c32-10 80-9 109 4 13 44 12 122-4 164-32 11-72 10-103-3-12-48-13-119-2-165Z" />
            <path d="m220 157 22 21 44-56" />
            <circle cx="167" cy="190" r="9" /><circle cx="337" cy="189" r="9" />
          </svg>
        </div>
      </div>
    </div>

    <div class="login-right">
      <div class="login-form-wrapper">
        <p class="form-kicker">欢迎回来</p>
        <h2 class="login-title">登录商户中心</h2>
        <p class="login-subtitle">管理店铺、通道、收款码和开发密钥。</p>
        
        <el-form
          ref="formRef"
          :model="formData"
          :rules="rules"
          class="login-form"
          @submit.prevent="handleLogin"
        >
          <el-form-item prop="username">
            <el-input
              v-model="formData.username"
              size="large"
              placeholder="请输入登录账号"
              :prefix-icon="User"
            />
          </el-form-item>
          <el-form-item prop="password">
            <el-input
              v-model="formData.password"
              type="password"
              size="large"
              placeholder="请输入登录密码"
              :prefix-icon="Lock"
              show-password
              @keyup.enter="handleLogin"
            />
          </el-form-item>
          <el-form-item>
            <el-button
              type="primary"
              size="large"
              :loading="loading"
              @click="handleLogin"
            >
              登录
            </el-button>
          </el-form-item>
        </el-form>
        
        <div class="login-footer">
          <p>还没有账号？请联系管理员开通</p>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
/**
 * Fast 易支付 - 商户登录页面
 */
import { reactive, ref } from 'vue'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { User, Lock } from '@element-plus/icons-vue'
import { login } from '@/api'

const router = useRouter()
const formRef = ref()

const formData = reactive({
  username: '',
  password: ''
})

const rules = {
  username: [{ required: true, message: '请输入登录账号', trigger: 'blur' }],
  password: [{ required: true, message: '请输入登录密码', trigger: 'blur' }]
}

const loading = ref(false)

const handleLogin = async () => {
  if (!formRef.value) return
  
  await formRef.value.validate(async (valid) => {
    if (!valid) return
    
    loading.value = true
    try {
      const res = await login(formData)
      localStorage.setItem('merchant_token', res.data.token)
      localStorage.setItem('merchant_info', JSON.stringify(res.data))
      ElMessage.success('登录成功')
      router.push('/console/dashboard')
    } catch (error) {
      console.error('登录失败:', error)
    } finally {
      loading.value = false
    }
  })
}
</script>

<style scoped>
.login-page {
  display: grid;
  grid-template-columns: minmax(0, 1.15fr) minmax(420px, 0.85fr);
  min-height: 100svh;
  background: #faf9f5;
  color: #141413;
}

.login-left {
  position: relative;
  display: flex;
  min-height: 100svh;
  padding: clamp(32px, 5vw, 72px);
  overflow: hidden;
  align-items: flex-start;
  justify-content: space-between;
  flex-direction: column;
  background: #bcd1ca;
  color: #141413;
}

.login-brand { position: relative; z-index: 2; text-align: left; }
.brand-line { display: flex; align-items: center; gap: 12px; font-size: 18px; font-weight: 800; letter-spacing: -0.03em; }
.brand-icon { width: 42px; fill: #d97757; stroke: #141413; stroke-width: 2.4; stroke-linecap: round; stroke-linejoin: round; }
.brand-icon path + path { fill: none; stroke: #faf9f5; stroke-width: 2; }
.story-kicker, .form-kicker { margin: clamp(54px, 9vh, 100px) 0 16px; font-size: 11px; font-weight: 800; letter-spacing: 0.16em; }
.brand-title { margin: 0; font-size: clamp(48px, 6vw, 84px); font-weight: 620; letter-spacing: -0.055em; line-height: 0.98; }
.brand-desc { margin: 22px 0 0; color: rgba(20, 20, 19, 0.66); font-size: 17px; }

.login-illustration { position: absolute; right: clamp(-120px, -5vw, -40px); bottom: clamp(-90px, -4vw, -20px); width: min(62%, 600px); aspect-ratio: 1.2; }
.illustration-carrier { width: 100%; height: 100%; border: 2px solid #141413; border-radius: 47% 53% 62% 38% / 46% 38% 62% 54%; background: #faf9f5; transform: rotate(5deg); }
.illustration-carrier svg { width: 100%; height: 100%; fill: none; stroke: #141413; stroke-width: 8; stroke-linecap: round; stroke-linejoin: round; transform: rotate(-5deg); }
.illustration-carrier circle { fill: #141413; }

.login-right { display: grid; width: auto; padding: clamp(36px, 7vw, 96px); place-items: center; background: #faf9f5; }
.login-form-wrapper { width: min(100%, 390px); max-width: none; margin: 0; }
.form-kicker { margin: 0 0 14px; color: #d97757; }
.login-title { margin: 0 0 10px; color: #141413; font-size: clamp(32px, 4vw, 46px); font-weight: 680; letter-spacing: -0.045em; }
.login-subtitle { margin: 0 0 34px; color: rgba(20, 20, 19, 0.58); line-height: 1.6; }
.login-form :deep(.el-input__wrapper) { min-height: 52px; border: 1.5px solid rgba(20, 20, 19, 0.22); border-radius: 14px 11px 16px 12px; background: #fff; box-shadow: none; }
.login-form :deep(.el-input__wrapper.is-focus) { border-color: #141413; box-shadow: 0 0 0 3px rgba(188, 209, 202, 0.7); }
.login-form :deep(.el-button--primary) { width: 100%; min-height: 52px; border: 1.5px solid #141413; border-radius: 14px 17px 12px 16px; background: #141413; color: #faf9f5; font-size: 16px; font-weight: 720; transition: transform 100ms ease-out; }
.login-form :deep(.el-button--primary:active) { transform: scale(0.975); }
.login-footer { margin-top: 20px; color: rgba(20, 20, 19, 0.48); font-size: 12px; text-align: left; }

@media (max-width: 860px) {
  .login-page { grid-template-columns: 1fr; }
  .login-left { min-height: 44svh; padding-bottom: 170px; }
  .story-kicker { margin-top: 44px; }
  .brand-title { font-size: clamp(44px, 12vw, 70px); }
  .login-illustration { width: 58%; }
  .login-right { min-height: 56svh; }
}

@media (prefers-reduced-motion: reduce) {
  .login-form :deep(.el-button--primary) { transition: none; }
  .login-form :deep(.el-button--primary:active) { transform: none; }
}
</style>
