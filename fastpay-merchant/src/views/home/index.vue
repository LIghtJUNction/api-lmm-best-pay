<template>
  <div class="home-page">
    <header class="home-header" :class="{ scrolled: isScrolled }">
      <div class="header-container">
        <button class="brand" type="button" aria-label="返回首页" @click="router.push('/')">
          <svg class="brand-mark" viewBox="0 0 42 42" aria-hidden="true">
            <path d="M7 4c9-3 23-2 29 4 3 8 2 20-2 28-9 3-22 2-29-2C2 25 2 12 7 4Z" />
            <path d="M12 13c6-2 13-2 18 0M11 21c6 1 13 1 20-1M14 29c4 2 9 2 14-1" />
          </svg>
          <span>FAST 易支付</span>
        </button>
        <nav class="nav-links" aria-label="主页导航">
          <a href="#features">产品能力</a>
          <a href="#process">接入流程</a>
          <button type="button" @click="goDocs">开发文档</button>
        </nav>
        <div class="header-actions">
          <button class="text-button" type="button" @click="goLogin">商户登录</button>
          <button class="ink-button compact" type="button" @click="goLogin">开始接入</button>
        </div>
        <button
          class="mobile-menu"
          type="button"
          :aria-expanded="mobileMenuOpen"
          aria-label="打开导航"
          @click="mobileMenuOpen = !mobileMenuOpen"
        >
          <span></span><span></span>
        </button>
      </div>
      <nav v-if="mobileMenuOpen" class="mobile-nav" aria-label="移动端导航">
        <a href="#features" @click="mobileMenuOpen = false">产品能力</a>
        <a href="#process" @click="mobileMenuOpen = false">接入流程</a>
        <button type="button" @click="goDocs">开发文档</button>
        <button type="button" @click="goLogin">商户登录</button>
      </nav>
    </header>

    <main>
      <section class="hero-section">
        <div class="hero-container">
          <div class="hero-copy">
            <p class="eyebrow">SELF-HOSTED PAYMENT GATEWAY</p>
            <h1>收款直接到账，<br><em>接入不绕远路。</em></h1>
            <p class="hero-lead">
              面向个人开发者与小型商户的免签支付网关。微信、支付宝通知由你的手机监听，
              Rust 服务负责验签、匹配订单与可靠回调。
            </p>
            <div class="hero-actions">
              <button class="ink-button" type="button" @click="goLogin">
                配置我的网关 <span aria-hidden="true">↗</span>
              </button>
              <button class="outline-button" type="button" @click="goDocs">阅读接入文档</button>
            </div>
            <div class="hero-facts" aria-label="技术特性">
              <span><i></i>Ed25519 公钥验签</span>
              <span><i></i>SQLite 本地存储</span>
              <span><i></i>订单至少 10 分钟有效</span>
            </div>
          </div>

          <div class="hero-art" aria-label="手机通知连接支付订单的手绘插画">
            <div class="ivory-carrier">
              <svg viewBox="0 0 620 560" role="img" aria-hidden="true">
                <g class="ink-lines">
                  <path d="M85 366c55 2 93-17 119-59 24-40 42-83 79-110" />
                  <path d="M535 377c-53-7-90-30-111-74-19-41-35-87-69-117" />
                  <path d="M148 402c61 43 118 58 170 45 55-13 102-43 144-89" />
                  <path d="M226 128c28-18 114-19 151 3 17 66 16 188-4 252-45 17-105 17-148-2-16-76-16-181 1-253Z" />
                  <path d="M250 177h101M251 205h76" />
                  <path d="m267 286 27 27 58-70" />
                  <path d="M111 351c-27 9-48 29-62 59M507 363c25 12 44 34 55 65" />
                </g>
                <g class="ink-dots">
                  <circle cx="204" cy="307" r="10" />
                  <circle cx="423" cy="302" r="10" />
                  <circle cx="301" cy="421" r="8" />
                </g>
                <path class="clay-note" d="M393 88c31-12 78-6 96 18 6 32-7 70-31 88-34 5-68-11-82-37-2-27 4-50 17-69Z" />
                <path class="note-line" d="M405 125h55M404 147h37" />
              </svg>
            </div>
            <div class="art-caption">
              <span>通知已验签</span>
              <strong>订单确认</strong>
            </div>
          </div>
        </div>
      </section>

      <section class="signal-strip" aria-label="运行方式">
        <p>资金不经过平台</p><span>·</span>
        <p>后端完全使用 Rust</p><span>·</span>
        <p>私钥只留在商户设备</p>
      </section>

      <section id="features" class="features-section">
        <div class="section-heading">
          <p class="eyebrow">BUILT FOR OWNERSHIP</p>
          <h2>该掌握在你手里的，<br>始终留在你手里。</h2>
        </div>
        <div class="feature-grid">
          <article class="feature-card cactus-card">
            <span class="feature-index">01</span>
            <svg viewBox="0 0 120 100" aria-hidden="true">
              <path d="M23 72c20-4 28-21 35-40M96 73c-20-4-28-21-35-40M40 73c13 10 28 10 41 0" />
              <circle cx="59" cy="31" r="10" />
            </svg>
            <h3>资金直达</h3>
            <p>收款码对应你的微信或支付宝账户，平台只识别收款结果，不托管资金。</p>
          </article>
          <article class="feature-card oat-card">
            <span class="feature-index">02</span>
            <svg viewBox="0 0 120 100" aria-hidden="true">
              <path d="M31 20c19-7 42-6 58 3 7 18 6 45-2 59-20 7-39 6-56-2-7-18-7-42 0-60Z" />
              <path d="m43 51 11 11 24-29" />
            </svg>
            <h3>公钥验证</h3>
            <p>浏览器本地生成 Ed25519 密钥。FastPay 只接收公钥，私钥从不经过网络。</p>
          </article>
          <article class="feature-card heather-card">
            <span class="feature-index">03</span>
            <svg viewBox="0 0 120 100" aria-hidden="true">
              <path d="M26 69c16-1 23-11 31-26 8-14 17-24 37-25M93 75c-17-2-28-10-35-24" />
              <circle cx="26" cy="69" r="8" /><circle cx="94" cy="18" r="8" /><circle cx="94" cy="75" r="8" />
            </svg>
            <h3>可靠通知</h3>
            <p>通道隔离、HMAC 验签、重复通知去重与商户回调重试共同保护订单状态。</p>
          </article>
        </div>
      </section>

      <section id="process" class="process-section">
        <div class="section-heading compact-heading">
          <p class="eyebrow">FOUR CLEAR STEPS</p>
          <h2>从收款码到支付成功</h2>
        </div>
        <ol class="process-list">
          <li><span>1</span><div><strong>创建店铺与通道</strong><p>分别建立微信、支付宝监听通道。</p></div></li>
          <li><span>2</span><div><strong>绑定收款码</strong><p>让每张收款码明确对应自己的通知通道。</p></div></li>
          <li><span>3</span><div><strong>配置手机监听</strong><p>SmsForwarder 收到到账通知后签名转发。</p></div></li>
          <li><span>4</span><div><strong>接入支付 API</strong><p>用本地私钥签名，下单后实时获取结果。</p></div></li>
        </ol>
      </section>

      <section class="cta-section">
        <div>
          <p class="eyebrow">READY WHEN YOU ARE</p>
          <h2>先掌握密钥，<br>再开始收款。</h2>
        </div>
        <div class="cta-actions">
          <button class="ink-button" type="button" @click="goLogin">进入商户中心</button>
          <button class="outline-button" type="button" @click="goDocs">查看完整文档</button>
        </div>
      </section>
    </main>

    <footer class="home-footer">
      <strong>FAST 易支付</strong>
      <span>Rust · SQLite · Ed25519</span>
      <span>自托管个人免签支付网关</span>
    </footer>
  </div>
