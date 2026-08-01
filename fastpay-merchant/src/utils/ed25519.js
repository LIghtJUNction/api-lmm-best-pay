function bytesToBase64(bytes) {
  let binary = ''
  for (const byte of bytes) binary += String.fromCharCode(byte)
  return btoa(binary)
}

function base64ToBase64Url(value) {
  return value.replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/u, '')
}

function base64UrlToBase64(value) {
  const base64 = value.replace(/-/g, '+').replace(/_/g, '/')
  return base64.padEnd(Math.ceil(base64.length / 4) * 4, '=')
}

/**
 * Generates an extractable Ed25519 key pair entirely inside Web Crypto.
 * Only the returned public key is intended for FastPay registration.
 */
export async function generateEd25519KeyPair(subtle = globalThis.crypto?.subtle) {
  if (!subtle) {
    throw new Error('当前浏览器不支持 Web Crypto，请使用最新版 Chrome、Edge、Firefox 或 Safari')
  }

  let keyPair
  try {
    keyPair = await subtle.generateKey({ name: 'Ed25519' }, true, ['sign', 'verify'])
  } catch {
    throw new Error('当前浏览器不支持 Ed25519，请升级浏览器后重试')
  }

  const [privateJwk, publicBytes] = await Promise.all([
    subtle.exportKey('jwk', keyPair.privateKey),
    subtle.exportKey('raw', keyPair.publicKey)
  ])
  if (!privateJwk.d) {
    throw new Error('浏览器未返回可导出的 Ed25519 私钥')
  }

  return {
    privateKey: base64UrlToBase64(privateJwk.d),
    publicKey: bytesToBase64(new Uint8Array(publicBytes))
  }
}

export function buildPublicKeyPayload(publicKey) {
  return { publicKey: publicKey.trim() }
}

export const base64KeyToJwkPart = base64ToBase64Url
