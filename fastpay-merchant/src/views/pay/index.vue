<template>
  <div class="pay-page">
    <div class="editorial-field" aria-hidden="true">
      <div class="editorial-carrier">
        <svg class="editorial-mark" viewBox="0 0 280 210" fill="none">
          <path d="M41 146c28-10 51-27 66-49 13-19 16-42 4-59" />
          <path d="M239 146c-28-10-51-27-66-49-13-19-16-42-4-59" />
          <path d="M87 152c16 11 34 17 53 17s37-6 53-17" />
          <path d="M140 50v82" />
          <circle cx="140" cy="46" r="19" />
          <circle cx="140" cy="135" r="10" fill="currentColor" />
        </svg>
      </div>
    </div>

    <main class="pay-shell" aria-live="polite">
      <section v-if="loading" class="state-card loading-container" aria-busy="true">
        <div class="loading-spinner" aria-hidden="true"></div>
        <p class="loading-text">加载中...</p>
      </section>

      <section v-else-if="error" class="state-card result-container error" role="alert">
        <div class="state-symbol" aria-hidden="true">
          <svg viewBox="0 0 48 48"><path d="M15 15l18 18M33 15 15 33" /></svg>
        </div>
        <p class="eyebrow">支付未开始</p>
        <h1 class="result-title">{{ error }}</h1>
        <button class="btn btn-primary" type="button" @click="$router.back()">返回</button>
      </section>

      <section v-else-if="payData.status === 1" class="state-card result-container success">
        <div class="state-symbol" aria-hidden="true">
          <svg viewBox="0 0 48 48"><path d="m13 25 7 7 15-17" /></svg>
        </div>
        <p class="eyebrow">收款已确认</p>
        <h1 class="result-title">支付成功</h1>
        <div class="result-info">
          <p>订单号：{{ payData.orderNo }}</p>
          <p>支付金额：<strong>¥{{ payData.amount }}</strong></p>
        </div>
        <button class="btn btn-primary" type="button" @click="handleReturn">完成</button>
      </section>

      <section
        v-else-if="payData.status === 2 || payData.status === 3"
        class="state-card result-container warning"
        role="status"
      >
        <div class="state-symbol" aria-hidden="true">
          <svg viewBox="0 0 48 48"><path d="M24 13v13M24 34h.01" /></svg>
        </div>
        <p class="eyebrow">本次支付已结束</p>
        <h1 class="result-title">{{ payData.status === 2 ? '订单已过期' : '订单已关闭' }}</h1>
        <button class="btn btn-primary" type="button" @click="$router.back()">返回</button>
      </section>

      <section v-else class="pay-container">
        <header class="pay-header">
          <div>
            <p class="eyebrow">安全收款</p>
            <h1 class="shop-name">{{ payData.shopName || '收款方' }}</h1>
          </div>
          <span class="status-chip"><i aria-hidden="true"></i>等待支付</span>
        </header>

        <div class="pay-card">
          <div class="order-summary">
            <p class="order-subject">{{ payData.subject }}</p>
            <div class="pay-amount" aria-label="支付金额">
              <span class="currency">¥</span>
              <span class="amount">{{ payData.amount }}</span>
            </div>
            <div v-if="countdown > 0" class="countdown">
              <span>剩余时间</span>
              <strong>{{ formatCountdown }}</strong>
            </div>
          </div>

          <div class="qrcode-section">
            <div class="qrcode-frame" :class="payData.payType">
              <div class="qrcode-box">
                <img v-if="qrcodeImage" :src="qrcodeImage" class="qrcode-img" alt="支付收款二维码" />
                <div v-else class="qrcode-loading" aria-label="二维码生成中">
                  <div class="loading-spinner small" aria-hidden="true"></div>
                </div>
              </div>
            </div>
            <p class="scan-hint">
              使用 <strong>{{ payData.payType === 'wxpay' ? '微信' : '支付宝' }}</strong> 扫码支付
            </p>
          </div>

          <div class="order-meta">
            <span>商户订单号</span>
            <strong>{{ payData.outTradeNo }}</strong>
          </div>
        </div>

        <div class="action-buttons">
          <button class="btn btn-outline" type="button" @click="goBack">取消</button>
          <button
            class="btn btn-primary"
            type="button"
            :disabled="checking"
            :aria-busy="checking"
            @click="checkPayStatus"
          >
            刷新支付状态
          </button>
        </div>

        <aside class="pay-notice" aria-label="支付提示">
          <span class="notice-mark" aria-hidden="true">i</span>
          <div>
            <p class="warning">支付金额必须与订单金额完全一致</p>
            <p>支付完成后系统会自动确认，请勿重复支付</p>
          </div>
        </aside>
      </section>
    </main>
  </div>
