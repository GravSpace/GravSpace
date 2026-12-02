// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, describe, expect, test, vi } from 'vitest'
import { QuotaOverviewBanner } from '../components/gdrive/QuotaOverviewBanner'
import { QuotaTrackerGrid } from '../components/gdrive/QuotaTrackerGrid'
import { RoutingStrategyBar } from '../components/gdrive/RoutingStrategyBar'
import { ShareToGDriveDialog } from '../components/gdrive/ShareToGDriveDialog'
import type { GDriveAccount, GDriveSettings } from '../components/gdrive/gdriveTypes'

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

const sampleAccounts: GDriveAccount[] = [
  {
    id: 1,
    email: 'one@gmail.com',
    display_name: 'Account One',
    avatar_url: '',
    root_folder_id: 'r1',
    quota_limit_bytes: 16106127360, // 15 GB
    quota_usage_bytes: 5368709120,  // 5 GB
    quota_drive_bytes: 4294967296,
    quota_trash_bytes: 1073741824,
    quota_free_bytes: 10737418240,  // 10 GB
    is_unlimited: false,
    priority_order: 1,
    enabled: true,
    status: 'healthy',
    last_error: null,
    last_synced_at: '2026-12-02T00:00:00Z',
    created_at: '2026-12-02T00:00:00Z',
  },
  {
    id: 2,
    email: 'workspace@company.com',
    display_name: 'Workspace Pool',
    avatar_url: '',
    root_folder_id: 'r2',
    quota_limit_bytes: 0,
    quota_usage_bytes: 2147483648, // 2 GB
    quota_drive_bytes: 2147483648,
    quota_trash_bytes: 0,
    quota_free_bytes: null,
    is_unlimited: true,
    priority_order: 2,
    enabled: true,
    status: 'healthy',
    last_error: null,
    last_synced_at: '2026-12-02T00:00:00Z',
    created_at: '2026-12-02T00:00:00Z',
  },
]

describe('Google Drive Multi-Account UI', () => {
  test('QuotaOverviewBanner renders combined capacity, used, free, and unlimited count', () => {
    render(
      <QuotaOverviewBanner
        summary={{
          total_accounts: 2,
          active_accounts: 2,
          unlimited_accounts: 1,
          total_limit_bytes: 16106127360,
          total_usage_bytes: 7516192768,
          total_free_bytes: 10737418240,
        }}
      />,
    )

    expect(screen.getByText('15.00 GB')).toBeTruthy()
    expect(screen.getByText('+1 Unlimited')).toBeTruthy()
    expect(screen.getAllByText('10.00 GB').length).toBeGreaterThanOrEqual(1)
  })

  test('QuotaTrackerGrid renders accounts and invokes enable toggle & priority updates', () => {
    const onRefresh = vi.fn()
    const onUpdate = vi.fn()
    const onDelete = vi.fn()

    render(
      <QuotaTrackerGrid
        accounts={sampleAccounts}
        strategy="priority_order"
        onRefreshAccount={onRefresh}
        onUpdateAccount={onUpdate}
        onDeleteAccount={onDelete}
      />,
    )

    expect(screen.getByText('one@gmail.com')).toBeTruthy()
    expect(screen.getByText('Unlimited free')).toBeTruthy()

    fireEvent.click(screen.getByLabelText('Enable one@gmail.com'))
    expect(onUpdate).toHaveBeenCalledWith(1, { enabled: false })

    fireEvent.click(screen.getByLabelText('Increase priority for workspace@company.com'))
    expect(onUpdate).toHaveBeenCalledWith(2, { priority_order: 1 })
  })

  test('RoutingStrategyBar shows active strategy, gDrive target folder, and updates rule', () => {
    const settings: GDriveSettings = {
      routing_strategy: 'round_robin',
      root_folder_name: 'gDrive',
      client_id: 'cid',
      has_client_secret: true,
      last_routed_account_id: 1,
      oauth_configured: true,
    }
    const onChangeStrategy = vi.fn()

    render(
      <RoutingStrategyBar
        settings={settings}
        onChangeStrategy={onChangeStrategy}
      />,
    )

    expect(screen.getByText('Target: /gDrive')).toBeTruthy()
    expect(screen.getByText('Round-Robin')).toBeTruthy()
    fireEvent.click(screen.getByText('Priority Order'))
    expect(onChangeStrategy).toHaveBeenCalledWith('priority_order')
  })

  test('ShareToGDriveDialog submits live share rule for selected bucket', async () => {
    const authFetch = vi.fn().mockResolvedValue({
      ok: true,
      json: async () => ({ mode: 'live', share_id: 1, queued: 4 }),
    })
    const onClose = vi.fn()
    const onSuccess = vi.fn()

    render(
      <ShareToGDriveDialog
        open={true}
        onClose={onClose}
        onSuccess={onSuccess}
        buckets={['media-bucket']}
        initialBucket="media-bucket"
        initialPrefix="photos/"
        authFetch={authFetch}
        apiBase="/api"
      />,
    )

    fireEvent.click(screen.getByRole('button', { name: 'Create Share & Sync' }))

    await waitFor(() => {
      expect(authFetch).toHaveBeenCalledWith('/api/admin/buckets/media-bucket/share-gdrive', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          source_prefix: 'photos/',
          target_subdir: 'media-bucket',
          mode: 'live',
          routing_override: null,
          propagate_delete: false,
        }),
      })
    })
    expect(onSuccess).toHaveBeenCalledTimes(1)
    expect(onClose).toHaveBeenCalledTimes(1)
  })
})
