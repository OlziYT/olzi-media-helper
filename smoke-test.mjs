import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { createHmac, randomBytes } from 'node:crypto'
import { once } from 'node:events'
import { mkdir, mkdtemp, readFile, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createInterface } from 'node:readline'

// Offline check of the actual release binary. Never print the temporary pairing link.
const engines = process.argv[2]
if (!engines) throw new Error('Expected an engine directory')
const binary = process.platform === 'win32' ? 'olzi-media-helper.exe' : 'olzi-media-helper'
const cargo = await readFile(new URL('./Cargo.toml', import.meta.url), 'utf8')
const version = cargo.match(/^version = "(\d+\.\d+\.\d+(?:-beta\.\d+)?)"$/m)?.[1]
assert.ok(version, 'Missing package version')
const origin = 'http://127.0.0.1:3000'
const output = await mkdtemp(join(tmpdir(), 'olzi-media-check-'))
// Check the packaged Linux launcher with no user-dirs.dirs file and no output override.
const minimalDesktop = process.platform === 'linux' && Boolean(process.argv[3])
if (minimalDesktop) await mkdir(join(output, 'Downloads'))
const helper = spawn(process.argv[3] ?? join('target', 'release', binary), minimalDesktop ? [engines] : [engines, output], {
  env: minimalDesktop ? { ...process.env, HOME: output, XDG_CONFIG_HOME: join(output, '.config') } : process.env,
  stdio: ['ignore', 'pipe', 'inherit'],
  timeout: 30000,
})
const closed = once(helper, 'close')
const lines = createInterface({ input: helper.stdout })

async function request(path, status, body, token, site = origin) {
  const headers = { 'Content-Type': 'application/json', 'Origin': site }
  if (token) headers.Authorization = `Bearer ${token}`
  const reply = await fetch(`http://127.0.0.1:38741/v1/${path}`, {
    method: body ? 'POST' : 'GET',
    body: JSON.stringify(body),
    headers,
    redirect: 'error',
    signal: AbortSignal.timeout(4000),
  })
  assert.equal(reply.status, status, path)
  if (site === origin) assert.equal(reply.headers.get('access-control-allow-origin'), origin)
  return reply
}

try {
  const iterator = lines[Symbol.asyncIterator]()
  await iterator.next()
  const link = (await iterator.next()).value
  const secret = link?.match(/^http:\/\/127\.0\.0\.1:3000\/en\/tools\/media-downloads#pair=([a-f0-9]{64})$/)?.[1]
  assert.ok(secret, 'Missing temporary session')
  const challenge = randomBytes(32).toString('hex')
  const sign = purpose => createHmac('sha256', Buffer.from(secret, 'hex')).update(`${purpose}:${challenge}`).digest('hex')
  await request('status', 403, undefined, undefined, 'https://other.invalid')
  await request('status', 401)
  const info = await (await request('info', 200)).json()
  assert.deepEqual(info, {
    version, protocol: 2, desktop: false,
    platforms: ['YouTube', 'Instagram', 'TikTok', 'X', 'Vimeo'],
    audioFormats: ['mp3', 'wav', 'flac'],
    tracks: true,
    videoFormats: ['mp4', 'mkv'],
  })
  await request('connect', 403, { challenge })
  await request('ticket', 401, {})
  await request('quit', 401, {})
  const pair = await (await request('pair', 200, { challenge })).json()
  assert.ok(pair.protocol === 1 && pair.proof === sign('server'), 'Invalid server proof')
  const token = sign('session')
  await request('pair', 409, { challenge: randomBytes(32).toString('hex') })
  const nonce = randomBytes(32).toString('hex')
  const tag = text => createHmac('sha256', Buffer.from(secret, 'hex')).update(text).digest('hex')
  await request('pair', 403, { challenge: nonce, proof: tag('client:' + challenge) })
  const reopened = await (await request('pair', 200, { challenge: nonce, proof: tag('client:' + nonce) })).json()
  assert.ok(reopened.sessionChallenge === challenge && reopened.proof === tag(`resume:${nonce}:${challenge}`), 'Invalid resume proof')
  await request('status', 200, undefined, token)
  await request('inspect', 400, { url: 'https://www.instagram.com.invalid/reel/abcd1234/' }, token)
  await request('download', 400, { profile: 'audio' }, token)
  const state = await (await request('status', 200, undefined, token)).json()
  assert.equal(state.state, 'idle')
  await request('ticket', 410, {}, token)
  await request('quit', 204, {}, token)
  assert.deepEqual(await closed, [0, null], 'The companion should exit cleanly before an upgrade')
  console.log('Media companion version, pairing, permissions, input and shutdown checks passed.')
}
finally {
  lines.close()
  if (helper.exitCode === null && helper.signalCode === null) helper.kill()
  await closed
  await rm(output, { recursive: true, force: true })
}