</template>

<script setup>
/**
 * Fast 易支付 - 支付页面
 */
import { ref, computed, onMounted, onUnmounted } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { showToast } from 'vant'
import QRCode from 'qrcode'
import { getPayPageData, getPayStatus } from '@/api'
import { remainingSeconds } from '@/utils/expiry'

const route = useRoute()
const router = useRouter()

const loading = ref(true)
const error = ref('')
const payData = ref({})
const qrcodeImage = ref('')  // 生成的二维码图片
const countdown = ref(0)
const checking = ref(false)
let countdownTimer = null
let websocket = null

// 格式化倒计时
const formatCountdown = computed(() => {
  const minutes = Math.floor(countdown.value / 60)
  const seconds = countdown.value % 60
  return `${minutes}分${seconds.toString().padStart(2, '0')}秒`
})

// 获取支付页面数据
const loadPayData = async () => {
  const orderNo = route.params.orderNo
  if (!orderNo) {
    error.value = '订单号不能为空'
    loading.value = false
    return
  }

  try {
    const res = await getPayPageData(orderNo)
    if (res.code === 200) {
      payData.value = res.data
      
      // 生成二维码图片
      if (payData.value.qrcodeUrl) {
        qrcodeImage.value = await generateQrcodeImage(payData.value.qrcodeUrl)
      }
      
      // 计算倒计时
      if (payData.value.expireTime && payData.value.status === 0) {
        countdown.value = remainingSeconds(payData.value.expireTime)
        startCountdown()
        
        // 启动 WebSocket 监听支付结果
        connectWebSocket(payData.value.merchantNo, payData.value.outTradeNo)
      }
    } else {
      error.value = res.message || '获取订单信息失败'
    }
  } catch (e) {
    error.value = '网络错误，请稍后重试'
  }
  loading.value = false
}

// 开始倒计时
const startCountdown = () => {
  countdownTimer = setInterval(() => {
    if (countdown.value > 0) {
      countdown.value--
    } else {
      clearInterval(countdownTimer)
      payData.value.status = 2 // 标记为过期
    }
  }, 1000)
}

// 建立 WebSocket 连接
const connectWebSocket = (merchantNo, outTradeNo) => {
  // 构建 WebSocket URL，使用商户订单号作为标识
  const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
  const host = window.location.host
  const wsUrl = `${protocol}//${host}/fastpay-server/ws/pay/${merchantNo}/${outTradeNo}`

  console.log('WebSocket URL:', wsUrl)
  
  try {
    websocket = new WebSocket(wsUrl)
    console.log('WebSocket 对象已创建, readyState:', websocket.readyState)
    
    websocket.onopen = () => {
      console.log('WebSocket 连接已建立, readyState:', websocket.readyState)
      // 发送心跳保持连接
      startHeartbeat()
    }
    
    websocket.onmessage = (event) => {
      try {
        const data = JSON.parse(event.data)
        console.log('收到 WebSocket 消息:', data)
        
        if (data.type === 'PAY_SUCCESS') {
          // 收到支付成功通知
          handlePaySuccess(data.payAmount)
        } else if (data.type === 'HEARTBEAT' || data.type === 'pong') {
          // 心跳响应，忽略
        }
      } catch (e) {
        console.error('解析 WebSocket 消息失败:', e)
      }
    }
    
    websocket.onerror = (error) => {
      console.error('WebSocket 错误:', error)
      console.error('WebSocket readyState:', websocket.readyState)
    }
    
    websocket.onclose = (event) => {
      console.log('WebSocket 连接已关闭, code:', event.code, 'reason:', event.reason)
    }
  } catch (e) {
    console.error('WebSocket 连接失败:', e)
  }
}

// WebSocket 心跳
let heartbeatTimer = null
const startHeartbeat = () => {
  heartbeatTimer = setInterval(() => {
    if (websocket && websocket.readyState === WebSocket.OPEN) {
      websocket.send('ping')
    }
  }, 30000) // 每30秒发送一次心跳
}

