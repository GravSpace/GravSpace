// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { createAgent } from '@ui-sdk/react/agent'
import { afterEach, describe, expect, test, vi } from 'vitest'
import { GlobalSearchDialog } from '../components/GlobalSearchDialog'
import { NotFound } from '../components/NotFound'

const mockNavigate = vi.fn()

vi.mock('@tanstack/react-router', () => ({
  Link: ({ children, to, ...rest }: any) => (
    <a href={to} {...rest}>
      {children}
    </a>
  ),
  useNavigate: () => mockNavigate,
  useRouterState: () => ({ location: { pathname: '/admin/missing-bucket' } }),
}))

vi.mock('../hooks/useAuth', () => ({
  useAuth: () => ({ authState: { isAuthenticated: true } }),
}))

declare global {
  var __UI_SDK_STRICT__: boolean | undefined
}
globalThis.__UI_SDK_STRICT__ = true

HTMLElement.prototype.showPopover = function () {}
HTMLElement.prototype.hidePopover = function () {}
Element.prototype.getAnimations = () => []
Element.prototype.scrollIntoView = function () {}
Element.prototype.checkVisibility = () => true
Element.prototype.getClientRects = () => [] as unknown as DOMRectList
document.elementFromPoint = () => null
document.elementsFromPoint = () => []
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
}
document.head.append(
  Object.assign(document.createElement('style'), {
    textContent: '[popover] { display: block !important }',
  }),
)

afterEach(() => {
  cleanup()
  mockNavigate.mockReset()
  vi.restoreAllMocks()
})

const agent = createAgent()

describe('NotFound and GlobalSearchDialog', () => {
  test('NotFound renders crisp 404 card, current path, and navigates to dashboard', async () => {
    render(<NotFound />)

    expect(screen.getByText('HTTP 404')).toBeTruthy()
    expect(screen.getByText('/admin/missing-bucket')).toBeTruthy()

    const result = await agent.act({
      steps: [{ ref: 'Back to dashboard', action: 'press' }],
    })
    expect(result.ok, result.error?.message).toBe(true)
    expect(mockNavigate).toHaveBeenCalledWith({ to: '/admin/dashboard' })
  })

  test('GlobalSearchDialog queries search endpoint and navigates when selecting hit', async () => {
    const authFetch = vi.fn().mockResolvedValue({
      ok: true,
      json: async () => [{ Bucket: 'backups', Key: '2026/archive.tar.gz', Size: 2048 }],
    })
    const onOpenChange = vi.fn()

    render(
      <GlobalSearchDialog
        open
        onOpenChange={onOpenChange}
        authFetch={authFetch}
        apiBase="/api"
      />,
    )

    const result = await agent.act({
      steps: [{ ref: 'Search objects across all S3 buckets', action: 'setValue', args: ['archive'] }],
    })
    expect(result.ok, result.error?.message).toBe(true)

    await waitFor(() => {
      expect(authFetch).toHaveBeenCalledWith('/api/admin/search?q=archive')
    })

    const hit = await screen.findByRole('button', { name: /archive\.tar\.gz/i })
    expect(hit.textContent).toContain('2.00 KB')
    fireEvent.click(hit)

    expect(onOpenChange).toHaveBeenCalledWith(false)
    expect(mockNavigate).toHaveBeenCalledWith({
      to: '/admin/buckets/backups',
      search: { prefix: '2026/' },
    })
  })
})
