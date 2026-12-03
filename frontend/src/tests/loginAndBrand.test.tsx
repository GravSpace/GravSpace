// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { createAgent } from '@ui-sdk/react/agent'
import { afterEach, describe, expect, test, vi } from 'vitest'
import { GravSpaceMark } from '../components/brand/GravSpaceMark'
import { LoginPanel } from '../components/brand/LoginPanel'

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
  vi.restoreAllMocks()
})

const agent = createAgent()

describe('GravSpaceMark and unslopped @ui-sdk/react LoginPanel', () => {
  test('GravSpaceMark renders accessible tile and transparent mark variants', () => {
    const { rerender } = render(<GravSpaceMark variant="tile" size={32} />)
    expect(screen.getByRole('img', { name: 'GravSpace' })).toBeTruthy()

    rerender(<GravSpaceMark variant="mark" size={24} title="GravSpace Emblem" />)
    expect(screen.getByRole('img', { name: 'GravSpace Emblem' })).toBeTruthy()
  })

  test('LoginPanel signs in via @ui-sdk/react controls and handles failed auth dialog', async () => {
    const onAuthenticate = vi
      .fn()
      .mockResolvedValueOnce(false)
      .mockResolvedValueOnce(true)
    const onAuthenticated = vi.fn()

    render(<LoginPanel onAuthenticate={onAuthenticate} onAuthenticated={onAuthenticated} />)

    const entries = agent
      .snapshot()
      .filter((entry) => !entry.offPage && entry.component !== 'more')
    for (const entry of entries) {
      expect(entry.label, `${entry.component} ${entry.ref} has no accessible name`).toBeTruthy()
    }

    const firstTry = await agent.act({
      steps: [
        { ref: 'Username or access key', action: 'setValue', args: ['admin'] },
        { ref: 'Password or secret key', action: 'setValue', args: ['wrong-secret'] },
        { ref: 'Continue to console', action: 'press' },
      ],
    })
    expect(firstTry.ok, firstTry.error?.message).toBe(true)

    await waitFor(() => {
      expect(onAuthenticate).toHaveBeenCalledWith('admin', 'wrong-secret')
      expect(screen.getByText('Authentication failed')).toBeTruthy()
    })

    fireEvent.click(screen.getByText('Dismiss'))
    await waitFor(() => {
      expect(screen.queryByText('Authentication failed')).toBeNull()
    })

    const secondTry = await agent.act({
      steps: [
        { ref: 'Password or secret key', action: 'setValue', args: ['valid-secret'] },
        { ref: 'Continue to console', action: 'press' },
      ],
    })
    expect(secondTry.ok, secondTry.error?.message).toBe(true)

    await waitFor(() => {
      expect(onAuthenticate).toHaveBeenLastCalledWith('admin', 'valid-secret')
      expect(onAuthenticated).toHaveBeenCalledTimes(1)
    })
  })
})
