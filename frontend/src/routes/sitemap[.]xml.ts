import { createFileRoute } from '@tanstack/react-router'
import { buildSitemapXml, resolveSiteBaseUrl } from '../lib/seo'

export const Route = createFileRoute('/sitemap.xml')({
  server: {
    handlers: {
      GET: ({ request }) =>
        new Response(buildSitemapXml(resolveSiteBaseUrl(request)), {
          status: 200,
          headers: {
            'Content-Type': 'application/xml; charset=utf-8',
            'Cache-Control': 'public, max-age=3600',
          },
        }),
    },
  },
})