// 处理支付成功
const handlePaySuccess = (payAmount) => {
  // 停止倒计时
  if (countdownTimer) clearInterval(countdownTimer)
  if (heartbeatTimer) clearInterval(heartbeatTimer)
  
  // 关闭 WebSocket
  if (websocket) {
    websocket.close()
  }
  
  // 如果有 returnUrl，直接跳转到商户页面，不显示平台结果页
  if (payData.value.returnUrl) {
    showToast({ message: '支付成功，正在跳转...', type: 'success' })
    setTimeout(() => {
      redirectToReturnUrl()
    }, 1000)
  } else {
    // 没有 returnUrl，显示平台结果页
    payData.value.status = 1
    payData.value.payAmount = payAmount
    showToast({ message: '支付成功', type: 'success' })
  }
}

// 跳转到商户配置的 returnUrl
const redirectToReturnUrl = () => {
  if (payData.value.returnUrl) {
    // 拼接订单信息到 returnUrl
    let url = payData.value.returnUrl
    const separator = url.includes('?') ? '&' : '?'
    url += `${separator}order_no=${payData.value.orderNo}&out_trade_no=${payData.value.outTradeNo}&status=1`
    
    console.log('跳转到商户页面:', url)
    window.location.href = url
  } else {
    // 没有配置 returnUrl，跳转到平台支付结果页
    router.push(`/pay/result/${payData.value.orderNo}`)
  }
}

// 手动检查支付状态
const checkPayStatus = async () => {
  if (checking.value) return
  checking.value = true
  showToast({ message: '正在查询...', type: 'loading', duration: 0 })
  try {
    const res = await getPayStatus(payData.value.orderNo)
    if (res.code === 200) {
      if (res.data.status === 1) {
        // 使用统一的支付成功处理
        handlePaySuccess(res.data.payAmount)
      } else {
        showToast({ message: '尚未收到监听端回调，请检查监听服务后重试', type: 'fail' })
      }
    }
  } catch (e) {
    showToast({ message: '查询失败', type: 'fail' })
  } finally {
    checking.value = false
  }
}

// 返回商户页面（支付成功后点击完成按钮）
const handleReturn = () => {
  redirectToReturnUrl()
}

// 生成二维码图片
const generateQrcodeImage = async (content) => {
  try {
    return await QRCode.toDataURL(content, {
      width: 200,
      margin: 2,
      color: { dark: '#000000', light: '#ffffff' }
    })
  } catch (e) {
    console.error('生成二维码失败:', e)
    return ''
  }
}

// 返回上一页
const goBack = () => {
  if (payData.value.returnUrl) {
    window.location.href = payData.value.returnUrl
  } else {
    window.history.back()
  }
}

onMounted(() => {
  loadPayData()
})

onUnmounted(() => {
  if (countdownTimer) clearInterval(countdownTimer)
  if (heartbeatTimer) clearInterval(heartbeatTimer)
  if (websocket) {
    websocket.close()
  }
})
</script>

<style lang="less" scoped>
/* Anthropic editorial palette + Apple-inspired interaction layer */
.pay-page {
  --ink: #141413;
  --ivory: #faf9f5;
  --cactus: #bcd1ca;
  --cactus-deep: #315f55;
  --hairline: rgba(20, 20, 19, 0.14);
  --material: rgba(250, 249, 245, 0.84);
  position: relative;
  display: grid;
  min-height: 100svh;
  overflow: hidden;
  background: var(--cactus);
  color: var(--ink);
  isolation: isolate;
  font-family: ui-rounded, -apple-system, BlinkMacSystemFont, "SF Pro Display", "PingFang SC", sans-serif;
}

.editorial-field {
  position: fixed;
  inset: 0;
  z-index: -1;
  pointer-events: none;
}

.editorial-carrier {
  position: absolute;
  top: clamp(-5rem, -8vw, -2rem);
  right: clamp(-7rem, -8vw, -2rem);
  width: min(46rem, 72vw);
  aspect-ratio: 1.08;
  color: var(--ink);
  background: var(--ivory);
  border-radius: 43% 57% 61% 39% / 48% 38% 62% 52%;
  transform: rotate(8deg);
  opacity: 0.92;
}

.editorial-mark {
  position: absolute;
  inset: 15% 12%;
  width: 76%;
  height: 70%;
  transform: rotate(-8deg);
  stroke: currentColor;
  stroke-width: 10;
  stroke-linecap: round;
  stroke-linejoin: round;
}

.pay-shell {
  width: min(100% - 2rem, 31rem);
  margin: auto;
  padding: clamp(1.5rem, 6vh, 4rem) 0;
}

.pay-container,
.state-card {
  border: 1px solid rgba(255, 255, 255, 0.5);
  background: var(--material);
  box-shadow: 0 1.5rem 4rem rgba(20, 20, 19, 0.12), inset 0 1px rgba(255, 255, 255, 0.72);
  backdrop-filter: blur(24px) saturate(130%);
  -webkit-backdrop-filter: blur(24px) saturate(130%);
}