</template>

<script setup>
import { onMounted, onUnmounted, ref } from 'vue'
import { useRouter } from 'vue-router'

const router = useRouter()
const isScrolled = ref(false)
const mobileMenuOpen = ref(false)
const handleScroll = () => { isScrolled.value = window.scrollY > 18 }
const goLogin = () => router.push('/login')
const goDocs = () => router.push('/docs')

onMounted(() => window.addEventListener('scroll', handleScroll, { passive: true }))
onUnmounted(() => window.removeEventListener('scroll', handleScroll))
</script>

<style scoped>
.home-page {
  --ink: #141413;
  --ivory: #faf9f5;
  --cactus: #bcd1ca;
  --clay: #d97757;
  --oat: #e3dacc;
  --heather: #cbcadb;
  min-height: 100vh;
  overflow-x: hidden;
  background: var(--ivory);
  color: var(--ink);
}

button, a { font: inherit; }
button { color: inherit; }

.home-header {
  position: fixed;
  inset: 0 0 auto;
  z-index: 20;
  border-bottom: 1px solid transparent;
  background: rgba(188, 209, 202, 0.78);
  backdrop-filter: blur(20px) saturate(130%);
  transition: background-color 180ms ease, border-color 180ms ease;
}

.home-header.scrolled {
  border-color: rgba(20, 20, 19, 0.18);
  background: rgba(250, 249, 245, 0.88);
}

