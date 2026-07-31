<template>
  <div class="config-page">
    <!-- 页面标题 -->
    <div class="page-header">
      <h1 class="page-title">开发配置</h1>
      <p class="page-desc">管理您的 API 密钥和回调配置</p>
    </div>

    <el-row :gutter="16">
      <!-- 商户信息 -->
      <el-col :span="12">
        <div class="dev-card">
          <div class="card-header">
            <span class="card-title">
              <el-icon class="card-icon"><User /></el-icon>
              商户信息
            </span>
          </div>
          <div class="card-body">
            <div class="info-list">
              <div class="info-item">
                <span class="info-label">商户编号</span>
                <span class="info-value copyable">
                  {{ merchantInfo.merchantNo }}
                  <el-icon class="copy-btn" @click="copyText(merchantInfo.merchantNo)"><CopyDocument /></el-icon>
                </span>
              </div>
              <div class="info-item">
                <span class="info-label">商户名称</span>
                <span class="info-value">{{ merchantInfo.merchantName }}</span>
              </div>
              <div class="info-item">
                <span class="info-label">联系人</span>
                <span class="info-value">{{ merchantInfo.contactName || '-' }}</span>
              </div>
              <div class="info-item">
                <span class="info-label">联系电话</span>
                <span class="info-value">{{ merchantInfo.contactPhone || '-' }}</span>
              </div>
            </div>
          </div>
        </div>
      </el-col>

      <!-- Ed25519 API 密钥 -->
      <el-col :span="12">
        <div class="dev-card">
          <div class="card-header">
            <span class="card-title">
              <el-icon class="card-icon"><Key /></el-icon>
              Ed25519 API 密钥
            </span>
            <el-button type="danger" link @click="handleResetKey">
              <el-icon><Refresh /></el-icon>
              轮换密钥
            </el-button>
          </div>
          <div class="card-body">
            <div class="key-item">
              <div class="key-label">API Key</div>
              <div class="api-key-display">
                <span class="key-text">{{ merchantInfo.apiKey }}</span>
                <div class="key-actions">
                  <el-button type="primary" link size="small" @click="copyText(merchantInfo.apiKey)">
                    <el-icon><CopyDocument /></el-icon>
                  </el-button>
                </div>
              </div>
            </div>
            <div class="key-item" style="margin-top: 16px;">
              <div class="key-label">
                API 公钥
              </div>
              <div class="api-key-display">
                <span class="key-text">{{ merchantInfo.apiPublicKey || '尚未配置，请轮换密钥' }}</span>
                <div class="key-actions">
                  <el-button type="primary" link size="small" :disabled="!merchantInfo.apiPublicKey" @click="copyText(merchantInfo.apiPublicKey)">
                    <el-icon><CopyDocument /></el-icon>
                  </el-button>
                </div>
              </div>
            </div>
            <el-alert type="warning" :closable="false" style="margin-top: 16px;">
              <template #title>
                私钥只在创建或轮换时显示一次，平台仅保存公钥，请立即备份私钥
              </template>
            </el-alert>
          </div>
        </div>
      </el-col>
    </el-row>

    <!-- 回调配置 -->
    <div class="dev-card">
      <div class="card-header">
        <span class="card-title">
          <el-icon class="card-icon"><Link /></el-icon>
          回调配置
        </span>
      </div>
      <div class="card-body">
        <el-form :model="configForm" label-width="120px" style="max-width: 600px;">
          <el-form-item label="回调通知地址">
            <el-input v-model="configForm.notifyUrl" placeholder="支付成功后的回调通知地址（POST 请求）" />
            <div class="form-tip">支付成功后，系统会向此地址发送 POST 请求通知</div>
          </el-form-item>
          <el-form-item label="支付跳转地址">
            <el-input v-model="configForm.returnUrl" placeholder="支付成功后的页面跳转地址" />
            <div class="form-tip">用户支付成功后，页面会自动跳转到此地址</div>
          </el-form-item>
          <el-form-item>
            <el-button type="primary" :loading="saving" @click="handleSaveConfig">保存配置</el-button>
          </el-form-item>
        </el-form>
      </div>
    </div>

    <!-- 签名说明 -->
    <div class="dev-card">
      <div class="card-header">
        <span class="card-title">
          <el-icon class="card-icon"><Document /></el-icon>
          签名说明
        </span>
        <el-button type="primary" link @click="$router.push('/console/docs')">
          查看完整文档
          <el-icon><ArrowRight /></el-icon>
        </el-button>
      </div>
      <div class="card-body">
        <div class="sign-steps">
          <div class="sign-step">
            <div class="step-num">1</div>
            <div class="step-content">
              <h4>参数排序</h4>
              <p>将所有非空参数（不含sign）按参数名ASCII码从小到大排序</p>
            </div>
          </div>
          <div class="sign-step">
            <div class="step-num">2</div>
            <div class="step-content">
              <h4>拼接字符串</h4>
              <p>使用 key=value&key=value 格式拼接</p>
            </div>
          </div>
          <div class="sign-step">
            <div class="step-num">3</div>
            <div class="step-content">
              <h4>私钥签名</h4>
              <p>使用 Ed25519 私钥对 UTF-8 原文签名</p>
            </div>
          </div>
          <div class="sign-step">
            <div class="step-num">4</div>
            <div class="step-content">
              <h4>Base64 编码</h4>
              <p>将 64 字节签名编码为标准 Base64</p>
            </div>
          </div>
        </div>

        <div class="code-example">
          <div class="code-header">
            <span>签名示例（API接口支付）</span>
            <el-button type="primary" link size="small" @click="copyCode">
              <el-icon><CopyDocument /></el-icon>
              复制
            </el-button>
          </div>
          <pre class="code-block">// 请求参数（参数名使用驼峰命名）
