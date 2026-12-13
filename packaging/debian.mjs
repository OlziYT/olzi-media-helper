import { execFileSync } from 'node:child_process'
import { copyFile, mkdir, symlink, writeFile } from 'node:fs/promises'
import { join, relative } from 'node:path'

export async function buildDeb({ stage, artifact, version, payload, preview }) {
  if (process.platform !== 'linux' || process.arch !== 'x64') throw new Error('Expected Linux x64')
  if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error('Expected a numeric package version')
  const executable = 'olzi-media-helper'
  const lib = join(stage, 'usr', 'lib', 'olzi-media-helper')
  const bin = join(stage, 'usr', 'bin')
  const applications = join(stage, 'usr', 'share', 'applications')
  const control = join(stage, 'DEBIAN')
  for (const directory of [lib, bin, applications, control]) await mkdir(directory, { recursive: true })
  await payload(lib)
  const docs = join(stage, 'usr/share/doc', executable)
  await mkdir(docs, { recursive: true })
  await copyFile(new URL('../LICENSE', import.meta.url), join(docs, 'copyright'))
  await symlink(relative(bin, join(lib, executable)), join(bin, executable))
  await writeFile(join(control, 'control'), [
    'Package: olzi-media-helper',
    `Version: ${version}${preview ? '~preview1' : ''}`,
    'Section: video',
    'Priority: optional',
    'Architecture: amd64',
    'Depends: libc6 (>= 2.39), libgcc-s1, libgl1, libx11-6, libxkbcommon0, xdg-utils, ca-certificates, curl, unzip',
    'Maintainer: OlziYT <90570808+OlziYT@users.noreply.github.com>',
    'Description: Desktop companion for the olzi media downloads tool',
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
  execFileSync('dpkg-deb', ['-Zxz', '-z2', '--root-owner-group', '--build', stage, artifact], { stdio: 'inherit' })
}
