import { createFileRoute } from '@tanstack/react-router'
import { buildRobotsTxt, getConfiguredSiteUrl } from '../lib/seo'

export const Route = createFileRoute('/robots.txt')({
  server: {
    handlers: {
      GET: () =>
        new Response(buildRobotsTxt(getConfiguredSiteUrl()), {
          status: 200,
          headers: {
            'Content-Type': 'text/plain; charset=utf-8',
            'Cache-Control': 'public, max-age=3600',
          },
        }),
    },
  },
})
