// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { createAgent } from '@ui-sdk/react/agent'
import { afterEach, describe, expect, test, vi } from 'vitest'
import { GDriveFileExplorer } from '../components/gdrive/GDriveFileExplorer'
import { QuotaOverviewBanner } from '../components/gdrive/QuotaOverviewBanner'
import { QuotaTrackerGrid } from '../components/gdrive/QuotaTrackerGrid'
import { RestoreJobLogsDialog } from '../components/gdrive/RestoreJobLogsDialog'
import { RestoreJobsPanel } from '../components/gdrive/RestoreJobsPanel'
import { RestoreToBucketDialog } from '../components/gdrive/RestoreToBucketDialog'
import { RoutingStrategyBar } from '../components/gdrive/RoutingStrategyBar'
import { ShareToGDriveDialog } from '../components/gdrive/ShareToGDriveDialog'
import type {
  GDriveAccount,
  GDriveFileItem,
  GDriveSettings,
  RestoreJob,
} from '../components/gdrive/gdriveTypes'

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

  test('RestoreToBucketDialog submits gDrive->Bucket restore with @ui-sdk controls', async () => {
    const sampleFile: GDriveFileItem = {
      id: 42,
      account_id: 1,
      account_email: 'one@gmail.com',
      drive_file_id: 'df_42',
      parent_drive_id: 'r1',
      virtual_path: 'backups/db.sql',
      name: 'db.sql',
      mime_type: 'application/sql',
      is_folder: false,
      size_bytes: 2048,
      md5_checksum: 'xyz',
      web_view_link: '',
      modified_time: '2026-12-03T00:00:00Z',
      synced_at: '2026-12-03T00:00:00Z',
    }
    const authFetch = vi.fn().mockResolvedValue({
      ok: true,
      json: async () => ({
        target_bucket: 'prod-restore',
        restored: 1,
        skipped: 0,
        failed: 0,
        restored_bytes: 2048,
        errors: [],
      }),
    })
    const onClose = vi.fn()
    const onRestored = vi.fn()
    const agent = createAgent()

    render(
      <RestoreToBucketDialog
        open={true}
        target={{ mode: 'item', file: sampleFile, label: sampleFile.virtual_path }}
        onClose={onClose}
        onRestored={onRestored}
        buckets={['prod-restore', 'staging']}
        rootFolderName="gDrive"
        authFetch={authFetch}
        apiBase="/api"
      />,
    )

    const entries = agent
      .snapshot()
      .filter((entry) => !entry.offPage && entry.component !== 'more')
    for (const entry of entries) {
      expect(entry.label, `${entry.component} ${entry.ref} has no accessible name`).toBeTruthy()
    }

    const res = await agent.act({
      steps: [
        { ref: 'Target Prefix (optional)', action: 'setValue', args: ['recovered/2026'] },
        { ref: 'Restore to Bucket', action: 'press' },
      ],
    })
    expect(res.ok, res.error?.message).toBe(true)

    await waitFor(() => {
      expect(authFetch).toHaveBeenCalledWith('/api/admin/gdrive/restore', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          target_bucket: 'prod-restore',
          target_prefix: 'recovered/2026',
          overwrite: true,
          file_id: 42,
        }),
      })
    })
    expect(onRestored).toHaveBeenCalledTimes(1)
    expect(onClose).toHaveBeenCalledTimes(1)
  })

  test('GDriveFileExplorer invokes restore callbacks for files and active folder', () => {
    const sampleFolder: GDriveFileItem = {
      id: 7,
      account_id: 1,
      account_email: 'one@gmail.com',
      drive_file_id: 'df_dir',
      parent_drive_id: 'r1',
      virtual_path: 'media/photos',
      name: 'photos',
      mime_type: 'application/vnd.google-apps.folder',
      is_folder: true,
      size_bytes: 0,
      md5_checksum: '',
      web_view_link: '',
      modified_time: '',
      synced_at: '',
    }
    const onRestoreItem = vi.fn()
    const onRestoreFolder = vi.fn()

    render(
      <GDriveFileExplorer
        rootFolderName="gDrive"
        files={[sampleFolder]}
        accounts={sampleAccounts}
        prefix="media"
        search=""
        accountFilter="all"
        uploading={false}
        syncingDrive={false}
        onPrefixChange={vi.fn()}
        onSearchChange={vi.fn()}
        onAccountFilterChange={vi.fn()}
        onUploadFiles={vi.fn()}
        onCreateFolder={vi.fn()}
        onSyncDrive={vi.fn()}
        onDownload={vi.fn()}
        onDelete={vi.fn()}
        onRestoreItem={onRestoreItem}
        onRestoreFolder={onRestoreFolder}
      />,
    )

    fireEvent.click(screen.getByLabelText('Restore photos to bucket'))
    expect(onRestoreItem).toHaveBeenCalledWith(sampleFolder)

    fireEvent.click(screen.getByRole('button', { name: 'Restore to Bucket' }))
    expect(onRestoreFolder).toHaveBeenCalledWith('media')
  })

  test('RestoreToBucketDialog estimates folder prefix scope and dispatches async job', async () => {
    const authFetch = vi.fn().mockImplementation(async (url: string, init?: RequestInit) => {
      if (url.includes('/admin/gdrive/restore/estimate')) {
        const prefixVal = new URL(url, 'http://localhost').searchParams.get('prefix') || ''
        return {
          ok: true,
          json: async () => ({
            source_prefix: prefixVal,
            file_count: prefixVal === 'archives/2026' ? 24 : 50,
            native_docs_count: 1,
            total_bytes: 524_288_000,
          }),
        }
      }
      expect(url).toBe('/api/admin/gdrive/restore')
      expect(init?.method).toBe('POST')
      return {
        ok: true,
        json: async () => ({
          mode: 'async_job',
          job: { id: 99, total_files: 24, total_bytes: 524_288_000, status: 'queued' },
        }),
      }
    })
    const onClose = vi.fn()
    const onRestored = vi.fn()
    const agent = createAgent()

    render(
      <RestoreToBucketDialog
        open={true}
        target={{ mode: 'prefix', sourcePrefix: 'backups', label: 'backups' }}
        onClose={onClose}
        onRestored={onRestored}
        buckets={['prod-restore']}
        folders={['backups', 'archives/2026']}
        rootFolderName="gDrive"
        authFetch={authFetch}
        apiBase="/api"
      />,
    )

    const res = await agent.act({
      steps: [
        { ref: 'Source Folder Prefix (/gDrive)', action: 'setValue', args: ['archives/2026'] },
      ],
    })
    expect(res.ok, res.error?.message).toBe(true)

    await waitFor(() => {
      expect(screen.getByText(/24 files · 500 MB/)).toBeTruthy()
    })

    const submit = await agent.act({
      steps: [{ ref: 'Restore to Bucket', action: 'press' }],
    })
    expect(submit.ok, submit.error?.message).toBe(true)

    await waitFor(() => {
      expect(authFetch).toHaveBeenCalledWith(
        '/api/admin/gdrive/restore',
        expect.objectContaining({
          body: JSON.stringify({
            target_bucket: 'prod-restore',
            target_prefix: '',
            overwrite: true,
            source_prefix: 'archives/2026',
          }),
        }),
      )
    })
    expect(onRestored).toHaveBeenCalledTimes(1)
    expect(onClose).toHaveBeenCalledTimes(1)
  })

  test('RestoreJobsPanel triggers pause, resume, retry, cancel, and dismiss controls', () => {
    const jobs: RestoreJob[] = [
      {
        id: 11,
        source_prefix: 'backups/db',
        target_bucket: 'prod-restore',
        target_prefix: '',
        account_id: null,
        overwrite: true,
        status: 'running',
        total_files: 10,
        total_bytes: 1000,
        restored_files: 5,
        skipped_files: 0,
        failed_files: 0,
        restored_bytes: 500,
        current_file: 'backups/db/part1.tar',
        last_error: null,
        created_at: '',
        updated_at: '',
        finished_at: null,
      },
      {
        id: 12,
        source_prefix: 'media',
        target_bucket: 'prod-restore',
        target_prefix: 'imported',
        account_id: null,
        overwrite: false,
        status: 'paused',
        total_files: 4,
        total_bytes: 400,
        restored_files: 1,
        skipped_files: 0,
        failed_files: 1,
        restored_bytes: 100,
        current_file: null,
        last_error: 'transient 429',
        created_at: '',
        updated_at: '',
        finished_at: null,
      },
      {
        id: 13,
        source_prefix: '',
        target_bucket: 'archive',
        target_prefix: '',
        account_id: null,
        overwrite: true,
        status: 'completed',
        total_files: 2,
        total_bytes: 200,
        restored_files: 2,
        skipped_files: 0,
        failed_files: 0,
        restored_bytes: 200,
        current_file: null,
        last_error: null,
        created_at: '',
        updated_at: '',
        finished_at: '2026-12-03',
      },
    ]
    const onPause = vi.fn()
    const onResume = vi.fn()
    const onRetry = vi.fn()
    const onCancel = vi.fn()
    const onDelete = vi.fn()

    render(
      <RestoreJobsPanel
        jobs={jobs}
        onPause={onPause}
        onResume={onResume}
        onRetry={onRetry}
        onCancel={onCancel}
        onDelete={onDelete}
      />,
    )

    fireEvent.click(screen.getByRole('button', { name: 'Pause' }))
    expect(onPause).toHaveBeenCalledWith(11)
    fireEvent.click(screen.getByRole('button', { name: 'Resume' }))
    expect(onResume).toHaveBeenCalledWith(12)
    fireEvent.click(screen.getByRole('button', { name: 'Retry Failed' }))
    expect(onRetry).toHaveBeenCalledWith(12)
    fireEvent.click(screen.getAllByRole('button', { name: 'Cancel' })[0])
    expect(onCancel).toHaveBeenCalledWith(11)
    fireEvent.click(screen.getByLabelText('Dismiss restore job #13'))
    expect(onDelete).toHaveBeenCalledWith(13)
  })

  test('RestoreJobLogsDialog displays logs, switches to File Items, and retries failed items', async () => {
    const failedJob: RestoreJob = {
      id: 21,
      source_prefix: 'backups/2026',
      target_bucket: 'prod-restore',
      target_prefix: '',
      account_id: null,
      overwrite: true,
      status: 'completed_with_errors',
      total_files: 2,
      total_bytes: 2000,
      restored_files: 1,
      skipped_files: 0,
      failed_files: 1,
      restored_bytes: 1000,
      current_file: null,
      last_error: 'network reset',
      created_at: '',
      updated_at: '',
      finished_at: '2026-12-03T10:00:00Z',
    }
    const fetchLogs = vi.fn().mockImplementation(async (_jobId, level) =>
      level === 'issues'
        ? [
            {
              id: 2,
              job_id: 21,
              item_id: 102,
              level: 'error',
              event_type: 'item_failed',
              source_path: 'backups/2026/bad.tar',
              target_key: 'bad.tar',
              message: 'Attempt 5/5 failed: network reset',
              created_at: '2026-12-03 10:00:00',
            },
          ]
        : [
            {
              id: 2,
              job_id: 21,
              item_id: 102,
              level: 'error',
              event_type: 'item_failed',
              source_path: 'backups/2026/bad.tar',
              target_key: 'bad.tar',
              message: 'Attempt 5/5 failed: network reset',
              created_at: '2026-12-03 10:00:00',
            },
            {
              id: 1,
              job_id: 21,
              item_id: null,
              level: 'info',
              event_type: 'job_queued',
              source_path: 'backups/2026',
              target_key: 'prod-restore',
              message: 'Queued restore job #21',
              created_at: '2026-12-03 09:59:00',
            },
          ],
    )
    const fetchItems = vi.fn().mockResolvedValue([
      {
        id: 102,
        job_id: 21,
        virtual_path: 'backups/2026/bad.tar',
        file_name: 'bad.tar',
        mime_type: 'application/x-tar',
        size_bytes: 1000,
        target_key: 'bad.tar',
        status: 'failed',
        bytes_downloaded: 0,
        attempts: 5,
        max_attempts: 5,
        last_error: 'network reset',
        updated_at: '2026-12-03 10:00:00',
      },
    ])
    const onRetryJob = vi.fn()
    const agent = createAgent()

    render(
      <RestoreJobLogsDialog
        open={true}
        job={failedJob}
        onClose={vi.fn()}
        fetchLogs={fetchLogs}
        fetchItems={fetchItems}
        onRetryJob={onRetryJob}
      />,
    )

    await waitFor(() => {
      expect(screen.getByText('Queued restore job #21')).toBeTruthy()
    })

    const res = await agent.act({
      steps: [
        { ref: 'Warnings & Errors', action: 'press' },
        { ref: 'Retry Failed', action: 'press' },
      ],
    })
    expect(res.ok, res.error?.message).toBe(true)
    expect(fetchLogs).toHaveBeenCalledWith(21, 'issues')
    expect(onRetryJob).toHaveBeenCalledWith(21)

    fireEvent.click(screen.getByRole('tab', { name: /File Items/ }))
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Retry File' })).toBeTruthy()
    })
    fireEvent.click(screen.getByRole('button', { name: 'Retry File' }))
    expect(onRetryJob).toHaveBeenCalledWith(21, 102)
  })

  test('QuotaTrackerGrid shows re-login OAuth and manual token actions on auth_error', () => {
    const onReloginOAuth = vi.fn()
    const onReloginManual = vi.fn()
    const expiredAcc: GDriveAccount = {
      ...sampleAccounts[0],
      status: 'auth_error',
      last_error: 'Google OAuth token expired or revoked (invalid_grant). Please re-login this account.',
    }

    render(
      <QuotaTrackerGrid
        accounts={[expiredAcc]}
        strategy="most_available"
        onRefreshAccount={vi.fn()}
        onUpdateAccount={vi.fn()}
        onDeleteAccount={vi.fn()}
        onReloginOAuth={onReloginOAuth}
        onReloginManual={onReloginManual}
      />,
    )

    expect(screen.getByText('Token expired or revoked — re-login required')).toBeTruthy()
    fireEvent.click(screen.getByRole('button', { name: /Re-login OAuth/i }))
    expect(onReloginOAuth).toHaveBeenCalledWith('one@gmail.com')

    fireEvent.click(screen.getByRole('button', { name: /Manual Token/i }))
    expect(onReloginManual).toHaveBeenCalledWith('one@gmail.com')
  })
})
