// Limite de vitesse propre à un téléchargement (menu « Limiter la vitesse… »).
import { useState } from 'react'
import type { Job } from '../api'

interface LimitFormProps {
  job: Job
  busy: boolean
  /** Limite choisie en Ko/s (0 = illimitée). */
  onApply: (kbps: number) => void
  onClose: () => void
}

/** Part de la limite actuelle du téléchargement à chaque ouverture. */
export function LimitForm ({ job, busy, onApply, onClose }: LimitFormProps) {
  const [limit, setLimit] = useState(String(job.limitKbps))
  return (
    <form
      className='panel panel-row limit-panel'
      onSubmit={(e) => {
        e.preventDefault()
        onApply(Math.max(0, Math.floor(Number(limit) || 0)))
      }}
    >
      <label className='label' htmlFor={`limit-${job.id}`} style={{ margin: 0 }}>Vitesse max en réception <span className='optional'>(Ko/s, 0 = illimitée)</span></label>
      <div className='input-row'>
        <input id={`limit-${job.id}`} className='input input-narrow' type='number' min={0} step={100} value={limit} onChange={(e) => setLimit(e.target.value)} />
        <button type='submit' className='btn btn-primary btn-sm' disabled={busy}>Appliquer</button>
        <button type='button' className='btn btn-ghost btn-sm' onClick={onClose}>Fermer</button>
      </div>
    </form>
  )
}
