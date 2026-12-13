import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { createReadStream } from 'node:fs'
import { chmod, copyFile, mkdir, mkdtemp, readFile, rename, rm, symlink, writeFile } from 'node:fs/promises'
import { basename, dirname, join, relative, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { setupStrings } from './packaging/setup-strings.mjs'
import { signUpdate } from './windows-update.mjs'

const root = fileURLToPath(new URL('.', import.meta.url))
const { platform, arch } = process
const target = `${platform}-${arch}`
const local = process.argv.includes('--local')
const [engineDirectory, outputDirectory = join(root, 'dist')] = process.argv.slice(2).filter(arg => arg !== '--local')
if (local && target !== 'win32-x64') throw new Error('Local desktop preview requires Windows x64')
if (!engineDirectory) throw new Error('Usage: package-preview.mjs <engines-directory> [output-directory]')
if (!['linux-x64', 'win32-x64', 'darwin-arm64'].includes(target)) {
  throw new Error(`Unsupported packaging target: ${target}`)
}

const cargo = await readFile(join(root, 'Cargo.toml'), 'utf8')
const version = cargo.match(/^version = "(\d+\.\d+\.\d+(?:-beta\.\d+)?)"$/m)?.[1]
if (!version) throw new Error('Cannot read the package version')
if (version.includes('-')) throw new Error('Audit beta: installer packaging is suspended')

const suffix = platform === 'win32' ? '.exe' : ''
const executable = `olzi-media-helper${suffix}`
const engineNames = ['yt-dlp', 'deno', 'ffmpeg', 'ffprobe'].map(name => name + suffix)
const output = resolve(outputDirectory)
await mkdir(output, { recursive: true })
const stage = await mkdtemp(join(output, '.media-preview-'))

async function payload(directory) {
  await mkdir(join(directory, 'engines'), { recursive: true })
  await copyFile(join(root, 'target', 'release', executable), join(directory, executable))
  await chmod(join(directory, executable), 0o755)
  await copyFile(join(root, 'runtime-lock.json'), join(directory, 'runtime-lock.json'))
  const lock = JSON.parse(await readFile(join(directory, 'runtime-lock.json'), 'utf8'))
  for (const name of engineNames) {
    const destination = join(directory, 'engines', name)
    await copyFile(join(engineDirectory, name), destination)
    if (target === 'win32-x64') {
      const hash = createHash('sha256')
      for await (const chunk of createReadStream(destination)) hash.update(chunk)
      if (hash.digest('hex') !== lock.windowsExecutableSha256?.[name]) {
        throw new Error(`Refusing to package a Windows engine with an unexpected digest: ${name}`)
      }
    }
    await chmod(destination, 0o755)
  }
}

async function linux() {
  const lib = join(stage, 'usr', 'lib', 'olzi-media-helper')
  const bin = join(stage, 'usr', 'bin')
  const applications = join(stage, 'usr', 'share', 'applications')
  const control = join(stage, 'DEBIAN')
  for (const directory of [lib, bin, applications, control]) await mkdir(directory, { recursive: true })
  await payload(lib)
  await symlink(relative(bin, join(lib, executable)), join(bin, executable))
  await writeFile(join(control, 'control'), [
    'Package: olzi-media-helper',
    `Version: ${version}~preview1`,
    'Section: video',
    'Priority: optional',
    'Architecture: amd64',
    'Depends: xdg-utils',
    'Maintainer: olzi Super Duper Tool Box',
    'Description: Desktop companion for the olzi media downloads tool (preview)',
    '',
  ].join('\n'))
  await writeFile(join(applications, 'dev.olzi.MediaHelper.desktop'), [
    '[Desktop Entry]',
    'Type=Application',
    'Name=olzi Media Helper',
    'Exec=/usr/bin/olzi-media-helper --desktop',
    'Terminal=false',
    'Categories=AudioVideo;',
    'MimeType=x-scheme-handler/olzi-media;',
    '',
  ].join('\n'))
  execFileSync('dpkg-deb', ['--root-owner-group', '--build', stage, artifact], { stdio: 'inherit' })
}

async function mac() {
  const app = join(stage, 'olzi Media Helper.app')
  const contents = join(app, 'Contents')
  const macOS = join(contents, 'MacOS')
  await payload(macOS)
  await writeFile(join(macOS, 'launch'), '#!/bin/sh\nexec "$(dirname "$0")/olzi-media-helper" --desktop\n', { mode: 0o755 })
  await writeFile(join(contents, 'Info.plist'), `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "https://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleExecutable</key><string>launch</string>
  <key>CFBundleIdentifier</key><string>dev.olzi.MediaHelper</string>
  <key>CFBundleName</key><string>olzi Media Helper</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${version}</string>
  <key>CFBundleVersion</key><string>${version}</string>
  <key>LSUIElement</key><true/>
  <key>CFBundleURLTypes</key><array><dict>
    <key>CFBundleTypeRole</key><string>Viewer</string>
    <key>CFBundleURLName</key><string>dev.olzi.MediaHelper</string>
    <key>CFBundleURLSchemes</key><array><string>olzi-media</string></array>
  </dict></array>
</dict></plist>
`)
  await symlink('/Applications', join(stage, 'Applications'))
  execFileSync('hdiutil', ['create', '-ov', '-volname', 'olzi Media Helper Preview', '-srcfolder', stage, '-format', 'UDZO', artifact], { stdio: 'inherit' })
}

async function windows() {
  await payload(stage)
  const installer = join(stage, basename(artifact))
  const capability = execFileSync(join(stage, executable), [
    '--update-capability', ...(local ? ['--preview'] : []),
  ], { encoding: 'utf8', windowsHide: true }).trim()
  if (!['signed', 'disabled'].includes(capability)) throw new Error('Unknown update capability')
  const labels = JSON.parse(await readFile(join(root, 'packaging/languages.json'), 'utf8'))
  await writeFile(join(stage, 'options.nsh'), setupStrings(labels))
  const flags = [
    ...(capability === 'signed' ? ['/DSIGNED_UPDATES'] : []),
    ...(local ? ['/DLOCAL_PREVIEW'] : []),
    `/DPACKAGE_PAYLOAD=${stage}`,
    `/DPACKAGE_VERSION=${version}`,
  ]
  const script = join(root, 'packaging', 'windows.nsi')
  execFileSync('makensis', [...flags, `/DPACKAGE_OUTPUT=${installer}`, script], { stdio: 'inherit' })
  await rename(installer, artifact)
  if (local) {
    await writeFile(`${artifact}.version`, version)
    if (process.env.OLZI_PREVIEW_KEY) await signUpdate(artifact, version, true)
    else await rm(artifact + '.update.json', { force: true })
  }
}

const artifactExtension = { linux: 'deb', darwin: 'dmg', win32: 'exe' }
const artifact = join(output, local ? 'olzi-media-helper-local-win32-x64.exe' : `olzi-media-helper-${version}-preview-${target}.${artifactExtension[platform]}`)
try {
  await { linux, darwin: mac, win32: windows }[platform]()
  console.log(artifact)
}
finally {
  if (dirname(stage) === output && basename(stage).startsWith('.media-preview-')) {
    await rm(stage, { recursive: true, force: true })
  }
}
