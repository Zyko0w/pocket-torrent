// Limites de partage propres à un torrent (menu « Limites de partage… »).
import { useState } from 'react'
import type { Job, SeedingLimits } from '../api'

interface SeedingFormProps {
  job: Job
  busy: boolean
  /** `null` : celles des réglages. */
  onApply: (seeding: SeedingLimits | null) => void
  onClose: () => void
}

const positive = (text: string) => Math.max(0, Number(text.replace(',', '.')) || 0)

export function SeedingForm ({ job, busy, onApply, onClose }: SeedingFormProps) {
  const [own, setOwn] = useState(job.seeding !== null)
  const [ratio, setRatio] = useState(String(job.seeding?.ratioLimit ?? 0))
  const [minutes, setMinutes] = useState(String(job.seeding?.timeLimitMinutes ?? 0))
  return (
    <form
      className='panel limit-panel'
      onSubmit={(e) => {
        e.preventDefault()
        onApply(own ? { ratioLimit: positive(ratio), timeLimitMinutes: Math.floor(positive(minutes)) } : null)
      }}
    >
      <label className='check'>
        <input type='checkbox' checked={own} onChange={(e) => setOwn(e.target.checked)} />
        <span>Limites propres à ce torrent <span className='optional'>(sinon, celles des réglages)</span></span>
      </label>
      <div className='panel-row'>
        <label className='label' htmlFor={`seed-ratio-${job.id}`} style={{ margin: 0 }}>Ratio max</label>
        <input id={`seed-ratio-${job.id}`} className='input input-narrow' type='number' min={0} max={1000} step='any' disabled={!own} value={ratio} onChange={(e) => setRatio(e.target.value)} />
        <label className='label' htmlFor={`seed-time-${job.id}`} style={{ margin: 0 }}>Durée max <span className='optional'>(minutes)</span></label>
        <input id={`seed-time-${job.id}`} className='input input-narrow' type='number' min={0} step={1} disabled={!own} value={minutes} onChange={(e) => setMinutes(e.target.value)} />
      </div>
      <p className='help'>Le partage s’arrête à la première limite atteinte. 0 = illimité.</p>
      <div className='panel-actions'>
        <button type='submit' className='btn btn-primary btn-sm' disabled={busy}>Appliquer</button>
        <button type='button' className='btn btn-ghost btn-sm' onClick={onClose}>Fermer</button>
      </div>
    </form>
  )
}
