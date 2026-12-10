import { useEffect, useState } from 'react'
import { CheckCircle, Copy, File, FloppyDisk, Folder, SpinnerGap, WarningCircle } from '@phosphor-icons/react'
import { open, save } from '@tauri-apps/plugin-dialog'
import { api, copyText, errorMessage, type CreatedView } from '../api'
import { formatSize, plural, torrentFileName } from '../format'
import { Modal } from './Modal'
import { useToast } from './Toast'

interface CreateTorrentDialogProps {
  open: boolean
  onClose: () => void
  /** Torrent créé et entré dans la liste (rafraîchir la liste). */
  onCreated: () => void
}

/**
 * Création d'un torrent à partir d'un fichier ou d'un dossier du PC : il est partagé tout de
 * suite, puis la fenêtre donne son lien magnet et propose d'enregistrer le fichier .torrent.
 */
export function CreateTorrentDialog ({ open: isOpen, onClose, onCreated }: CreateTorrentDialogProps) {
  const toast = useToast()
  const [path, setPath] = useState<string | null>(null)
  const [trackers, setTrackers] = useState('')
  const [isPrivate, setPrivate] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [created, setCreated] = useState<CreatedView | null>(null)

  // nouvelle fenêtre : on repart de zéro (les trackers saisis sont gardés, souvent les mêmes)
  useEffect(() => {
    if (!isOpen) return
    setPath(null)
    setError('')
    setCreated(null)
  }, [isOpen])

  const choose = async (directory: boolean) => {
    const picked = await open({ directory, multiple: false, title: directory ? 'Dossier à partager' : 'Fichier à partager' })
    if (typeof picked === 'string') {
      setPath(picked)
      setError('')
    }
  }

  const create = async () => {
    if (!path) return
    setBusy(true)
    setError('')
    try {
      setCreated(await api.createTorrent(path, { trackers, private: isPrivate, category: null }))
      onCreated()
    } catch (err) {
      setError(errorMessage(err))
    } finally {
      setBusy(false)
    }
  }

  const saveTorrentFile = async () => {
    if (!created) return
    const target = await save({ defaultPath: torrentFileName(created.name), filters: [{ name: 'Fichier torrent', extensions: ['torrent'] }] })
    if (!target) return
    try {
      await api.exportTorrentFile(created.id, target)
      toast('Fichier .torrent enregistré')
    } catch (err) {
      toast(errorMessage(err))
    }
  }

  const copyMagnet = async () => {
    if (!created) return
    try {
      await copyText(created.magnet)
      toast('Lien magnet copié')
    } catch (err) {
      toast(errorMessage(err))
    }
  }

  return (
    <Modal open={isOpen} onClose={onClose} labelledBy='create-title'>
      {created
        ? (
          <>
            <div className='dialog-body'>
              <h2 id='create-title'><CheckCircle size={20} className='tone-success' /> Torrent créé et partagé</h2>
              <p className='dialog-name'>{created.name}</p>
              <p className='help' style={{ margin: 0 }}>
                {formatSize(created.size)} · {plural(created.fileCount, 'fichier')}. Il est dans la liste des terminés, en partage :
                laisse Pocket Torrent ouvert pour que d’autres puissent le télécharger.
              </p>
              <label className='label' htmlFor='created-magnet'>Lien magnet</label>
              <div className='input-row'>
                <input id='created-magnet' className='input mono' readOnly value={created.magnet} onFocus={(e) => e.currentTarget.select()} />
                <button type='button' className='btn btn-ghost' onClick={copyMagnet}><Copy size={16} /> Copier</button>
              </div>
            </div>
            <div className='dialog-actions'>
              <button type='button' className='btn btn-ghost' onClick={saveTorrentFile}><FloppyDisk size={16} /> Enregistrer le fichier .torrent…</button>
              <button type='button' className='btn btn-primary' onClick={onClose}>Terminé</button>
            </div>
          </>
          )
        : (
          <form onSubmit={(e) => { e.preventDefault(); void create() }}>
            <div className='dialog-body'>
              <h2 id='create-title'>Créer un torrent</h2>
              <p className='help' style={{ margin: 0 }}>
                Partage un fichier ou un dossier de ce PC. Les fichiers restent où ils sont : Pocket Torrent ne les déplace ni ne les efface.
              </p>
              <div className='input-row'>
                <button type='button' className='btn btn-ghost' disabled={busy} onClick={() => choose(false)}><File size={16} /> Choisir un fichier…</button>
                <button type='button' className='btn btn-ghost' disabled={busy} onClick={() => choose(true)}><Folder size={16} /> Choisir un dossier…</button>
              </div>
              {path && <p className='dialog-name selectable' style={{ overflowWrap: 'anywhere' }}>{path}</p>}

              <label className='label' htmlFor='create-trackers'>Trackers <span className='optional'>(facultatif, un par ligne)</span></label>
              <textarea
                id='create-trackers' className='input mono' rows={3} spellCheck={false} disabled={busy}
                placeholder='udp://tracker.exemple.org:6969/announce' value={trackers} onChange={(e) => setTrackers(e.target.value)}
              />
              <p className='help' style={{ marginTop: 0 }}>
                Sans tracker, le torrent se trouve par la DHT (réseau des pairs), un peu plus lentement. En mode discret, la DHT est
                coupée : ajoute un tracker HTTPS.
              </p>
              <label className='check'>
                <input type='checkbox' checked={isPrivate} disabled={busy} onChange={(e) => setPrivate(e.target.checked)} />
                <span>
                  Torrent privé
                  <small>Pour un tracker privé, qui fournit son adresse : ni DHT ni échange de pairs (au moins un tracker requis).</small>
                </span>
              </label>
              {busy && (
                <p className='meta-item muted'>
                  <SpinnerGap size={16} className='spin' /> Calcul des empreintes de chaque pièce… Pour un gros dossier, ça peut prendre plusieurs minutes. Tu peux fermer cette fenêtre : le torrent arrivera dans la liste une fois prêt (lien magnet et fichier .torrent dans son menu).
                </p>
              )}
              {error && <p className='field-error' role='alert'><WarningCircle size={16} /> {error}</p>}
            </div>
            <div className='dialog-actions'>
              <button type='button' className='btn btn-ghost' onClick={onClose}>{busy ? 'Fermer' : 'Annuler'}</button>
              <button type='submit' className='btn btn-primary' disabled={!path || busy}>
                {busy && <SpinnerGap size={16} className='spin' />} Créer et partager
              </button>
            </div>
          </form>
          )}
    </Modal>
  )
}
