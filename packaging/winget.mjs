import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { join } from 'node:path'

const id = 'OlziYT.MediaHelper'
const repo = 'https://github.com/OlziYT/olzi-media-helper'
const schema = '1.10.0'

export async function writeManifests(release, directory) {
  const tag = release.tag_name
  if (typeof tag !== 'string' || !/^v[1-9]\d*\.\d+\.\d+$/.test(tag)
    || release.draft !== false || release.prerelease !== false || release.immutable !== true) {
    throw new Error('Expected an immutable stable release')
  }
  const version = tag.slice(1)
  const name = `olzi-media-helper-${version}-win32-x64.exe`
  const url = `${repo}/releases/download/${tag}/${name}`
  const matches = release.assets.filter(asset => asset.name === name)
  const [asset] = matches
  if (matches.length !== 1 || asset.browser_download_url !== url || asset.state !== 'uploaded'
    || !/^sha256:[a-f0-9]{64}$/.test(asset.digest)) throw new Error('Missing or invalid Windows asset')
  const folder = join(directory, 'manifests/o/OlziYT/MediaHelper', version)
  await mkdir(folder, { recursive: true })
  async function manifest(type, suffix, fields) {
    const yaml = [
      `# yaml-language-server: $schema=https://aka.ms/winget-manifest.${type}.${schema}.schema.json`,
      `PackageIdentifier: ${id}`, `PackageVersion: ${version}`,
      ...fields, `ManifestType: ${type}`, `ManifestVersion: ${schema}`, '',
    ]
    await writeFile(join(folder, id + suffix + '.yaml'), yaml.join('\n'), { flag: 'wx' })
  }
  await manifest('version', '', ['DefaultLocale: en-US'])
  await manifest('defaultLocale', '.locale.en-US', [
    'PackageLocale: en-US', 'Publisher: OlziYT', 'PackageName: olzi Media Helper',
    'License: Proprietary', `LicenseUrl: ${repo}/blob/${tag}/LICENSE`, `PackageUrl: ${repo}`,
    'ShortDescription: Local desktop companion for the olzi media downloads tool.',
  ])
  await manifest('installer', '.installer', [
    'InstallerType: nullsoft', 'Scope: user', 'UpgradeBehavior: install',
    'InstallerSwitches:', '  Silent: /S', '  SilentWithProgress: /S',
    'AppsAndFeaturesEntries:', '  - DisplayName: olzi Media Helper', '    Publisher: OlziYT',
    'Installers:', '  - Architecture: x64', `    InstallerUrl: ${url}`,
    `    InstallerSha256: ${asset.digest.slice(7).toUpperCase()}`,
  ])
  return folder
}

if (import.meta.main) {
  const event = JSON.parse(await readFile(process.env.GITHUB_EVENT_PATH, 'utf8'))
  console.log(await writeManifests(event.release, 'winget-review'))
}