params = {
  merchantNo: "{{ merchantInfo.merchantNo || 'M12345678' }}",
  outTradeNo: "ORDER202512050001",
  shopNo: "S12345678",
  amount: "10.00",
  subject: "测试商品",
  payType: "wxpay",
  timestamp: "1733400000"
}

// 1. 忽略空值和 sign，按参数名排序后拼接
canonical = "amount=10.00&merchantNo={{ merchantInfo.merchantNo || 'M12345678' }}&outTradeNo=ORDER202512050001&payType=wxpay&shopNo=S12345678&subject=测试商品&timestamp=1733400000"

// 2. 私钥为轮换时仅显示一次的 Base64 32 字节 Ed25519 seed
privateKey = Base64.decode("YOUR_ED25519_PRIVATE_KEY")

// 3. 对 canonical 的 UTF-8 字节签名，再用标准 Base64 编码
sign = Base64.encode(Ed25519.sign(UTF8(canonical), privateKey))

// 最终请求时带上 sign 参数</pre>
        </div>
      </div>
    </div>

    <el-dialog v-model="privateKeyVisible" title="请立即保存 Ed25519 私钥" width="640px" :close-on-click-modal="false" @closed="clearIssuedPrivateKey">
      <el-alert type="warning" :closable="false" title="该私钥只显示一次；关闭后平台无法找回，请存入密码管理器或密钥管理系统。" />
      <div class="private-key-box">{{ issuedPrivateKey }}</div>
      <template #footer>
        <el-button type="primary" @click="copyText(issuedPrivateKey)">复制私钥</el-button>
        <el-button @click="privateKeyVisible = false">我已保存</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
/**
 * Fast 易支付 - 开发配置
 */
import { ref, reactive, onMounted } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { getMerchantInfo, updateCallbackConfig, resetApiKey } from '@/api'

const merchantInfo = ref({})
const saving = ref(false)
const privateKeyVisible = ref(false)
const issuedPrivateKey = ref('')

const configForm = reactive({
  notifyUrl: '',
  returnUrl: ''
})