.header-container {
  display: flex;
  width: min(100% - 40px, 1240px);
  min-height: 72px;
  margin: auto;
  align-items: center;
  justify-content: space-between;
  gap: 24px;
}

.brand, .nav-links button, .text-button, .mobile-menu, .mobile-nav button {
  border: 0;
  background: transparent;
  cursor: pointer;
}

.brand { display: flex; align-items: center; gap: 11px; font-weight: 780; letter-spacing: -0.03em; }
.brand-mark { width: 38px; fill: var(--clay); stroke: var(--ink); stroke-width: 2.4; stroke-linecap: round; stroke-linejoin: round; }
.brand-mark path + path { fill: none; stroke: var(--ivory); stroke-width: 2; }

.nav-links { display: flex; align-items: center; gap: clamp(20px, 3vw, 42px); }
.nav-links a, .nav-links button, .text-button { color: rgba(20, 20, 19, 0.68); text-decoration: none; font-size: 14px; }
.nav-links a:hover, .nav-links button:hover, .text-button:hover { color: var(--ink); }
.header-actions { display: flex; align-items: center; gap: 10px; }

.ink-button, .outline-button {
  min-height: 50px;
  padding: 0 22px;
  border: 1.5px solid var(--ink);
  border-radius: 47% 53% 45% 55% / 56% 46% 54% 44%;
  cursor: pointer;
  font-weight: 720;
  transition: transform 100ms ease-out, background-color 180ms ease;
}
.ink-button { background: var(--ink); color: var(--ivory); }
.outline-button { background: rgba(250, 249, 245, 0.58); color: var(--ink); }
.ink-button.compact { min-height: 40px; padding: 0 16px; font-size: 13px; }
.ink-button:hover, .outline-button:hover { transform: translateY(-1px) rotate(-0.3deg); }
.ink-button:active, .outline-button:active, .brand:active { transform: scale(0.97); }
.ink-button:focus-visible, .outline-button:focus-visible, button:focus-visible, a:focus-visible { outline: 3px solid rgba(217, 119, 87, 0.5); outline-offset: 3px; }

