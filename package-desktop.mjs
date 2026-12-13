import { execFileSync } from 'node:child_process'
import { copyFile, mkdir, readdir, readFile, writeFile } from 'node:fs/promises'
import { dirname, join, resolve } from 'node:path'
import { setupStrings } from './packaging/setup-strings.mjs'

const platform = `${process.platform}-${process.arch}`
const windows = platform === 'win32-x64'
if (!['win32-x64', 'linux-x64', 'darwin-arm64'].includes(platform)) throw new Error('Unsupported desktop target')

const host = execFileSync('rustc', ['-vV'], { encoding: 'utf8' }).match(/^host: (.+)$/m)?.[1]
if (!host) throw new Error('Missing Rust target')
const metadata = JSON.parse(execFileSync('cargo', [
  'metadata', '--locked', '--offline', '--format-version', '1', '--filter-platform', host,
], { encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 }))
const apache = metadata.packages.find(pkg => pkg.name === 'serde')
const root = metadata.packages.find(pkg => pkg.id === metadata.resolve.root)
if (root?.name !== 'olzi-media-helper' || !/^\d+\.\d+\.\d+(?:-beta\.[1-9]\d*)?$/.test(root.version)) {
  throw new Error('Invalid desktop version')
}

const preview = root.version.includes('-beta.')
const name = `${root.name}-${root.version}-${platform}`
await mkdir(name)
for (const file of ['LICENSE', 'NOTICE.md', 'SETUP.md', 'SECURITY.md', 'Cargo.toml', 'Cargo.lock', 'runtime-lock.json', 'prepare-engines.mjs', 'smoke-test.mjs']) {
  await copyFile(file, join(name, file))
}
if (!windows) {
  const binary = join('target', 'release', root.name)
  await mkdir(join(name, 'target', 'release'), { recursive: true })
  await copyFile(binary, join(name, binary))
  await mkdir(join(name, 'fixtures'))
  for (const tool of ['yt-dlp', 'deno', 'ffmpeg', 'ffprobe']) {
    await writeFile(join(name, 'fixtures', tool), '')
  }

  // Both launchers use the binary from this archive and only fixed actions.
  for (const [label, flag] of [['Settings', '--settings-preview'], ['Start', '--desktop-preview']]) {
    const action = preview ? flag : flag.replace('-preview', '')
    const script = join(name, label + (process.platform === 'darwin' ? '.command' : '.sh'))
    await writeFile(script, `#!/bin/sh
cd "$(dirname "$0")" || exit 1
exec ./target/release/olzi-media-helper ${action}
`, { mode: 0o755 })
  }
}

// Include the actual notices from the exact crates used for this target.
const notices = []
const credits = ['# Rust dependencies', '', 'Each unmodified dependency has its own terms. Source downloads are linked below.', '']
for (const pkg of metadata.packages) {
  if (pkg.id === root.id) continue
  if (pkg.source !== 'registry+https://github.com/rust-lang/crates.io-index') throw new Error('Unexpected crate source')
  const dir = dirname(pkg.manifest_path)
  const files = (await readdir(dir, { withFileTypes: true }))
    .filter(file => file.isFile() && /^(licen[cs]e|copying|notice)/i.test(file.name))

  const id = `${pkg.name}-${pkg.version}`
  const dest = join(name, 'licenses', id)
  await mkdir(dest, { recursive: true })
  for (const file of files) await copyFile(join(dir, file.name), join(dest, file.name))
  // Some workspace crates distribute their licenses at the upstream repository
  // root only. Include the applicable text offline and fail on unknown cases.
  if (!files.length) {
    if (pkg.license?.includes('Apache-2.0') && apache) {
      await copyFile(join(dirname(apache.manifest_path), 'LICENSE-APACHE'), join(dest, 'LICENSE-APACHE'))
    }
    else if (pkg.license === 'MIT' && ['https://github.com/madsmtm/objc2', 'http://github.com/SSheldon/rust-dispatch'].includes(pkg.repository)) {
      await copyFile('packaging/apple-mit.txt', join(dest, 'LICENSE-MIT'))
    }
    else if (pkg.name === 'clipboard-win' && pkg.license === 'BSL-1.0') {
      await copyFile('packaging/clipboard-win-bsl.txt', join(dest, 'LICENSE'))
    }
    else if (pkg.name === 'ksni' && pkg.license === 'Unlicense') {
      await copyFile('packaging/ksni-unlicense.txt', join(dest, 'UNLICENSE'))
    }
    else throw new Error(`Missing license for ${pkg.name}`)
  }
  if (pkg.name === 'epaint_default_fonts') {
    for (const file of await readdir(join(dir, 'fonts'))) {
      if (file.endsWith('.txt')) await copyFile(join(dir, 'fonts', file), join(dest, file))
    }
  }
  if (windows) {
    notices.push(id + ' · ' + pkg.license)
    for (const file of await readdir(dest)) {
      notices.push(await readFile(join(dest, file), 'utf8'))
    }
  }
  credits.push(`- [${id}](licenses/${id}/) · ${pkg.license} · [Source](https://crates.io/api/v1/crates/${pkg.name}/${pkg.version}/download)`)
}
await writeFile(join(name, 'THIRD-PARTY.md'), credits.join('\n') + '\n')
if (windows) {
  const labels = JSON.parse(await readFile('packaging/languages.json', 'utf8'))
  await writeFile(join(name, 'options.nsh'), setupStrings(labels))
  await writeFile(join(name, 'THIRD-PARTY.txt'), notices.join('\r\n\r\n'))
  await copyFile('target/release/olzi-media-helper.exe', join(name, 'olzi-media-helper.exe'))
  const capability = execFileSync(resolve(name, 'olzi-media-helper.exe'), [
    '--update-capability', ...(preview ? ['--preview'] : []),
  ], { encoding: 'utf8', windowsHide: true }).trim()
  if (!['signed', 'disabled'].includes(capability)) throw new Error('Unknown update capability')
  execFileSync('makensis', [
    '/V2', '/DONLINE_SETUP',
    ...(preview ? ['/DLOCAL_PREVIEW'] : []),
    ...(capability === 'signed' ? ['/DSIGNED_UPDATES'] : []),
    '/DPACKAGE_PAYLOAD=' + resolve(name),
    '/DPACKAGE_VERSION=' + root.version,
    '/DPACKAGE_OUTPUT=' + resolve(name + '.exe'),
    resolve('packaging/windows.nsi'),
  ], { stdio: 'inherit' })
}
else {
  execFileSync('tar', ['-czf', name + '.tar.gz', name])
}