.pay-container {
  max-width: none;
  margin: 0;
  padding: clamp(1.25rem, 4vw, 1.75rem);
  border-radius: 2rem;
}

.pay-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
  margin: 0 0 1.25rem;
  text-align: left;
}

.eyebrow {
  margin: 0 0 0.25rem;
  color: rgba(20, 20, 19, 0.58);
  font-size: 0.72rem;
  font-weight: 700;
  letter-spacing: 0.12em;
  line-height: 1.35;
  text-transform: uppercase;
}

.pay-header .shop-name {
  margin: 0;
  color: var(--ink);
  font-size: clamp(1.35rem, 6vw, 1.75rem);
  font-weight: 680;
  letter-spacing: -0.025em;
  line-height: 1.1;
}

.status-chip {
  display: inline-flex;
  flex: 0 0 auto;
  align-items: center;
  gap: 0.42rem;
  padding: 0.5rem 0.72rem;
  border: 1px solid var(--hairline);
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.42);
  font-size: 0.72rem;
  font-weight: 650;
}

.status-chip i {
  width: 0.45rem;
  height: 0.45rem;
  border-radius: 50%;
  background: var(--cactus-deep);
  box-shadow: 0 0 0 0.25rem rgba(49, 95, 85, 0.12);
}

.pay-card {
  display: grid;
  gap: 1.35rem;
  padding: clamp(1.25rem, 4vw, 1.7rem);
  border: 1px solid var(--hairline);
  border-radius: 1.5rem;
  background: rgba(250, 249, 245, 0.94);
  box-shadow: none;
  text-align: center;
}

.order-summary {
  display: grid;
  justify-items: center;
}

.order-subject {
  max-width: 28ch;
  margin: 0;
  overflow: hidden;
  color: rgba(20, 20, 19, 0.58);
  font-size: 0.83rem;
  line-height: 1.45;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.pay-amount {
  display: flex;
  align-items: flex-start;
  justify-content: center;
  margin: 0.55rem 0 0.8rem;
  font-variant-numeric: tabular-nums lining-nums;
}

.pay-amount .currency {
  margin: 0.42rem 0.2rem 0 0;
  color: var(--ink);
  font-size: 1.15rem;
  font-weight: 650;
}

.pay-amount .amount {
  color: var(--ink);
  font-size: clamp(2.8rem, 13vw, 4rem);
  font-weight: 720;
  letter-spacing: -0.055em;
  line-height: 0.95;
}

.countdown {
  display: inline-flex;
  align-items: baseline;
  gap: 0.5rem;
  margin: 0;
  padding: 0.48rem 0.7rem;
  border-radius: 0.7rem;
  background: rgba(188, 209, 202, 0.45);
  color: rgba(20, 20, 19, 0.64);
  font-size: 0.74rem;
  font-variant-numeric: tabular-nums;
}

.countdown strong {
  color: var(--ink);
  font-size: 0.82rem;
  letter-spacing: 0.015em;
}

.qrcode-section {
  margin: 0;
}

.qrcode-frame {
  display: inline-grid;
  padding: 0.55rem;
  border: 2px solid var(--ink);
  border-radius: 1.45rem 1.15rem 1.55rem 1.2rem;
  transform: rotate(-0.6deg);
  background: var(--cactus);
}

.qrcode-frame.alipay {
  background: #cbcadb;
}

.qrcode-box {
  display: grid;
  padding: 0.7rem;
  border: 0;
  border-radius: 0.95rem;
  transform: rotate(0.6deg);
  background: #fff;
}

.qrcode-box .qrcode-img,
.qrcode-box .qrcode-loading {
  width: clamp(9.75rem, 42vw, 11.5rem);
  height: clamp(9.75rem, 42vw, 11.5rem);
}

.scan-hint {
  margin: 0.85rem 0 0;
  color: rgba(20, 20, 19, 0.62);
  font-size: 0.78rem;
}

.scan-hint strong {
  color: var(--ink);
  font-weight: 680;
}

.order-meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
  padding-top: 1rem;
  border-top: 1px solid var(--hairline);
  color: rgba(20, 20, 19, 0.52);
  font-size: 0.7rem;
  text-align: left;
}

