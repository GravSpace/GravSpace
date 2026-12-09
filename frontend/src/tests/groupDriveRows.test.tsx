// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, test, vi } from 'vitest'
import { GDriveFileExplorer } from '../components/gdrive/GDriveFileExplorer'
import { groupDriveExplorerRows } from '../components/gdrive/groupDriveRows'
import type { GDriveFileItem } from '../components/gdrive/gdriveTypes'

afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
})

function makeFolder(id: number, accountId: number, email: string, vpath = 'backups', modified = '2026-12-08T13:13:00Z'): GDriveFileItem {
  return {
    id,
    account_id: accountId,
    account_email: email,
    drive_file_id: `df_${id}`,
    parent_drive_id: `root_${accountId}`,
    virtual_path: vpath,
    name: vpath.split('/').pop() || vpath,
    mime_type: 'application/vnd.google-apps.folder',
    is_folder: true,
    size_bytes: 0,
    md5_checksum: '',
    web_view_link: `https://drive.google.com/drive/folders/df_${id}`,
    modified_time: modified,
    synced_at: '2026-12-08T13:15:00Z',
  }
}

describe('groupDriveExplorerRows & GDriveFileExplorer deduplication', () => {
  test('collapses repeated backups/ folders across accounts into 1 unified row', () => {
    const raw: GDriveFileItem[] = [
      makeFolder(1, 1, 'betastackburn@gmail.com', 'backups', '2026-12-08T13:13:00Z'),
      makeFolder(2, 1, 'betastackburn@gmail.com', 'backups', '2026-12-08T13:13:05Z'),
      makeFolder(3, 2, 'gammastackburn@gmail.com', 'backups', '2026-12-08T13:14:00Z'),
      makeFolder(4, 3, 'alphastackburn@gmail.com', 'backups', '2026-12-08T13:14:10Z'),
      makeFolder(5, 1, 'betastackburn@gmail.com', 'parity-bucket', '2026-12-02T08:54:00Z'),
    ]

    const grouped = groupDriveExplorerRows(raw)
    expect(grouped).toHaveLength(2)
    expect(grouped[0].primary.name).toBe('backups')
    expect(grouped[0].items).toHaveLength(4)
    expect(grouped[0].accountEmails).toEqual([
      'betastackburn@gmail.com',
      'gammastackburn@gmail.com',
      'alphastackburn@gmail.com',
    ])
    expect(grouped[0].primary.modified_time).toBe('2026-12-08T13:14:10Z')

    const onRestoreFolder = vi.fn()
    const onRestoreItem = vi.fn()
    const onPrefixChange = vi.fn()

    render(
      <GDriveFileExplorer
        rootFolderName="gDrive"
        files={raw}
        accounts={[]}
        prefix=""
        search=""
        accountFilter="all"
        uploading={false}
        syncingDrive={false}
        onPrefixChange={onPrefixChange}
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

    expect(screen.getAllByText('backups/')).toHaveLength(1)
    expect(screen.getByText('3 accounts')).toBeTruthy()
    expect(screen.getByText('parity-bucket/')).toBeTruthy()

    fireEvent.click(screen.getByLabelText('Restore backups to bucket'))
    expect(onRestoreFolder).toHaveBeenCalledWith('backups')
    expect(onRestoreItem).not.toHaveBeenCalled()
  })
})
