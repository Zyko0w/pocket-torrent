import { fireEvent, render, screen } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { open, save } from '@tauri-apps/plugin-dialog'
import { CreateTorrentDialog } from './CreateTorrentDialog'
import { ToastProvider } from './Toast'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn(), save: vi.fn() }))
const invoked = vi.mocked(invoke)
const folder = String.raw`D:\Partage\Mon logiciel`
const created = { id: 't:abc', name: 'Mon logiciel', size: 200_007, fileCount: 2, magnet: 'magnet:?xt=urn:btih:abc&dn=Mon+logiciel' }

function renderDialog () {
  const onCreated = vi.fn()
  render(<ToastProvider><CreateTorrentDialog open onClose={vi.fn()} onCreated={onCreated} /></ToastProvider>)
  return onCreated
}

describe('CreateTorrentDialog', () => {
  beforeEach(() => {
    invoked.mockReset()
    vi.mocked(open).mockReset()
    vi.mocked(save).mockReset()
  })

  it('crée le torrent d’un dossier, puis donne son lien magnet et son fichier .torrent', async () => {
    vi.mocked(open).mockResolvedValue(folder)
    vi.mocked(save).mockResolvedValue(String.raw`C:\x\Mon logiciel.torrent`)
    invoked.mockImplementation(async (cmd: string) => cmd === 'create_torrent' ? created : null)
    const onCreated = renderDialog()

    const createButton = screen.getByRole('button', { name: /Créer et partager/ }) as HTMLButtonElement
    expect(createButton.disabled).toBe(true)
    fireEvent.click(screen.getByRole('button', { name: /Choisir un dossier/ }))
    expect(await screen.findByText(folder)).toBeTruthy()
    expect(vi.mocked(open)).toHaveBeenCalledWith(expect.objectContaining({ directory: true }))

    fireEvent.change(screen.getByLabelText(/Trackers/), { target: { value: 'udp://t.org:6969/announce' } })
    fireEvent.click(createButton)
    expect(await screen.findByText('Torrent créé et partagé')).toBeTruthy()
    expect(invoked).toHaveBeenCalledWith('create_torrent', {
      path: folder,
      options: { trackers: 'udp://t.org:6969/announce', private: false, category: null }
    })
    expect(onCreated).toHaveBeenCalled()
    expect((screen.getByLabelText('Lien magnet') as HTMLInputElement).value).toBe(created.magnet)

    fireEvent.click(screen.getByRole('button', { name: /Copier/ }))
    await vi.waitFor(() => expect(invoked).toHaveBeenCalledWith('copy_text', { text: created.magnet }))
    fireEvent.click(screen.getByRole('button', { name: /Enregistrer le fichier \.torrent/ }))
    await vi.waitFor(() => expect(invoked).toHaveBeenCalledWith('export_torrent_file', { id: 't:abc', path: String.raw`C:\x\Mon logiciel.torrent` }))
    expect(vi.mocked(save)).toHaveBeenCalledWith(expect.objectContaining({ defaultPath: 'Mon logiciel.torrent' }))
  })

  it('montre le refus du cœur (torrent privé sans tracker…)', async () => {
    vi.mocked(open).mockResolvedValue(folder)
    invoked.mockRejectedValue('Un torrent privé a besoin d’au moins un tracker (celui du site privé).')
    renderDialog()
    fireEvent.click(screen.getByRole('button', { name: /Choisir un fichier/ }))
    await screen.findByText(folder)
    fireEvent.click(screen.getByRole('checkbox', { name: /Torrent privé/ }))
    fireEvent.click(screen.getByRole('button', { name: /Créer et partager/ }))
    expect((await screen.findByRole('alert')).textContent).toMatch(/au moins un tracker/)
    expect(invoked).toHaveBeenCalledWith('create_torrent', expect.objectContaining({ options: expect.objectContaining({ private: true }) }))
  })
})
