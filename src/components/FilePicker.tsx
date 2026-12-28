import { useState } from 'react'
import { ArrowDown, ArrowUp, PencilSimple, WarningCircle } from '@phosphor-icons/react'
import type { TorrentFile } from '../api'
import { formatSize, percent, plural } from '../format'

/** Lignes affichées d'un coup : au-delà, la fenêtre ralentit (torrents de milliers de fichiers). */
const PAGE = 300

interface FilePickerProps {
  files: TorrentFile[]
  selected: Set<number>
  onChange: (selected: Set<number>) => void
  showProgress?: boolean
  /** Bouton « lire » par fichier (§7.6) : seulement pour un torrent déjà ajouté au moteur. */
  /**
   * Priorité de téléchargement par fichier (§4.1/§5) : la liste `files` doit déjà être triée
   * par priorité (le moteur le fait). Seulement pour un torrent déjà ajouté et en téléchargement.
   */
  onReorder?: (index: number, up: boolean) => void
  /** Renomme le fichier sur le disque ; vrai si c'est fait. Seulement pour un torrent déjà ajouté. */
  onRename?: (index: number, name: string) => Promise<boolean>
}

const nameOf = (path: string) => path.slice(path.lastIndexOf('/') + 1)

export function FilePicker ({ files, selected, onChange, showProgress = false, onReorder, onRename }: FilePickerProps) {
  const [shown, setShown] = useState(PAGE)
  const [renaming, setRenaming] = useState<{ index: number; name: string } | null>(null)
  const [saving, setSaving] = useState(false)

  const submitRename = async () => {
    if (!renaming || !onRename) return
    setSaving(true)
    if (await onRename(renaming.index, renaming.name)) setRenaming(null)
    setSaving(false)
  }
  const total = files.filter((f) => selected.has(f.index)).reduce((sum, f) => sum + f.length, 0)
  const all = files.length > 0 && selected.size === files.length

  const toggle = (index: number, checked: boolean) => {
    const next = new Set(selected)
    if (checked) next.add(index)
    else next.delete(index)
    onChange(next)
  }

  return (
    <>
      <div className='panel-row'>
        <label className='check'>
          <input
            type='checkbox'
            checked={all}
            ref={(el) => { if (el) el.indeterminate = selected.size > 0 && !all }}
            onChange={(e) => onChange(new Set(e.target.checked ? files.map((f) => f.index) : []))}
          />
          <span>Tout sélectionner</span>
        </label>
        <span className='muted'>
          {plural(selected.size, 'fichier')} sélectionné{selected.size > 1 ? 's' : ''} · {formatSize(total)}
        </span>
      </div>
      <ul className='file-list'>
        {files.slice(0, shown).map((file, i) => (
          <li key={file.index}>
            <label className='check'>
              <input type='checkbox' checked={selected.has(file.index)} onChange={(e) => toggle(file.index, e.target.checked)} />
              <span className='file-name' title={file.path}>
                {file.danger && (
                  <WarningCircle size={14} className='tone-danger' style={{ verticalAlign: '-2px', marginRight: 4 }} aria-label={file.danger} />
                )}
                {file.path}
              </span>
              <span className='file-size'>
                {showProgress && file.included && `${Math.floor(percent(file.progressBytes, file.length) * 100)} % · `}
                {formatSize(file.length)}
              </span>
              {onRename && (
                <button
                  type='button' className='icon-btn' title='Renommer' aria-label={`Renommer ${file.path}`}
                  onClick={(e) => { e.preventDefault(); setRenaming({ index: file.index, name: nameOf(file.path) }) }}
                >
                  <PencilSimple size={16} />
                </button>
              )}
              {onReorder && (
                <>
                  <button
                    type='button' className='icon-btn' title='Prioriser' aria-label={`Prioriser ${file.path}`}
                    disabled={i === 0}
                    onClick={(e) => { e.preventDefault(); onReorder(file.index, true) }}
                  >
                    <ArrowUp size={16} />
                  </button>
                  <button
                    type='button' className='icon-btn' title='Dépriorister' aria-label={`Dépriorister ${file.path}`}
                    disabled={i === files.length - 1}
                    onClick={(e) => { e.preventDefault(); onReorder(file.index, false) }}
                  >
                    <ArrowDown size={16} />
                  </button>
                </>
              )}
            </label>
            {renaming?.index === file.index && (
              <form className='input-row rename-row' onSubmit={(e) => { e.preventDefault(); submitRename() }}>
                <input
                  className='input' aria-label='Nouveau nom du fichier' value={renaming.name} autoFocus maxLength={180}
                  onChange={(e) => setRenaming({ index: file.index, name: e.target.value })}
                  onKeyDown={(e) => { if (e.key === 'Escape') setRenaming(null) }}
                />
                <button type='submit' className='btn btn-primary btn-sm' disabled={saving || !renaming.name.trim()}>Renommer</button>
                <button type='button' className='btn btn-ghost btn-sm' onClick={() => setRenaming(null)}>Annuler</button>
              </form>
            )}
            {file.danger && <p className='field-error' style={{ marginTop: 2, marginLeft: 26 }}>{file.danger}</p>}
          </li>
        ))}
      </ul>
      {files.length > shown && (
        <button type='button' className='btn btn-ghost btn-sm' onClick={() => setShown((n) => n + PAGE * 4)}>
          Afficher plus ({plural(files.length - shown, 'fichier')} restant{files.length - shown > 1 ? 's' : ''})
        </button>
      )}
    </>
  )
}
