export const INDEXABLE_PATHS = ['/', '/privacy', '/terms'] as const
export const ROBOTS_INDEX_FOLLOW = 'index, follow'
export const ROBOTS_NOINDEX_NOFOLLOW = 'noindex, nofollow'

const INDEXABLE_SET = new Set<string>(INDEXABLE_PATHS)

const PUBLIC_ASSET_PATHS = new Set([
  '/robots.txt',
  '/sitemap.xml',
  '/manifest.json',
  '/favicon.ico',
  '/favicon.svg',
  '/favicon-16x16.png',
  '/favicon-32x32.png',
  '/apple-touch-icon.png',
  '/icon-192.png',
  '/icon-512.png',
  '/maskable-512.png',
  '/logo.png',
])

const PUBLIC_ASSET_PREFIXES = ['/brand/', '/assets/'] as const

export function normalizePathname(pathname: string): string {
  const clean = pathname.split('?')[0]?.split('#')[0] || '/'
  if (clean.length > 1 && clean.endsWith('/')) {
    return clean.replace(/\/+$/, '') || '/'
  }
  return clean || '/'
}

export function isIndexablePath(pathname: string): boolean {
  return INDEXABLE_SET.has(normalizePathname(pathname))
}

export function isPublicAssetPath(pathname: string): boolean {
  const normalized = normalizePathname(pathname)
  if (PUBLIC_ASSET_PATHS.has(normalized)) return true
  return PUBLIC_ASSET_PREFIXES.some((prefix) => normalized.startsWith(prefix))
}

export function shouldSetNoIndexHeader(pathname: string): boolean {
  return !isIndexablePath(pathname) && !isPublicAssetPath(pathname)
}

export function getConfiguredSiteUrl(): string | null {
  const raw = (process.env['SITE_URL'] || process.env['VITE_SITE_URL'] || '').trim()
  if (!raw) return null
  try {
    const parsed = new URL(raw)
    if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') return null
    return parsed.origin
  } catch {
    return null
  }
}

export function resolveSiteBaseUrl(request: Request): string {
  const configured = getConfiguredSiteUrl()
  if (configured) return configured

  const forwardedHost = request.headers.get('x-forwarded-host')?.split(',')[0]?.trim()
  const host = forwardedHost || request.headers.get('host')?.trim()
  const forwardedProto = request.headers.get('x-forwarded-proto')?.split(',')[0]?.trim()
  if (host) {
    const proto = forwardedProto === 'https' || forwardedProto === 'http'
      ? forwardedProto
      : new URL(request.url).protocol.replace(/:$/, '')
    try {
      return new URL(`${proto}://${host}`).origin
    } catch {
      return new URL(request.url).origin
    }
  }
  return new URL(request.url).origin
}

export function buildRobotsTxt(siteUrl: string | null): string {
  // Keep /login and /admin/ crawlable so Googlebot can observe noindex, nofollow.
  const lines = [
    '# https://www.robotstxt.org/robotstxt.html',
    'User-agent: *',
    'Allow: /',
    'Disallow: /api/',
    'Disallow: /s3/',
    'Disallow: /_serverFn/',
  ]
  if (siteUrl) {
    lines.push('', `Sitemap: ${siteUrl}/sitemap.xml`)
  }
  return `${lines.join('\n')}\n`
}

export function buildSitemapXml(baseUrl: string): string {
  const origin = baseUrl.replace(/\/+$/, '')
  const entries = INDEXABLE_PATHS.map(
    (path) => `  <url>\n    <loc>${escapeXml(`${origin}${path}`)}</loc>\n  </url>`,
  ).join('\n')
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${entries}\n</urlset>\n`
}

function escapeXml(value: string): string {
  return value
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&apos;')
}
