import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash, generateKeyPairSync, verify } from 'node:crypto'
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { writeManifests } from './packaging/winget.mjs'
import { setupStrings } from './packaging/setup-strings.mjs'
import { signUpdate } from './windows-update.mjs'

const root = fileURLToPath(new URL('.', import.meta.url))

test('beta cannot bundle third-party engines in an offline installer', async () => {
  const cargo = await readFile(join(root, 'Cargo.toml'), 'utf8')
  if (!/^version = "[^"]+-beta\./m.test(cargo)) return
  const result = spawnSync(process.execPath, ['package-preview.mjs', 'unused'], { cwd: root, encoding: 'utf8' })
  assert.notEqual(result.status, 0)
  assert.match(result.stderr, /Use package-desktop\.mjs/)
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

for (const target of ['win32-x64', 'linux-x64', 'darwin-arm64']) {
  test(`${target} rejects a modified engine even when the local checksum file agrees`, async () => {
    const lock = JSON.parse(await readFile(join(root, 'runtime-lock.json'), 'utf8'))
    const assets = lock.targets[target]
    const digests = target === 'win32-x64' ? lock.windowsExecutableSha256 : lock.unixExecutableSha256[target]
    const names = assets.flatMap(asset => Object.keys(asset.files))
    assert.deepEqual(Object.keys(digests).sort(), [...names].sort())
    for (const name of names) assert.match(digests[name], /^[0-9a-f]{64}$/)
    const hash = data => createHash('sha256').update(data).digest('hex')
    const dir = await mkdtemp(join(tmpdir(), 'olzi-engine-check-'))
    try {
      const cache = join(dir, target + '-' + hash(JSON.stringify(assets)).slice(0, 16))
      await mkdir(cache)
      const name = names[0]
      await writeFile(join(cache, name), 'fixture')
      await writeFile(join(cache, 'SHA256.json'), JSON.stringify({ [name]: hash('fixture') }))
      const child = spawnSync(process.execPath, ['prepare-engines.mjs', target], {
        cwd: root, encoding: 'utf8', timeout: 10000,
        env: { ...process.env, OLZI_MEDIA_ENGINES_DIR: dir },
      })
      assert.notEqual(child.status, 0)
      assert.match(child.stderr, /does not match the repository digest/)
    }
    finally {
      await rm(dir, { recursive: true, force: true })
    }
  })
}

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
    const beta = '1.2.3-beta.2'
    await signUpdate(file, beta, false, url.replaceAll('1.2.3', beta))
    const betaManifest = JSON.parse(await readFile(file + '.update.json', 'utf8'))
    assert.equal(JSON.parse(betaManifest.payload).channel, 'beta')
    await assert.rejects(signUpdate(file, '1.2.3-beta.0', false, url.replaceAll('1.2.3', '1.2.3-beta.0')), /Invalid release/)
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

test('the seven settings translations and Windows shell resources are complete', async () => {
  const labels = JSON.parse(await readFile(join(root, 'packaging/languages.json'), 'utf8'))
  assert.deepEqual(Object.keys(labels).sort(), ['de', 'en', 'es', 'fr', 'id', 'it', 'pt'])
  for (const language of Object.values(labels)) {
    assert.deepEqual(Object.keys(language).sort(), Object.keys(labels.en).sort())
    for (const value of Object.values(language)) assert.ok(value.trim())
  }
  const icon = await readFile(join(root, 'packaging/olzi.ico'))
  assert.equal(icon.readUInt16LE(2), 1)
  const sizes = Array.from({ length: icon.readUInt16LE(4) }, (_, index) => {
    const start = 6 + 16 * index
    assert.ok(icon.readUInt32LE(start + 12) + icon.readUInt32LE(start + 8) <= icon.length)
    return icon[start] || 256
  })
  assert.deepEqual(sizes, [16, 20, 24, 32, 40, 48, 64, 128, 256])
  const script = await readFile(join(root, 'packaging/windows.nsi'), 'utf8')
  const strings = setupStrings(labels)
  for (const language of Object.values(labels)) {
    assert.match(language.loginWindows, /\bWindows\b/)
    assert.ok(!language.login.includes('Windows'))
    for (const field of ['channel', 'stable', 'beta', 'loginWindows', 'update', 'setupHint', 'mcp', 'mcpHint']) {
      assert.ok(strings.includes('"' + language[field] + '"'))
    }
  }
  assert.ok(strings.includes('LangString Setup_login ${LANG_FRENCH} "Démarrer avec Windows"'))
  assert.throws(() => setupStrings({ ...labels, en: { ...labels.en, beta: '$0' } }))
  assert.match(script, /Page custom PreferencesPage PreferencesLeave[\s\S]+MUI_PAGE_INSTFILES/)
  assert.doesNotMatch(script, /ExecWait .*settings/i)
  assert.doesNotMatch(script, /File .*olzi-media-settings\.exe|SETTINGS_ONLY/)
})

test('only confirmed Windows installs apply user choices, with stable defaults', async () => {
  const script = await readFile(join(root, 'packaging/windows.nsi'), 'utf8')
  const section = name => script.split('Function ' + name)[1].split('FunctionEnd')[0]
  const page = section('PreferencesPage')
  const save = section('SavePreferences')
  assert.match(page, /StrCpy \$Login 1\s+StrCpy \$AutoUpdate 1\s+StrCpy \$BetaUpdates 0/)
  assert.match(page, /EnableWindow \$UpdateBox 0/)
  assert.doesNotMatch(page, /WriteReg|DeleteReg/)
  assert.match(save, /\$Confirmed != 1[\s\S]+\$Automatic == 1\s+Return/)
  assert.match(save, /!ifdef SIGNED_UPDATES\s+WriteRegDWORD .*"AutoUpdate"/)
  assert.match(page, /StrCpy \$McpEnabled 0/)
  assert.match(section('PreferencesLeave'), /NSD_GetState\} \$McpBox \$McpEnabled/)
  assert.match(script, /MUI_FINISHPAGE_RUN_FUNCTION LaunchHelper/)
  assert.match(section('LaunchHelper'), /\$Confirmed == 1[\s\S]*\$Automatic != 1[\s\S]*\$PreviousMcp == 0[\s\S]*\$McpEnabled == 1[\s\S]*--mcp-setup/)
  assert.equal(script.match(/--mcp-setup/g)?.length, 1)
  for (const key of ['AutoUpdate', 'BetaUpdates', 'McpEnabled']) {
    assert.ok(page.includes('ReadRegDWORD $0 HKCU "${PREFS}" "' + key + '"'))
    assert.ok(save.includes('WriteRegDWORD HKCU "${PREFS}" "' + key + '" $' + key))
  }
  assert.doesNotMatch(save, /CheckHours|Language/)
})

