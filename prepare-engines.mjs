import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { closeSync, createReadStream, createWriteStream, openSync } from 'node:fs'
import { chmod, copyFile, mkdir, mkdtemp, readFile, rename, rm, stat, writeFile } from 'node:fs/promises'
import { basename, dirname, join, resolve } from 'node:path'
import { Readable } from 'node:stream'
import { pipeline } from 'node:stream/promises'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('.', import.meta.url))
const lock = JSON.parse(await readFile(join(root, 'runtime-lock.json'), 'utf8'))
const desktop = process.argv[2] === '--desktop'
const target = (!desktop && process.argv[2]) || `${process.platform}-${process.arch}`
const assets = Object.hasOwn(lock.targets, target) ? lock.targets[target] : undefined
if (!assets) throw new Error(`Unsupported engine bundle: ${target}`)

const identity = createHash('sha256').update(JSON.stringify(assets)).digest('hex').slice(0, 16)
const bundleRoot = desktop ? join(root, 'target', 'release') : resolve(process.env.OLZI_MEDIA_ENGINES_DIR || join(root, 'engines'))
const bundle = join(bundleRoot, desktop ? 'engines' : `${target}-${identity}`)
const stampName = 'SHA256.json'
const names = assets.flatMap(asset => Object.keys(asset.files))

function assertPinned(name, digest) {
  const expected = target === 'win32-x64' ? lock.windowsExecutableSha256 : lock.unixExecutableSha256[target]
  if (expected?.[name] !== digest) {
    throw new Error(`${target} engine does not match the repository digest: ${name}`)
  }
}

async function sha256(path) {
  const hash = createHash('sha256')
  for await (const chunk of createReadStream(path)) hash.update(chunk)
  return hash.digest('hex')
}

async function checkBundle() {
  if (!await stat(bundle).catch((error) => {
    if (error.code !== 'ENOENT') throw error
  })) return false
  const checksums = JSON.parse(await readFile(join(bundle, stampName), 'utf8'))
  for (const name of names) {
    const digest = await sha256(join(bundle, name))
    assertPinned(name, digest)
    if (digest !== checksums[name]) {
      throw new Error(`Engine integrity check failed for ${name} in ${bundle}`)
    }
  }
  return true
}

function extractMember(archive, member, output) {
  const targetFile = openSync(output, 'wx', 0o755)
  try {
    const [tool, args] = process.platform === 'linux'
      ? ['unzip', ['-p', archive, member]]
      : ['tar', ['-xOf', archive, member]]
    execFileSync(tool, args, { stdio: ['ignore', targetFile, 'pipe'] })
  }
  finally {
    closeSync(targetFile)
  }
}

async function prepare() {
  await mkdir(bundleRoot, { recursive: true })
  const stage = await mkdtemp(join(bundleRoot, '.prepare-'))
  try {
    const files = join(stage, 'files')
    await mkdir(files)
    const checksums = {}
    for (const [index, asset] of assets.entries()) {
      const url = new URL(asset.url)
      const archive = join(stage, `${index}-${basename(url.pathname)}`)
      const response = await fetch(url, { signal: AbortSignal.timeout(180_000) })
      if (!response.ok || !response.body) {
        throw new Error(`HTTP ${response.status} for ${asset.url}`)
      }
      await pipeline(Readable.fromWeb(response.body), createWriteStream(archive, { flags: 'wx' }))
      if (await sha256(archive) !== asset.sha256) throw new Error(`SHA-256 mismatch for ${asset.url}`)
      for (const [name, member] of Object.entries(asset.files)) {
        const path = join(files, name)
        if (member) extractMember(archive, member, path)
        else await copyFile(archive, path)
        await chmod(path, 0o755)
        checksums[name] = await sha256(path)
        assertPinned(name, checksums[name])
      }
    }
    await writeFile(join(files, stampName), JSON.stringify(checksums, null, 2) + '\n')
    try {
      await rename(files, bundle)
    }
    catch (error) {
      if (!await checkBundle()) throw error
    }
  }
  finally {
    if (dirname(stage) === bundleRoot && basename(stage).startsWith('.prepare-')) {
      await rm(stage, { recursive: true, force: true })
    }
  }
}

if (!await checkBundle()) await prepare()
console.log(bundle)
