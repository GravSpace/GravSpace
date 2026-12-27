import { createCsrfMiddleware, createMiddleware, createStart } from '@tanstack/react-start'
import { ROBOTS_NOINDEX_NOFOLLOW, shouldSetNoIndexHeader } from './lib/seo'

const NULL_BODY_STATUSES = new Set([101, 204, 205, 304])

const csrfMiddleware = createCsrfMiddleware({
  filter: (ctx) => ctx.handlerType === 'serverFn',
})

const robotsHeaderMiddleware = createMiddleware({ type: 'request' }).server(
  async ({ pathname, next }) => {
    const result = await next()
    if (!shouldSetNoIndexHeader(pathname)) return result
    if (result.response.headers.has('x-robots-tag')) return result

    const headers = new Headers(result.response.headers)
    headers.set('X-Robots-Tag', ROBOTS_NOINDEX_NOFOLLOW)
    const body = NULL_BODY_STATUSES.has(result.response.status) ? null : result.response.body

    return {
      ...result,
      response: new Response(body, {
        status: result.response.status,
        statusText: result.response.statusText,
        headers,
      }),
    }
  },
)

export const startInstance = createStart(() => ({
  // Preserve default CSRF protection because defining startInstance overrides Start's default middleware list.
  requestMiddleware: [csrfMiddleware, robotsHeaderMiddleware],
}))
