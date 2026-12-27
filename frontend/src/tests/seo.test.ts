import { describe, expect, it } from 'vitest'
import {
  buildRobotsTxt,
  buildSitemapXml,
  isIndexablePath,
  shouldSetNoIndexHeader,
} from '../lib/seo'

describe('seo helpers', () => {
  it('allows indexing only for public front pages', () => {
    expect(isIndexablePath('/')).toBe(true)
    expect(isIndexablePath('/privacy')).toBe(true)
    expect(isIndexablePath('/privacy/')).toBe(true)
    expect(isIndexablePath('/terms')).toBe(true)

    expect(isIndexablePath('/login')).toBe(false)
    expect(isIndexablePath('/admin')).toBe(false)
    expect(isIndexablePath('/admin/dashboard')).toBe(false)
    expect(isIndexablePath('/admin/buckets/demo')).toBe(false)
    expect(isIndexablePath('/api/login')).toBe(false)
    expect(isIndexablePath('/s3/bucket/key')).toBe(false)
  })

  it('sets X-Robots-Tag on non-public paths and skips public pages and static assets', () => {
    expect(shouldSetNoIndexHeader('/')).toBe(false)
    expect(shouldSetNoIndexHeader('/privacy')).toBe(false)
    expect(shouldSetNoIndexHeader('/terms')).toBe(false)
    expect(shouldSetNoIndexHeader('/robots.txt')).toBe(false)
    expect(shouldSetNoIndexHeader('/sitemap.xml')).toBe(false)
    expect(shouldSetNoIndexHeader('/assets/app.js')).toBe(false)
    expect(shouldSetNoIndexHeader('/brand/gravspace-mark.svg')).toBe(false)

    expect(shouldSetNoIndexHeader('/login')).toBe(true)
    expect(shouldSetNoIndexHeader('/admin/dashboard')).toBe(true)
    expect(shouldSetNoIndexHeader('/api/login')).toBe(true)
    expect(shouldSetNoIndexHeader('/s3/my-bucket/file.txt')).toBe(true)
    expect(shouldSetNoIndexHeader('/health')).toBe(true)
    expect(shouldSetNoIndexHeader('/unknown-page')).toBe(true)
  })

  it('generates robots.txt without disallowing login or admin', () => {
    const withoutSite = buildRobotsTxt(null)
    expect(withoutSite).toContain('Allow: /')
    expect(withoutSite).toContain('Disallow: /api/')
    expect(withoutSite).toContain('Disallow: /s3/')
    expect(withoutSite).not.toContain('Disallow: /login')
    expect(withoutSite).not.toContain('Disallow: /admin')
    expect(withoutSite).not.toContain('Sitemap:')

    const withSite = buildRobotsTxt('https://storage.example.com')
    expect(withSite).toContain('Sitemap: https://storage.example.com/sitemap.xml')
  })

  it('generates sitemap.xml containing only public routes', () => {
    const xml = buildSitemapXml('https://storage.example.com/')
    expect(xml).toContain('<loc>https://storage.example.com/</loc>')
    expect(xml).toContain('<loc>https://storage.example.com/privacy</loc>')
    expect(xml).toContain('<loc>https://storage.example.com/terms</loc>')
    expect(xml).not.toContain('/login')
    expect(xml).not.toContain('/admin')
  })
})
