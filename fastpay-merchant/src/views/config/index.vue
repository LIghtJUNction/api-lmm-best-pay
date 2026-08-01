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
              Ed25519 签名密钥
            </span>
            <el-button
              type="primary"
              link
              :loading="savingPublicKey"
              :disabled="Boolean(generatedPrivateKey) && !privateKeyConfirmed"
              @click="handleSavePublicKey"
            >
              保存公钥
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
            <div class="local-key-actions">
              <div>
                <strong>在此设备生成</strong>
                <p>使用浏览器 Web Crypto；生成过程不会请求服务器。</p>
              </div>
              <el-button type="primary" plain :loading="generatingKey" @click="handleGenerateKeyPair">
                {{ publicKey ? '生成新密钥对' : '生成密钥对' }}
              </el-button>
            </div>
            <div class="key-item" style="margin-top: 16px;">
              <div class="key-label">商户公钥（标准 Base64，原始 32 字节）</div>
              <div class="api-key-display">
                <el-input
                  v-model="publicKey"
                  class="public-key-input"
                  type="textarea"
                  :autosize="{ minRows: 2, maxRows: 4 }"
                  placeholder="在本地生成密钥对后，仅粘贴 Ed25519 公钥"
                />
                <div class="key-actions">
                  <el-button type="primary" link size="small" :disabled="!publicKey" @click="copyText(publicKey)">
                    <el-icon><CopyDocument /></el-icon>
                  </el-button>
                </div>
              </div>
            </div>
            <div v-if="generatedPrivateKey" class="private-key-vault" role="status">
              <div class="vault-heading">
                <span>仅在本页内存中显示的私钥</span>
                <span class="local-only-badge">未上传</span>
              </div>
              <p>现在复制或下载并存入密码管理器。离开页面或保存公钥后，FastPay 无法帮你找回。</p>
              <div class="private-key-value">{{ generatedPrivateKey }}</div>
              <div class="vault-actions">
                <el-button type="primary" @click="copyPrivateKey">复制私钥</el-button>
                <el-button @click="downloadPrivateKey">下载备份</el-button>
              </div>
              <el-checkbox v-model="privateKeyConfirmed">
                我已安全保存私钥，允许将对应公钥提交到 FastPay
              </el-checkbox>
            </div>
            <el-alert type="success" :closable="false" class="key-safety-alert">
              <template #title>
                网络请求只包含公钥；私钥不会写入浏览器存储、日志或 FastPay 数据库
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

// 2. 私钥由您在本地生成并保管，绝不上传到 FastPay
privateKey = Base64.decode("YOUR_ED25519_PRIVATE_KEY")

// 3. 对 canonical 的 UTF-8 字节签名，再用标准 Base64 编码
sign = Base64.encode(Ed25519.sign(UTF8(canonical), privateKey))

// 最终请求时带上 sign 参数</pre>
        </div>
      </div>
    </div>

  </div>
</template>

<script setup>
/**
 * Fast 易支付 - 开发配置
 */
import { ref, reactive, onMounted } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { getMerchantInfo, updateCallbackConfig, updatePublicKey } from '@/api'
import { buildPublicKeyPayload, generateEd25519KeyPair } from '@/utils/ed25519'

const merchantInfo = ref({})
const saving = ref(false)
const savingPublicKey = ref(false)
const generatingKey = ref(false)
const publicKey = ref('')
const generatedPrivateKey = ref('')
const privateKeyConfirmed = ref(false)

const configForm = reactive({
  notifyUrl: '',
  returnUrl: ''
})

