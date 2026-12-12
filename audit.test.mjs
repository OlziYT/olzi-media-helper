import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash, generateKeyPairSync, verify } from 'node:crypto'
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { signUpdate } from './windows-update.mjs'

const root = fileURLToPath(new URL('.', import.meta.url))

test('beta cannot package an installer', async () => {
  const cargo = await readFile(join(root, 'Cargo.toml'), 'utf8')
  if (!/^version = "[^"]+-beta\./m.test(cargo)) return
  const result = spawnSync(process.execPath, ['package-preview.mjs', 'unused'], { cwd: root, encoding: 'utf8' })
  assert.notEqual(result.status, 0)
  assert.match(result.stderr, /installer packaging is suspended/)
})

test('all upstream downloads use HTTPS and pinned SHA-256 digests', async () => {
  const lock = JSON.parse(await readFile(join(root, 'runtime-lock.json'), 'utf8'))
  for (const files of Object.values(lock.targets)) {
    for (const file of files) {
      assert.equal(new URL(file.url).protocol, 'https:')
      assert.match(file.sha256, /^[0-9a-f]{64}$/)
    }
  }
})

test('release signing binds the official asset, version, expiry, size and digest', async () => {
  const dir = await mkdtemp(join(tmpdir(), 'olzi-manifest-test-'))
  const file = join(dir, 'fixture.txt')
  const original = { ...process.env }
  try {
    const { privateKey, publicKey } = generateKeyPairSync('ed25519')
    process.env.OLZI_RELEASE_PRIVATE_KEY = privateKey.export({ format: 'pem', type: 'pkcs8' })
    process.env.OLZI_RELEASE_KEY = Buffer.from(publicKey.export({ format: 'jwk' }).x, 'base64url').toString('hex')
    const url = 'https://github.com/OlziYT/olzi-media-helper/releases/download/v1.2.3/olzi-media-helper-1.2.3-win32-x64.exe'
    await writeFile(file, 'fixture')
    await assert.rejects(signUpdate(file, '1.2.3', false, url.replace('OlziYT', 'unrelated')), /Invalid release/)
    await assert.rejects(signUpdate(file, '1.2.4', false, url), /Invalid release/)
    await signUpdate(file, '1.2.3', false, url)
    const { payload, signature } = JSON.parse(await readFile(file + '.update.json', 'utf8'))
    const check = value => verify(null, Buffer.from(value), publicKey, Buffer.from(signature, 'hex'))
    assert.ok(check(payload))
    assert.ok(!check(payload.replace('1.2.3', '1.2.4')))
    const parsed = JSON.parse(payload)
    assert.equal(parsed.sha256, createHash('sha256').update('fixture').digest('hex'))
    assert.equal(parsed.size, 7)
    assert.equal(parsed.url, url)
    assert.ok(parsed.expires > Date.now() / 1000 && parsed.expires <= Date.now() / 1000 + 30 * 86400)
  }
  finally {
    for (const name of ['OLZI_RELEASE_PRIVATE_KEY', 'OLZI_RELEASE_KEY']) {
      if (original[name] === undefined) delete process.env[name]
      else process.env[name] = original[name]
    }
    await rm(dir, { recursive: true, force: true })
  }
})
