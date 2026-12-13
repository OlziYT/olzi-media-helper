import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { copyFile, mkdir, mkdtemp, readFile, realpath, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { buildDeb } from './debian.mjs'

// Disposable fixture only. No engines, no system installation and no upload.
const dir = await mkdtemp(join(tmpdir(), 'olzi-deb-'))
try {
  const name = 'olzi-media-helper'
  const stage = join(dir, 'stage')
  const artifact = join(dir, 'fixture.deb')
  await mkdir(stage, { mode: 0o755 })
  await buildDeb({
    stage, artifact, version: '0.0.0', preview: true,
    async payload(lib) {
      await copyFile(join('target/release', name), join(lib, name))
      await mkdir(join(lib, 'engines'))
      for (const engine of ['yt-dlp', 'deno', 'ffmpeg', 'ffprobe']) {
        await writeFile(join(lib, 'engines', engine), '')
      }
    },
  })
  const field = key => execFileSync('dpkg-deb', ['-f', artifact, key], { encoding: 'utf8' }).trim()
  assert.equal(field('Package'), name)
  assert.equal(field('Architecture'), 'amd64')
  assert.equal(field('Version'), '0.0.0~preview1')
  const root = join(dir, 'unpacked/usr')
  execFileSync('dpkg-deb', ['-x', artifact, join(dir, 'unpacked')])
  const binary = join(root, 'bin', name)
  const lib = join(root, 'lib', name)
  assert.equal(await realpath(binary), await realpath(join(lib, name)))
  const launcher = await readFile(join(root, 'share/applications/dev.olzi.MediaHelper.desktop'), 'utf8')
  assert.match(launcher, /^Exec=\/usr\/bin\/olzi-media-helper --desktop$/m)
  execFileSync(process.execPath, ['smoke-test.mjs', join(lib, 'engines'), binary], { stdio: 'inherit' })
}
finally {
  await rm(dir, { recursive: true, force: true })
}
