import { createHash, createPrivateKey, createPublicKey, generateKeyPairSync, sign } from 'node:crypto'
import { createReadStream } from 'node:fs'
import { mkdir, readFile, stat, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

const localUrl = 'http://127.0.0.1:3000/__media-preview/olzi-media-helper-local-win32-x64.exe'

// A preview key is unique to this developer account. Release keys are supplied separately.
async function keyForPreview() {
  const dir = join(process.env.LOCALAPPDATA, 'olzi', 'MediaBuild')
  const path = join(dir, 'preview-ed25519.pem')
  await mkdir(dir, { recursive: true })
  try {
    await writeFile(path, generateKeyPairSync('ed25519').privateKey.export({ type: 'pkcs8', format: 'pem' }), { flag: 'wx', mode: 0o600 })
  }
  catch (error) {
    if (error.code !== 'EEXIST') throw error
  }
  return createPrivateKey(await readFile(path))
}

function publicKey(key) {
  if (key.asymmetricKeyType !== 'ed25519') throw new Error('Expected an Ed25519 signing key')
  const { x } = createPublicKey(key).export({ format: 'jwk' })
  return Buffer.from(x, 'base64url').toString('hex')
}

export async function signUpdate(file, version, local, url = localUrl) {
  const key = local ? await keyForPreview() : createPrivateKey(process.env.OLZI_RELEASE_PRIVATE_KEY)
  const expected = local ? process.env.OLZI_PREVIEW_KEY : process.env.OLZI_RELEASE_KEY
  if (publicKey(key) !== expected) throw new Error('Build and signing keys do not match')
  const expectedUrl = local ? localUrl : `https://github.com/OlziYT/olzi-media-helper/releases/download/v${version}/olzi-media-helper-${version}-win32-x64.exe`
  const beta = version.includes('-beta.')
  if (!/^(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)(?:-beta\.[1-9]\d*)?$/.test(version) || (local && beta) || url !== expectedUrl) throw new Error('Invalid release')
  const hash = createHash('sha256')
  for await (const chunk of createReadStream(file)) hash.update(chunk)
  const size = (await stat(file)).size
  const channel = local ? 'preview' : beta ? 'beta' : 'release'
  const sha256 = hash.digest('hex')
  const expires = Math.floor(Date.now() / 1000) + 30 * 86400
  const payload = JSON.stringify({ channel, target: 'win32-x64', version, size, sha256, url, expires })
  const signature = sign(null, Buffer.from(payload), key).toString('hex')
  await writeFile(file + '.update.json', JSON.stringify({ payload, signature }))
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [, , command, file, version, url] = process.argv
  if (command === 'preview-key') console.log(publicKey(await keyForPreview()))
  else if (command === 'sign-preview') await signUpdate(file, version, true)
  else if (command === 'sign-release') await signUpdate(file, version, false, url)
  else throw new Error('Expected preview-key, sign-preview or sign-release')
}
