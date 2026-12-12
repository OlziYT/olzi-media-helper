import { appendFile, readFile } from 'node:fs/promises'

const { versions } = JSON.parse(await readFile(new URL('./runtime-lock.json', import.meta.url), 'utf8'))
const api = 'https://api.github.com/repos'
const headers = { Accept: 'application/vnd.github+json' }
if (process.env.GITHUB_TOKEN) headers.Authorization = `Bearer ${process.env.GITHUB_TOKEN}`

async function github(repository, path) {
  const response = await fetch(`${api}/${repository}/${path}`, { headers, signal: AbortSignal.timeout(30_000) })
  if (!response.ok) throw new Error(`${repository}: HTTP ${response.status}`)
  return response.json()
}

function compare(left, right) {
  const parse = version => version.replace(/^[nv]/, '').split('.').map(Number)
  const a = parse(left)
  const b = parse(right)
  for (let index = 0; index < 3; index += 1) {
    const difference = (a[index] ?? 0) - (b[index] ?? 0)
    if (difference) return difference
  }
  return 0
}

const sources = [
  { engine: 'yt-dlp', latest: () => github('yt-dlp/yt-dlp', 'releases/latest'), security: 'https://github.com/yt-dlp/yt-dlp/security/advisories' },
  { engine: 'deno', latest: () => github('denoland/deno', 'releases/latest'), security: 'https://github.com/denoland/deno/security/advisories' },
  {
    engine: 'ffmpeg',
    async latest() {
      const tags = await github('FFmpeg/FFmpeg', 'tags?per_page=100')
      const tag = tags.map(tag => tag.name).filter(name => /^n\d+\.\d+(?:\.\d+)?$/.test(name)).sort(compare).at(-1)
      return { tag_name: tag, html_url: 'https://ffmpeg.org/download.html' }
    },
    security: 'https://ffmpeg.org/security.html',
  },
]

const results = await Promise.allSettled(sources.map(async ({ engine, latest, security }) => {
  const { tag_name: tag, html_url: url } = await latest()
  if (typeof tag !== 'string' || !/^[nv]?\d+\.\d+(?:\.\d+)?$/.test(tag)) {
    throw new Error(`${engine}: unexpected stable version`)
  }
  const available = compare(tag, versions[engine]) > 0
  if (available && process.env.GITHUB_ACTIONS === 'true') {
    console.log(`::warning file=native/media-helper/runtime-lock.json,title=Mise à jour de ${engine}::Version ${tag} disponible. Vérifier les avis de sécurité et tester le paquet avant diffusion.`)
  }
  return `| ${engine} | ${versions[engine]} | [${tag}](${url}) | ${available ? 'À examiner' : 'Aucune version plus récente'} | [Avis](${security}) |`
}))

const rows = results.map((result, index) => {
  if (result.status === 'fulfilled') return result.value
  console.error(result.reason.message)
  const { engine, security } = sources[index]
  return `| ${engine} | ${versions[engine]} | — | Vérification indisponible | [Avis](${security}) |`
})
const report = [
  '## Versions des moteurs média',
  '',
  '| Moteur | Version épinglée | Dernière stable | Statut | Sécurité |',
  '| --- | --- | --- | --- | --- |',
  ...rows,
  '',
].join('\n')
console.log(report)
if (process.env.GITHUB_STEP_SUMMARY) await appendFile(process.env.GITHUB_STEP_SUMMARY, report)
if (results.some(result => result.status === 'rejected')) process.exitCode = 1