test('Windows setup checks the installed companion before progress and again before replacement', async () => {
  const script = (await readFile(join(root, 'packaging/windows.nsi'), 'utf8')).replaceAll('\r', '')
  const guard = script.split('Function CheckCompanion\n')[1].split('FunctionEnd')[0]
  const leave = script.split('Function PreferencesLeave\n')[1].split('FunctionEnd')[0]
  const install = script.split('\nSection\n')[1].split('SectionEnd')[0]
  assert.match(leave, /Call CheckCompanion\s+StrCpy \$Confirmed 1/)
  assert.match(guard, /ExecWait '"\$PLUGINSDIR\\olzi-media-helper\.exe" --prepare-install "\$INSTDIR\\olzi-media-helper\.exe" \$\{BACKGROUND\}'/)
  assert.match(guard, /\$0 == 10\s+MessageBox MB_RETRYCANCEL.*\$\(Working\).*IDRETRY retry/)
  assert.match(guard, /\$0 == 12\s+MessageBox MB_RETRYCANCEL.*\$\(Setup_updateMcp\).*IDRETRY retry/)
  assert.match(install, /Call BeginReplacement\s+Call CheckCompanion/)
  assert.match(guard, /\$PreviousMcp == 1[\s\S]*\$McpEnabled == 1[\s\S]*StrCpy \$KeepLegacy 1/)
  assert.match(install, /Call PreserveLegacySession\s+Goto installed/)
  assert.match(guard, /MessageBox MB_RETRYCANCEL.*\$\(InUse\).*IDRETRY retry/)
  assert.doesNotMatch(guard, /taskkill|TerminateProcess|--prepare-engines/i)
  assert.match(install, /\$Confirmed != 1\s+Call CheckCompanion[\s\S]*--prepare-engines[\s\S]*Call CheckCompanion[\s\S]*File "\$\{PACKAGE_PAYLOAD\}\\olzi-media-helper\.exe"/)
  for (const key of ['Working', 'InUse']) {
    const locales = script.split('\n').filter(line => line.startsWith('LangString ' + key + ' ')).map(line => line.split(' ')[2])
    assert.equal(new Set(locales).size, 7)
  }
})

test('WinGet only accepts an immutable stable release with the exact x64 installer', async () => {
  const name = 'olzi-media-helper-1.0.0-win32-x64.exe'
  const asset = {
    name, state: 'uploaded', digest: 'sha256:' + 'a'.repeat(64),
    browser_download_url: 'https://github.com/OlziYT/olzi-media-helper/releases/download/v1.0.0/' + name,
  }
  const release = { tag_name: 'v1.0.0', draft: false, prerelease: false, immutable: true, assets: [asset] }
  const dir = await mkdtemp(join(tmpdir(), 'olzi-winget-'))
  try {
    for (const change of [{ draft: true }, { prerelease: true }, { immutable: false }, { tag_name: 'v1.0.0-beta.3' }]) {
      await assert.rejects(writeManifests({ ...release, ...change }, dir), /immutable stable/)
    }
    for (const assets of [[], [asset, asset], [{ ...asset, digest: '' }], [{ ...asset, browser_download_url: 'https://example.org' }]]) {
      await assert.rejects(writeManifests({ ...release, assets }, dir), /invalid Windows asset/)
    }
    const folder = await writeManifests(release, dir)
    const yaml = await readFile(join(folder, 'OlziYT.MediaHelper.installer.yaml'), 'utf8')
    assert.ok(yaml.includes('InstallerSha256: ' + 'A'.repeat(64)))
    assert.ok(yaml.includes('InstallerUrl: ' + asset.browser_download_url))
  }
  finally {
    await rm(dir, { recursive: true, force: true })
  }
})