.order-meta strong {
  max-width: 62%;
  overflow: hidden;
  color: rgba(20, 20, 19, 0.72);
  font-weight: 560;
  font-variant-numeric: tabular-nums;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.action-buttons {
  display: grid;
  grid-template-columns: 0.72fr 1.28fr;
  gap: 0.75rem;
  margin-top: 1rem;
}

.btn {
  min-height: 3.1rem;
  padding: 0.78rem 1rem;
  border: 1px solid transparent;
  border-radius: 1rem;
  font: inherit;
  font-size: 0.9rem;
  font-weight: 680;
  touch-action: manipulation;
  transition: transform 120ms ease-out, background-color 180ms ease, box-shadow 180ms ease;
  -webkit-tap-highlight-color: transparent;
}

.btn-primary,
.btn-primary:hover {
  background: var(--ink);
  color: var(--ivory);
  box-shadow: 0 0.65rem 1.25rem rgba(20, 20, 19, 0.16);
}

.btn-outline,
.btn-outline:hover {
  border-color: var(--hairline);
  background: rgba(255, 255, 255, 0.46);
  color: var(--ink);
}

.btn:active {
  transform: scale(0.965);
  transition-duration: 80ms;
}

.btn:focus-visible {
  outline: 3px solid rgba(49, 95, 85, 0.42);
  outline-offset: 3px;
}

.btn:disabled {
  cursor: wait;
  opacity: 0.58;
}

.pay-notice {
  display: flex;
  align-items: flex-start;
  gap: 0.75rem;
  margin-top: 1rem;
  padding: 0.9rem 0.25rem 0;
  background: transparent;
}

.notice-mark {
  display: grid;
  flex: 0 0 auto;
  width: 1.25rem;
  height: 1.25rem;
  place-items: center;
  border: 1.5px solid var(--ink);
  border-radius: 50%;
  font-family: ui-serif, Georgia, serif;
  font-size: 0.72rem;
  font-style: italic;
  font-weight: 700;
}

.pay-notice p,
.pay-notice p.warning {
  margin: 0 0 0.2rem;
  color: rgba(20, 20, 19, 0.58);
  font-size: 0.7rem;
  font-weight: 500;
  line-height: 1.5;
}

.pay-notice p.warning {
  color: rgba(20, 20, 19, 0.82);
  font-weight: 650;
}

.state-card,
.loading-container,
.result-container {
  display: flex;
  min-height: 28rem;
  padding: 2rem;
  border-radius: 2rem;
  align-items: center;
  justify-content: center;
  text-align: center;
}

.state-symbol {
  display: grid;
  width: 4.5rem;
  height: 4.5rem;
  margin-bottom: 1.5rem;
  place-items: center;
  border-radius: 44% 56% 48% 52% / 55% 42% 58% 45%;
  background: var(--cactus);
}

.state-symbol svg {
  width: 2.5rem;
  fill: none;
  stroke: var(--ink);
  stroke-width: 4;
  stroke-linecap: round;
  stroke-linejoin: round;
}

.result-container .result-title {
  max-width: 18ch;
  margin: 0 0 1rem;
  color: var(--ink);
  font-size: clamp(1.55rem, 7vw, 2.1rem);
  font-weight: 700;
  letter-spacing: -0.035em;
  line-height: 1.12;
}

.result-container .result-info {
  margin-bottom: 1.5rem;
  color: rgba(20, 20, 19, 0.6);
}

.result-container .result-info strong {
  color: var(--ink);
}

.loading-spinner {
  border-color: rgba(20, 20, 19, 0.12);
  border-top-color: var(--ink);
}

.loading-text {
  color: rgba(20, 20, 19, 0.6);
}

@media (min-width: 720px) {
  .pay-shell {
    width: min(100% - 4rem, 48rem);
  }

  .pay-card {
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    text-align: left;
  }

  .order-summary {
    justify-items: start;
  }

  .pay-amount {
    justify-content: flex-start;
  }

  .qrcode-section {
    grid-row: 1 / span 2;
    grid-column: 2;
  }

  .order-meta {
    grid-column: 1;
  }

  .editorial-carrier {
    width: min(52rem, 54vw);
  }
}

@media (prefers-reduced-motion: reduce) {
  *,
  *::before,
  *::after {
    scroll-behavior: auto !important;
    animation-duration: 1ms !important;
    animation-iteration-count: 1 !important;
    transition-duration: 1ms !important;
  }

  .btn:active {
    transform: none;
  }
}

@media (prefers-reduced-transparency: reduce) {
  .pay-container,
  .state-card {
    background: var(--ivory);
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
  }
}

@media (prefers-contrast: more) {
  .pay-container,
  .state-card,
  .pay-card,
  .btn-outline {
    border-color: var(--ink);
  }
}
</style>