const loadMerchantInfo = async () => {
  try {
    const res = await getMerchantInfo()
    merchantInfo.value = res.data || {}
    configForm.notifyUrl = merchantInfo.value.notifyUrl || ''
    configForm.returnUrl = merchantInfo.value.returnUrl || ''
    localStorage.setItem('merchant_info', JSON.stringify(res.data))
  } catch (error) {
    console.error('加载商户信息失败:', error)
  }
}

const copyText = (text) => {
  if (!text) return
  navigator.clipboard.writeText(text).then(() => {
    ElMessage.success('复制成功')
  }).catch(() => {
    ElMessage.error('复制失败')
  })
}

const copyCode = () => {
  const code = document.querySelector('.code-block').textContent
  navigator.clipboard.writeText(code).then(() => {
    ElMessage.success('复制成功')
  }).catch(() => {
    ElMessage.error('复制失败')
  })
}

const clearIssuedPrivateKey = () => {
  issuedPrivateKey.value = ''
}

const handleResetKey = () => {
  ElMessageBox.confirm(
    '重置后原密钥将立即失效，请确保您已做好准备',
    '确定要重置 API 密钥吗？',
    { type: 'warning' }
  ).then(async () => {
    const res = await resetApiKey()
    issuedPrivateKey.value = res.data?.apiPrivateKey || ''
    const safeMerchantInfo = { ...(res.data || {}) }
    delete safeMerchantInfo.apiPrivateKey
    merchantInfo.value = safeMerchantInfo
    localStorage.setItem('merchant_info', JSON.stringify(safeMerchantInfo))
    privateKeyVisible.value = Boolean(issuedPrivateKey.value)
    ElMessage.success('密钥已轮换，请立即保存新私钥')
  }).catch(() => {})
}

const handleSaveConfig = async () => {
  saving.value = true
  try {
    await updateCallbackConfig(configForm)
    ElMessage.success('保存成功')
  } catch (error) {
    console.error('保存失败:', error)
  }
  saving.value = false
}

onMounted(() => {
  loadMerchantInfo()
})
</script>

<style scoped>
.config-page {
  padding: 0;
}

.key-item {
  .key-label {
    font-size: 13px;
    color: #666;
    margin-bottom: 8px;
    display: flex;
    align-items: center;
    gap: 8px;
  }
}

.form-tip {
  margin-top: 4px;
  font-size: 12px;
  color: #909399;
}

.sign-steps {
  display: flex;
  gap: 24px;
  margin-bottom: 24px;
}

.sign-step {
  flex: 1;
  display: flex;
  gap: 12px;
  padding: 16px;
  background: #f8f9fa;
  border-radius: 8px;

  .step-num {
    width: 28px;
    height: 28px;
    background: #1677ff;
    color: #fff;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 14px;
    font-weight: 600;
    flex-shrink: 0;
  }

  .step-content {
    h4 {
      font-size: 14px;
      font-weight: 600;
      color: #333;
      margin-bottom: 4px;
    }

    p {
      font-size: 12px;
      color: #666;
    }
  }
}

.code-example {
  background: #1e1e1e;
  border-radius: 8px;
  overflow: hidden;

  .code-header {
    padding: 12px 16px;
    background: #2d2d2d;
    display: flex;
    justify-content: space-between;
    align-items: center;
    color: #ccc;
    font-size: 13px;
  }

  .code-block {
    padding: 16px;
    margin: 0;
    color: #d4d4d4;
    font-family: 'Monaco', 'Menlo', 'Consolas', monospace;
    font-size: 13px;
    line-height: 1.6;
    overflow-x: auto;
  }
}

.private-key-box {
  margin-top: 16px;
  padding: 16px;
  border-radius: 10px;
  background: #f5f5f7;
  font-family: 'SFMono-Regular', Consolas, monospace;
  line-height: 1.6;
  overflow-wrap: anywhere;
}
</style>