const loadMerchantInfo = async () => {
  try {
    const res = await getMerchantInfo()
    merchantInfo.value = res.data || {}
    publicKey.value = merchantInfo.value.apiPublicKey || ''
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

const handleGenerateKeyPair = async () => {
  if (publicKey.value) {
    try {
      await ElMessageBox.confirm(
        '新公钥会先填入表单，但在你保存私钥并点击“保存公钥”前不会生效。继续生成吗？',
        '生成新的 Ed25519 密钥对',
        { confirmButtonText: '继续生成', cancelButtonText: '取消', type: 'warning' }
      )
    } catch {
      return
    }
  }

  generatingKey.value = true
  try {
    const keyPair = await generateEd25519KeyPair()
    generatedPrivateKey.value = keyPair.privateKey
    publicKey.value = keyPair.publicKey
    privateKeyConfirmed.value = false
    ElMessage.success('密钥对已在当前设备生成，公钥已填入')
  } catch (error) {
    ElMessage.error(error.message || '生成密钥失败')
  } finally {
    generatingKey.value = false
  }
}

const copyPrivateKey = async () => {
  try {
    await navigator.clipboard.writeText(generatedPrivateKey.value)
    privateKeyConfirmed.value = true
    ElMessage.success('私钥已复制，请立即存入安全位置')
  } catch {
    ElMessage.error('复制失败，请使用下载备份')
  }
}

const downloadPrivateKey = () => {
  const merchantNo = merchantInfo.value.merchantNo || 'merchant'
  const content = [
    '# FastPay Ed25519 merchant signing key',
    '# Keep this file private. Never upload it to FastPay.',
    `merchantNo=${merchantNo}`,
    `privateKey=${generatedPrivateKey.value}`,
    `publicKey=${publicKey.value}`,
    ''
  ].join('\n')
  const url = URL.createObjectURL(new Blob([content], { type: 'text/plain;charset=utf-8' }))
  const link = document.createElement('a')
  link.href = url
  link.download = `fastpay-${merchantNo}-ed25519.txt`
  link.click()
  URL.revokeObjectURL(url)
  privateKeyConfirmed.value = true
  ElMessage.success('密钥备份已下载，请妥善保管')
}

const handleSavePublicKey = async () => {
  const value = publicKey.value.trim()
  if (!value) {
    ElMessage.warning('请输入 Ed25519 公钥')
    return
  }

  savingPublicKey.value = true
  try {
    if (generatedPrivateKey.value && !privateKeyConfirmed.value) {
      ElMessage.warning('请先复制或下载私钥，并确认已经安全保存')
      return
    }
    const res = await updatePublicKey(buildPublicKeyPayload(value))
    merchantInfo.value = res.data || {}
    publicKey.value = merchantInfo.value.apiPublicKey || ''
    generatedPrivateKey.value = ''
    privateKeyConfirmed.value = false
    localStorage.setItem('merchant_info', JSON.stringify(merchantInfo.value))
    ElMessage.success('公钥已保存')
  } catch (error) {
    console.error('保存公钥失败:', error)
  } finally {
    savingPublicKey.value = false
  }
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

.public-key-input {
  flex: 1;
}

.local-key-actions {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  margin-top: 18px;
  padding: 16px;
  border: 1.5px solid #141413;
  border-radius: 18px 14px 20px 13px;
  background: #bcd1ca;

  strong {
    display: block;
    margin-bottom: 4px;
    font-size: 14px;
  }

  p {
    color: rgba(20, 20, 19, 0.66);
    font-size: 12px;
    line-height: 1.5;
  }
}

.private-key-vault {
  margin-top: 16px;
  padding: 18px;
  border: 2px solid #141413;
  border-radius: 15px 21px 14px 19px;
  background: #e3dacc;

  > p {
    margin: 8px 0 12px;
    color: rgba(20, 20, 19, 0.7);
    font-size: 12px;
    line-height: 1.55;
  }
}

.vault-heading,
.vault-actions {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.vault-heading {
  font-weight: 750;
}

.local-only-badge {
  padding: 3px 8px;
  border: 1px solid #141413;
  border-radius: 999px;
  background: #faf9f5;
  font-size: 11px;
}

.private-key-value {
  margin-bottom: 12px;
  padding: 12px;
  overflow-wrap: anywhere;
  border: 1px solid rgba(20, 20, 19, 0.24);
  border-radius: 10px;
  background: #faf9f5;
  font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  font-size: 12px;
  line-height: 1.5;
}

.vault-actions {
  justify-content: flex-start;
  margin-bottom: 12px;
}

.key-safety-alert {
  margin-top: 16px;
}

@media (max-width: 768px) {
  .local-key-actions {
    align-items: stretch;
    flex-direction: column;
  }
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
    background: #141413;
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

</style>
