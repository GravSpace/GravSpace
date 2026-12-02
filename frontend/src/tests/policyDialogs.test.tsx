// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, test, vi } from 'vitest'
import { AttachPolicyDialog } from '../components/user/AttachPolicyDialog'
import { PolicyEditorDialog } from '../components/policy/PolicyEditorDialog'
import { PolicyViewDialog } from '../components/policy/PolicyViewDialog'
import { formatPolicyDocument, parsePolicyRecord } from '../components/policy/policyUtils'

HTMLElement.prototype.showPopover = function () {}
HTMLElement.prototype.hidePopover = function () {}
Element.prototype.getAnimations = () => []
Element.prototype.scrollIntoView = function () {}
Element.prototype.checkVisibility = () => true
Element.prototype.getClientRects = () => [] as unknown as DOMRectList
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
}

afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
})

describe('policyUtils & policy dialogs', () => {
  test('parsePolicyRecord decodes backend { name, data } JSON strings into normalized statements', () => {
    const raw = {
      name: 'AdministratorAccess',
      data: JSON.stringify({
        Version: '2012-10-17',
        Statement: [
          {
            Effect: 'Allow',
            Action: ['s3:*', 'admin:*'],
            Resource: ['*'],
          },
        ],
      }),
    }

    const parsed = parsePolicyRecord(raw)
    expect(parsed.name).toBe('AdministratorAccess')
    expect(parsed.version).toBe('2012-10-17')
    expect(parsed.statement).toHaveLength(1)
    expect(parsed.statement[0]).toEqual({
      effect: 'Allow',
      action: ['s3:*', 'admin:*'],
      resource: '*',
      resources: ['*'],
    })

    const formatted = formatPolicyDocument(raw)
    expect(formatted).toContain('"Action": [')
    expect(formatted).not.toContain('"data":')
  })

  test('AttachPolicyDialog renders decoded statements and attaches selected template', () => {
    const onAttachTemplate = vi.fn()
    const onAttachInline = vi.fn()
    const onClose = vi.fn()

    const templates = [
      parsePolicyRecord({
        name: 'AdministratorAccess',
        data: JSON.stringify({
          Version: '2012-10-17',
          Statement: [{ Effect: 'Allow', Action: ['s3:*', 'admin:*'], Resource: ['*'] }],
        }),
      }),
    ]

    render(
      <AttachPolicyDialog
        open={true}
        onClose={onClose}
        targetUser="alwan"
        templates={templates}
        onAttachTemplate={onAttachTemplate}
        onAttachInline={onAttachInline}
      />,
    )

    expect(screen.getByRole('heading', { name: 'Attach policy' })).toBeTruthy()
    expect(screen.getByText('s3:*')).toBeTruthy()
    expect(screen.getByText('admin:*')).toBeTruthy()
    expect(screen.queryByText(/"data":/)).toBeNull()

    fireEvent.click(screen.getByRole('button', { name: 'Attach policy' }))
    expect(onAttachTemplate).toHaveBeenCalledWith('AdministratorAccess')
    expect(onClose).toHaveBeenCalled()
  })

  test('PolicyEditorDialog applies Stats & Audit preset and creates policy', () => {
    const onCreated = vi.fn()
    const onClose = vi.fn()

    render(
      <PolicyEditorDialog
        open={true}
        onClose={onClose}
        buckets={['media-bucket']}
        onCreated={onCreated}
      />,
    )

    fireEvent.change(screen.getByLabelText('Policy name'), {
      target: { value: 'stats-viewer' },
    })
    fireEvent.click(screen.getByRole('button', { name: /Stats & Audit/i }))
    fireEvent.click(screen.getByRole('button', { name: /Create policy/i }))

    expect(onCreated).toHaveBeenCalledTimes(1)
    expect(onCreated.mock.calls[0][0]).toMatchObject({
      name: 'stats-viewer',
      statement: [
        {
          effect: 'Allow',
          action: ['admin:stats', 'admin:audit'],
          resource: ['*'],
        },
      ],
    })
  })

  test('PolicyViewDialog renders raw backend PolicyRecord cleanly', () => {
    const onClose = vi.fn()
    render(
      <PolicyViewDialog
        policy={
          {
            name: 'AdminAnalyticsReadOnly',
            data: JSON.stringify({
              Version: '2012-10-17',
              Statement: [{ Effect: 'Allow', Action: ['admin:stats'], Resource: ['*'] }],
            }),
          } as any
        }
        onClose={onClose}
      />,
    )

    expect(screen.getByText('AdminAnalyticsReadOnly')).toBeTruthy()
    expect(screen.getByText('admin:stats')).toBeTruthy()
  })
})
