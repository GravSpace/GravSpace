// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, test, vi } from 'vitest'
import { SharesTable } from '../components/federation/SharesTable'
import type { CrossServerShare } from '../components/federation/federationTypes'
import type { GDriveBucketShare } from '../components/gdrive/gdriveTypes'

afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
})

const peerShare: CrossServerShare = {
  id: 1,
  name: 'Cluster Mirror',
  source_bucket: 'app-data',
  source_prefix: '',
  remote_server_id: 2,
  remote_server_name: 'Node-B',
  target_bucket: 'app-data-dr',
  target_prefix: '',
  sync_mode: 'one_way',
  enabled: true,
  status: 'in_sync',
  created_at: new Date().toISOString(),
}

const gdriveShare: GDriveBucketShare = {
  id: 9,
  name: 'Drive Photo Backup',
  source_bucket: 'media',
  source_prefix: 'photos/',
  target_subdir: 'photos-backup',
  routing_override: 'round_robin',
  propagate_delete: true,
  enabled: true,
  status: 'in_sync',
  last_synced_at: null,
  created_at: new Date().toISOString(),
}

describe('Federation SharesTable with S3 Peer and gDrive Pool targets', () => {
  test('renders both peer and gDrive shares and filters by destination target', () => {
    const onReconcileGDrive = vi.fn()
    render(
      <SharesTable
        shares={[peerShare]}
        gdriveShares={[gdriveShare]}
        gdriveRootFolder="gDrive"
        searchQuery=""
        reconcilingId={null}
        onReconcile={vi.fn()}
        onEdit={vi.fn()}
        onToggle={vi.fn()}
        onDelete={vi.fn()}
        onReconcileGDrive={onReconcileGDrive}
        onEditGDrive={vi.fn()}
        onToggleGDrive={vi.fn()}
        onDeleteGDrive={vi.fn()}
      />,
    )

    expect(screen.getByText('Cluster Mirror')).toBeTruthy()
    expect(screen.getByText('Drive Photo Backup')).toBeTruthy()
    expect(screen.getByText('/gDrive/photos-backup')).toBeTruthy()

    fireEvent.click(screen.getByText('gDrive Pool (1)'))
    expect(screen.queryByText('Cluster Mirror')).toBeNull()
    expect(screen.getByText('Drive Photo Backup')).toBeTruthy()

    fireEvent.click(screen.getByLabelText('Sync gDrive share Drive Photo Backup'))
    expect(onReconcileGDrive).toHaveBeenCalledWith(9, 'Drive Photo Backup')
  })
})
