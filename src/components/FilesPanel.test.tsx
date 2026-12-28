import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import { describe, expect, it, vi } from 'vitest'
import type { TorrentFile } from '../api'
import { FilesPanel } from './FilesPanel'
import { ToastProvider } from './Toast'

const files: TorrentFile[] = [{ index: 3, path: 'Saison 1/e01.mkv', length: 10, included: true, progressBytes: 10, danger: null }]
let refuse = true

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(async (command: string) => {
    if (command === 'job_files') return files
    if (command === 'rename_job_file' && refuse) throw 'un fichier porte déjà ce nom dans ce dossier'
    return null
  })
}))

describe('FilesPanel', () => {
  it('renomme un fichier ; un refus laisse le champ ouvert pour corriger', async () => {
    render(<ToastProvider><FilesPanel jobId='t:abc' /></ToastProvider>)
    fireEvent.click(await screen.findByRole('button', { name: 'Renommer Saison 1/e01.mkv' }))
    const field = screen.getByLabelText('Nouveau nom du fichier') as HTMLInputElement
    expect(field.value).toBe('e01.mkv')
    fireEvent.change(field, { target: { value: 'Pilote.mkv' } })
    fireEvent.click(screen.getByRole('button', { name: 'Renommer' }))
    expect(await screen.findAllByText(/porte déjà ce nom/)).not.toHaveLength(0)
    expect((screen.getByLabelText('Nouveau nom du fichier') as HTMLInputElement).value).toBe('Pilote.mkv')
    refuse = false
    fireEvent.click(screen.getByRole('button', { name: 'Renommer' }))
    await waitFor(() => expect(screen.queryByLabelText('Nouveau nom du fichier')).toBeNull())
    expect(invoke).toHaveBeenCalledWith('rename_job_file', { id: 't:abc', index: 3, name: 'Pilote.mkv' })
  })
})