.hero-section { min-height: 760px; padding: 148px 24px 88px; background: var(--cactus); }
.hero-container { display: grid; grid-template-columns: minmax(0, 0.92fr) minmax(440px, 1.08fr); width: min(100%, 1240px); margin: auto; align-items: center; gap: clamp(36px, 6vw, 92px); }
.hero-copy { position: relative; z-index: 2; }
.eyebrow { margin: 0 0 18px; font-size: 11px; font-weight: 800; letter-spacing: 0.16em; }
.hero-copy h1, .section-heading h2, .cta-section h2 { margin: 0; font-size: clamp(46px, 6vw, 82px); font-weight: 620; letter-spacing: -0.055em; line-height: 0.98; }
.hero-copy h1 em { color: var(--clay); font-family: ui-serif, Georgia, "Songti SC", serif; font-weight: 500; }
.hero-lead { max-width: 590px; margin: 28px 0 30px; color: rgba(20, 20, 19, 0.7); font-size: clamp(16px, 1.5vw, 19px); line-height: 1.75; }
.hero-actions { display: flex; flex-wrap: wrap; gap: 12px; }
.hero-facts { display: flex; flex-wrap: wrap; gap: 12px 22px; margin-top: 30px; color: rgba(20, 20, 19, 0.7); font-size: 12px; }
.hero-facts span { display: flex; align-items: center; gap: 7px; }
.hero-facts i { width: 7px; height: 7px; border-radius: 50%; background: var(--ink); }

.hero-art { position: relative; min-height: 540px; }
.ivory-carrier { position: absolute; inset: 0; overflow: hidden; border: 2px solid var(--ink); border-radius: 43% 57% 54% 46% / 47% 43% 57% 53%; background: var(--ivory); transform: rotate(1.3deg); }
.ivory-carrier svg { width: 100%; height: 100%; transform: rotate(-1.3deg); }
.ink-lines, .note-line { fill: none; stroke: var(--ink); stroke-width: 10; stroke-linecap: round; stroke-linejoin: round; }
.ink-dots { fill: var(--ink); }
.clay-note { fill: var(--clay); stroke: var(--ink); stroke-width: 4; }
.note-line { stroke-width: 7; }
.art-caption { position: absolute; right: -16px; bottom: 34px; display: grid; min-width: 164px; padding: 16px 20px; border: 2px solid var(--ink); border-radius: 17px 13px 20px 14px; background: var(--oat); transform: rotate(-2deg); }
.art-caption span { font-size: 11px; letter-spacing: 0.08em; }
.art-caption strong { margin-top: 3px; font-size: 20px; letter-spacing: -0.03em; }

.signal-strip { display: flex; min-height: 70px; padding: 16px 24px; align-items: center; justify-content: center; gap: 20px; border-block: 2px solid var(--ink); background: var(--ink); color: var(--ivory); font-size: 13px; }
.features-section, .process-section { padding: clamp(80px, 10vw, 144px) 24px; }
.section-heading { width: min(100%, 1240px); margin: 0 auto 64px; }
.section-heading h2 { max-width: 900px; font-size: clamp(42px, 5.4vw, 72px); }
.feature-grid { display: grid; grid-template-columns: repeat(3, 1fr); width: min(100%, 1240px); margin: auto; gap: 18px; }
.feature-card { position: relative; min-height: 430px; padding: 26px; overflow: hidden; border: 2px solid var(--ink); border-radius: 24px 17px 28px 19px; }
.feature-card:nth-child(2) { border-radius: 18px 28px 20px 25px; transform: translateY(28px); }
.feature-card:nth-child(3) { border-radius: 27px 19px 23px 30px; }
.cactus-card { background: var(--cactus); }
.oat-card { background: var(--oat); }
.heather-card { background: var(--heather); }
.feature-index { font-size: 11px; font-weight: 800; letter-spacing: 0.12em; }
.feature-card svg { display: block; width: 150px; height: 130px; margin: 36px auto 26px; fill: none; stroke: var(--ink); stroke-width: 5; stroke-linecap: round; stroke-linejoin: round; }
.feature-card circle { fill: var(--ink); }
.feature-card h3 { margin: 0 0 12px; font-size: 28px; letter-spacing: -0.035em; }
.feature-card p { max-width: 34ch; margin: 0; color: rgba(20, 20, 19, 0.68); line-height: 1.7; }

