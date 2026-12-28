import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import { describe, expect, it, vi } from 'vitest'
import type { Tracker } from '../api'
import { ToastProvider } from './Toast'
import { TrackersPanel } from './TrackersPanel'

const trackers: Tracker[] = [
  { url: 'udp://a.org:1337/announce', state: 'working', peers: 12, seeders: 40, leechers: 1, error: null, lastSuccessAt: Date.now(), nextAnnounceAt: Date.now() + 1_800_000, removable: false },
  { url: 'udp://b.org:6969/announce', state: 'failing', peers: 0, seeders: null, leechers: null, error: 'délai dépassé', lastSuccessAt: null, nextAnnounceAt: Date.now() + 60_000, removable: true },
  { url: 'http://c.org/announce', state: 'skipped', peers: 0, seeders: null, leechers: null, error: 'ignoré : mode discret (trackers HTTPS seulement)', lastSuccessAt: null, nextAnnounceAt: null, removable: false }
]

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => trackers) }))

describe('TrackersPanel', () => {
  it('affiche l’état de chaque tracker', async () => {
    render(<ToastProvider><TrackersPanel jobId='t:abc' /></ToastProvider>)
    expect(await screen.findByText('3 trackers · 1 fonctionne')).toBeTruthy()
    expect(screen.getByText(/12 pairs à la dernière annonce · 40 sources, 1 client/)).toBeTruthy()
    expect(screen.getByText(/prochaine annonce dans 30 min/)).toBeTruthy()
    expect(screen.getByText(/délai dépassé/)).toBeTruthy()
    expect(screen.getByText(/mode discret/)).toBeTruthy()
  })

  it('ajoute des trackers et ne retire que ceux ajoutés à la main', async () => {
    render(<ToastProvider><TrackersPanel jobId='t:abc' /></ToastProvider>)
    const field = await screen.findByLabelText('Trackers à ajouter, un par ligne')
    fireEvent.change(field, { target: { value: 'https://d.org/announce' } })
    fireEvent.click(screen.getByRole('button', { name: 'Ajouter' }))
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('add_job_trackers', { id: 't:abc', trackers: 'https://d.org/announce' }))
    await waitFor(() => expect((field as HTMLTextAreaElement).value).toBe(''))
    expect(screen.getAllByRole('button', { name: /^Retirer/ })).toHaveLength(1)
    fireEvent.click(screen.getByRole('button', { name: 'Retirer udp://b.org:6969/announce' }))
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('remove_job_tracker', { id: 't:abc', url: 'udp://b.org:6969/announce' }))
  })
})
