import { execFileSync } from 'node:child_process'
import { copyFile, mkdir, readdir, writeFile } from 'node:fs/promises'
import { dirname, join } from 'node:path'

const platform = `${process.platform}-${process.arch}`
if (!['linux-x64', 'darwin-arm64'].includes(platform)) throw new Error('Unsupported beta target')

const host = execFileSync('rustc', ['-vV'], { encoding: 'utf8' }).match(/^host: (.+)$/m)?.[1]
if (!host) throw new Error('Missing Rust target')
const metadata = JSON.parse(execFileSync('cargo', [
  'metadata', '--locked', '--offline', '--format-version', '1', '--filter-platform', host,
], { encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 }))
const root = metadata.packages.find(pkg => pkg.id === metadata.resolve.root)
if (root?.name !== 'olzi-media-helper' || !/^0\.3\.1-beta\.[1-9]\d*$/.test(root.version)) {
  throw new Error('Expected a 0.3.1 beta')
}

const name = `${root.name}-${root.version}-${platform}`
await mkdir(name)
for (const file of ['LICENSE', 'NOTICE.md', 'BETA.md', 'SECURITY.md', 'Cargo.toml', 'Cargo.lock', 'runtime-lock.json', 'prepare-engines.mjs', 'smoke-test.mjs']) {
  await copyFile(file, join(name, file))
}
const binary = join('target', 'release', root.name)
await mkdir(join(name, 'target', 'release'), { recursive: true })
await copyFile(binary, join(name, binary))
await mkdir(join(name, 'fixtures'))
for (const tool of ['yt-dlp', 'deno', 'ffmpeg', 'ffprobe']) {
  await writeFile(join(name, 'fixtures', tool), '')
}

// Include the actual notices from the exact crates used for this target.
const credits = ['# Rust dependencies', '', 'Each unmodified dependency has its own terms. Source downloads are linked below.', '']
for (const pkg of metadata.packages) {
  if (pkg.id === root.id) continue
  if (pkg.source !== 'registry+https://github.com/rust-lang/crates.io-index') throw new Error('Unexpected crate source')
  const dir = dirname(pkg.manifest_path)
  const files = (await readdir(dir, { withFileTypes: true }))
    .filter(file => file.isFile() && /^(licen[cs]e|copying|notice)/i.test(file.name))
  if (!files.length) throw new Error(`Missing license for ${pkg.name}`)
  const id = `${pkg.name}-${pkg.version}`
  const dest = join(name, 'licenses', id)
  await mkdir(dest, { recursive: true })
  for (const file of files) await copyFile(join(dir, file.name), join(dest, file.name))
  credits.push(`- [${id}](licenses/${id}/) · ${pkg.license} · [Source](https://crates.io/api/v1/crates/${pkg.name}/${pkg.version}/download)`)
}
await writeFile(join(name, 'THIRD-PARTY.md'), credits.join('\n') + '\n')
execFileSync('tar', ['-czf', name + '.tar.gz', name])
