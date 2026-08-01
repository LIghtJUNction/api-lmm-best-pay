<template>
  <div class="login-page">
    <section class="admin-art" aria-label="管理后台介绍">
      <p>OPERATIONS CONSOLE</p>
      <h1>看清每一笔<br>正在发生的收款。</h1>
      <div class="admin-art-carrier" aria-hidden="true">
        <svg viewBox="0 0 520 360">
          <path d="M59 262c58-5 94-32 117-83 20-43 44-75 83-92" />
          <path d="M459 265c-56-8-93-36-111-87-16-45-39-76-77-92" />
          <path d="M146 284c68 39 142 40 216 3" />
          <path d="M196 72c35-13 91-11 126 4 13 44 12 128-5 171-36 12-81 11-117-4-11-53-13-126-4-171Z" />
          <path d="M224 121h68M224 154h44M224 187h77" />
          <circle cx="181" cy="197" r="9" /><circle cx="343" cy="195" r="9" />
        </svg>
      </div>
    </section>
    <div class="login-card">
      <div class="login-header">
        <div class="logo">
          <svg viewBox="0 0 42 42" width="64" height="64" aria-hidden="true">
            <path d="M7 4c9-3 23-2 29 4 3 8 2 20-2 28-9 3-22 2-29-2C2 25 2 12 7 4Z" />
            <path d="M12 13c6-2 13-2 18 0M11 21c6 1 13 1 20-1M14 29c4 2 9 2 14-1" />
          </svg>
        </div>
        <h1 class="title">FAST 易支付</h1>
        <p class="subtitle">登录管理后台</p>
      </div>
      
      <el-form
        ref="formRef"
        :model="formState"
        :rules="rules"
        class="login-form"
        @submit.prevent="handleLogin"
      >
        <el-form-item prop="username">
          <el-input
            v-model="formState.username"
            size="large"
            placeholder="请输入用户名"
            :prefix-icon="User"
          />
        </el-form-item>
        <el-form-item prop="password">
          <el-input
            v-model="formState.password"
            type="password"
            size="large"
            placeholder="请输入密码"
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
      
    </div>
  </div>
</template>

<script setup>
/**
 * Fast 易支付 - 管理后台登录页面
 */
import { reactive, ref } from 'vue'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { User, Lock } from '@element-plus/icons-vue'
import { login } from '@/api'

const router = useRouter()
const formRef = ref()

// 表单数据
const formState = reactive({
  username: '',
  password: ''
})

// 表单校验规则
const rules = {
  username: [{ required: true, message: '请输入用户名', trigger: 'blur' }],
  password: [{ required: true, message: '请输入密码', trigger: 'blur' }]
}

// 加载状态
const loading = ref(false)

// 登录处理
const handleLogin = async () => {
  if (!formRef.value) return
  
  await formRef.value.validate(async (valid) => {
    if (!valid) return
    
    loading.value = true
    try {
      const res = await login(formState)
      // 保存 Token 和用户信息
      localStorage.setItem('admin_token', res.data.token)
      localStorage.setItem('admin_user', JSON.stringify(res.data))
      ElMessage.success('登录成功')
      router.push('/dashboard')
    } catch (error) {
      console.error('登录失败:', error)
    } finally {
      loading.value = false
    }
  })
}
</script>
