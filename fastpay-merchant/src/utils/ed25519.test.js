import assert from 'node:assert/strict'
import { test } from 'node:test'

import {
  base64KeyToJwkPart,
  buildPublicKeyPayload,
  generateEd25519KeyPair
} from './ed25519.js'

test('generated Ed25519 key pair should sign and verify with 32-byte Base64 keys', async () => {
  const keyPair = await generateEd25519KeyPair()
  const privateBytes = Buffer.from(keyPair.privateKey, 'base64')
  const publicBytes = Buffer.from(keyPair.publicKey, 'base64')
  const privateKey = await crypto.subtle.importKey(
    'jwk',
    {
      kty: 'OKP',
      crv: 'Ed25519',
      d: base64KeyToJwkPart(keyPair.privateKey),
      x: base64KeyToJwkPart(keyPair.publicKey),
      ext: true,
      key_ops: ['sign']
    },
    { name: 'Ed25519' },
    false,
    ['sign']
  )
  const publicKey = await crypto.subtle.importKey(
    'raw',
    publicBytes,
    { name: 'Ed25519' },
    false,
    ['verify']
  )
  const message = new TextEncoder().encode('amount=0.01&merchantNo=M10001')
  const signature = await crypto.subtle.sign('Ed25519', privateKey, message)

  assert.deepEqual([privateBytes.length, publicBytes.length], [32, 32])
  assert.equal(await crypto.subtle.verify('Ed25519', publicKey, signature, message), true)
})

test('public key registration payload should contain only the normalized public key', () => {
  assert.deepEqual(buildPublicKeyPayload('  PUBLIC_KEY  '), { publicKey: 'PUBLIC_KEY' })
})
