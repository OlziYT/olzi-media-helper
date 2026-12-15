// Reuse the companion's reviewed translations in the Windows wizard.
const locales = {
  en: 'ENGLISH', fr: 'FRENCH', es: 'SPANISH', pt: 'PORTUGUESE',
  it: 'ITALIAN', de: 'GERMAN', id: 'INDONESIAN',
}
const fields = [
  'settings', 'setupHint', 'login', 'loginHint', 'update', 'updateHint',
  'unavailable', 'channel', 'stable', 'beta', 'stableHint', 'betaHint', 'mcp', 'mcpHint', 'updateMcp',
]

export function setupStrings(labels) {
  const lines = []
  for (const [locale, language] of Object.entries(locales)) {
    for (const field of fields) {
      const text = labels[locale]?.[field === 'login' ? 'loginWindows' : field]
      if (!text?.trim() || /["$\r\n\0]/.test(text)) {
        throw new Error(`Invalid installer translation: ${locale}.${field}`)
      }
      lines.push(`LangString Setup_${field} \${LANG_${language}} "${text}"`)
    }
  }
  return '\uFEFF' + lines.join('\r\n') + '\r\n'
}
