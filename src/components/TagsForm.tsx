// Étiquettes d'un téléchargement (menu « Étiquettes… »).
import { useState } from 'react'
import type { Job } from '../api'

interface TagsFormProps {
  job: Job
  busy: boolean
  onApply: (tags: string[]) => void
  onClose: () => void
}

/** « film, à voir » → ['film', 'à voir'] ; doublons et longueur sont vérifiés côté Rust. */
export const parseTags = (text: string) => text.split(',').map((t) => t.trim()).filter(Boolean)

export function TagsForm ({ job, busy, onApply, onClose }: TagsFormProps) {
  const [text, setText] = useState(job.tags.join(', '))
  return (
    <form className='panel panel-row limit-panel' onSubmit={(e) => { e.preventDefault(); onApply(parseTags(text)) }}>
      <label className='label' htmlFor={`tags-${job.id}`} style={{ margin: 0 }}>Étiquettes <span className='optional'>(séparées par des virgules)</span></label>
      <div className='input-row'>
        <input id={`tags-${job.id}`} className='input' value={text} placeholder='film, à voir' autoFocus onChange={(e) => setText(e.target.value)} />
        <button type='submit' className='btn btn-primary btn-sm' disabled={busy}>Appliquer</button>
        <button type='button' className='btn btn-ghost btn-sm' onClick={onClose}>Fermer</button>
      </div>
    </form>
  )
}