.process-section { background: var(--oat); }
.compact-heading { text-align: center; }
.compact-heading h2 { margin-inline: auto; font-size: clamp(38px, 5vw, 62px); }
.process-list { display: grid; grid-template-columns: repeat(4, 1fr); width: min(100%, 1240px); margin: auto; padding: 0; border-block: 2px solid var(--ink); list-style: none; }
.process-list li { display: flex; min-height: 190px; padding: 28px 24px; gap: 16px; border-right: 1.5px solid var(--ink); }
.process-list li:last-child { border-right: 0; }
.process-list span { display: grid; flex: 0 0 auto; width: 34px; height: 34px; place-items: center; border: 1.5px solid var(--ink); border-radius: 50%; font-weight: 800; }
.process-list strong { font-size: 17px; }
.process-list p { margin: 10px 0 0; color: rgba(20, 20, 19, 0.65); line-height: 1.6; }

.cta-section { display: flex; padding: clamp(72px, 9vw, 120px) max(24px, calc((100vw - 1240px) / 2)); align-items: flex-end; justify-content: space-between; gap: 40px; background: var(--clay); }
.cta-section h2 { font-size: clamp(44px, 5vw, 72px); }
.cta-actions { display: flex; flex-wrap: wrap; gap: 12px; }
.home-footer { display: flex; min-height: 90px; padding: 24px max(24px, calc((100vw - 1240px) / 2)); align-items: center; justify-content: space-between; gap: 20px; background: var(--ink); color: var(--ivory); font-size: 12px; }
.home-footer strong { font-size: 16px; }

.mobile-menu, .mobile-nav { display: none; }

@media (max-width: 900px) {
  .nav-links, .header-actions { display: none; }
  .mobile-menu { display: grid; width: 42px; height: 42px; place-content: center; gap: 6px; }
  .mobile-menu span { display: block; width: 22px; height: 2px; background: var(--ink); }
  .mobile-nav { display: grid; padding: 8px 24px 20px; border-top: 1px solid rgba(20, 20, 19, 0.16); background: rgba(250, 249, 245, 0.96); }
  .mobile-nav a, .mobile-nav button { padding: 14px 0; border: 0; border-bottom: 1px solid rgba(20, 20, 19, 0.12); background: transparent; color: var(--ink); text-align: left; text-decoration: none; }
  .hero-container { grid-template-columns: 1fr; }
  .hero-art { min-height: min(76vw, 540px); }
  .feature-grid { grid-template-columns: 1fr; }
  .feature-card:nth-child(2) { transform: none; }
  .process-list { grid-template-columns: 1fr 1fr; }
  .process-list li:nth-child(2) { border-right: 0; }
  .process-list li:nth-child(-n+2) { border-bottom: 1.5px solid var(--ink); }
  .cta-section { align-items: flex-start; flex-direction: column; }
}

@media (max-width: 580px) {
  .hero-section { padding-top: 116px; }
  .hero-copy h1 { font-size: clamp(42px, 13vw, 60px); }
  .hero-art { min-height: 420px; }
  .art-caption { right: 2px; bottom: 18px; }
  .signal-strip { align-items: flex-start; flex-direction: column; gap: 8px; }
  .signal-strip span { display: none; }
  .process-list { grid-template-columns: 1fr; }
  .process-list li { min-height: auto; border-right: 0; border-bottom: 1.5px solid var(--ink); }
  .process-list li:last-child { border-bottom: 0; }
  .home-footer { align-items: flex-start; flex-direction: column; }
}

@media (prefers-reduced-motion: reduce) {
  *, *::before, *::after { scroll-behavior: auto !important; transition-duration: 1ms !important; }
  .ink-button:hover, .outline-button:hover { transform: none; }
}

@media (prefers-reduced-transparency: reduce) {
  .home-header, .home-header.scrolled { background: var(--ivory); backdrop-filter: none; }
}
</style>
