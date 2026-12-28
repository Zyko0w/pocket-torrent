import { memo, useState } from 'react'
import { ArrowClockwise, CaretDown, CloudArrowUp, FolderOpen, HardDrives, LinkSimple, Pause, Play, WarningCircle, X } from '@phosphor-icons/react'
import { api, copyText, errorMessage, type Job } from '../api'
import { save } from '@tauri-apps/plugin-dialog'
import { PRIORITY_LABELS, formatSpeed, percent, torrentFileName } from '../format'
import { hostLabel } from '../uploadHosts'
import { JobDetails, detailsOf, type Detail } from './JobDetails'
import { jobMenu } from './jobMenu'
import { Meta, ScanLine, figureOf, progressTone, statusOf } from './jobStatus'
import { LimitForm } from './LimitForm'
import { Menu } from './Menu'
import { ProgressBar } from './ProgressBar'
import { SeedingForm } from './SeedingForm'
import { SendDialog } from './SendDialog'
import { TagsForm } from './TagsForm'
import { useToast } from './Toast'

interface JobRowProps {
  job: Job
  categoryName: string | null
  onDelete: (job: Job) => void
  onChanged: () => void
}

export const JobRow = memo(function JobRow ({ job, categoryName, onDelete, onChanged }: JobRowProps) {
  const toast = useToast()
  const [detail, setDetail] = useState<Detail | null>(null)
  const [form, setForm] = useState<'limit' | 'tags' | 'seeding' | null>(null)
  const [sending, setSending] = useState(false)
  const [busy, setBusy] = useState(false)
  const status = statusOf(job)
  const isTorrent = job.kind === 'torrent'
  const isPending = job.id.startsWith('p:')
  const finished = job.status === 'done' || job.status === 'seeding'
  const name = job.name ?? (isTorrent ? 'Recherche du nom…' : job.link ?? 'Téléchargement')

  const canPause = !isPending && ['checking', 'connecting', 'queued', 'downloading', 'seeding'].includes(job.status)
  const canResume = job.status === 'paused' || job.status === 'error' || (job.status === 'done' && isTorrent && job.inEngine)
  const showProgress = ['checking', 'connecting', 'queued', 'downloading', 'paused', 'uploading', 'metadata'].includes(job.status)
  const progressValue = job.status === 'uploading' && job.delivery
    ? percent(job.delivery.sentBytes, job.delivery.totalBytes)
    : percent(job.progressBytes, job.wantedBytes)

  // volets de détails disponibles pour ce téléchargement, dans l'ordre des onglets
  const details = detailsOf(job)
  const shown = details.find((d) => d.id === detail) ? detail : null
  const toggleDetails = () => setDetail(shown ? null : details[0]?.id ?? null)

  /** Vrai si l'action a réussi ; sinon l'erreur est affichée. */
  const run = async (action: () => Promise<unknown>, done?: string) => {
    setBusy(true)
    try {
      await action()
      if (done) toast(done)
      onChanged()
      return true
    } catch (err) {
      toast(errorMessage(err))
      return false
    } finally {
      setBusy(false)
    }
  }

  /** Formulaire de la ligne : refermé seulement si c'est enregistré, pour pouvoir corriger. */
  const submit = async (action: () => Promise<unknown>, done: string) => {
    if (await run(action, done)) setForm(null)
  }

  // envoi en ligne terminé : lien du dossier complet (collection) s'il y en a un, sinon du fichier
  const hostName = hostLabel(job.delivery?.host, job.delivery?.hostName)
  const links = job.delivery?.state === 'done' ? job.delivery.links : []
  const shareLink = links.find((l) => l.kind === 'collection') ?? links[0]
  const linkExpired = job.delivery?.expiresAt != null && job.delivery.expiresAt < Date.now()

  const resumeLabel = job.status === 'error' ? 'Réessayer' : job.status === 'done' ? 'Partager à nouveau' : 'Reprendre'
  const pauseLabel = job.status === 'seeding' ? 'Arrêter le partage' : 'Mettre en pause'
  const removeLabel = finished || job.status === 'error' ? 'Supprimer…' : 'Arrêter et supprimer…'
  const saveTorrentFile = async () => {
    const target = await save({ defaultPath: torrentFileName(name), filters: [{ name: 'Fichier torrent', extensions: ['torrent'] }] })
    if (target) await run(() => api.exportTorrentFile(job.id, target), 'Fichier .torrent enregistré')
  }
  const menu = jobMenu(job, { run, openLimit: () => setForm('limit'), openTags: () => setForm('tags'), openSeeding: () => setForm('seeding'), openSend: () => setSending(true), saveTorrentFile, onDelete })
  const figure = figureOf(job)

  return (
    <li className={`job${shown ? ' open' : ''}`}>
      <div className='job-line'>
        <span className={`job-icon ${status.tone}${job.status === 'downloading' || job.status === 'uploading' ? ' live' : ''}`} aria-hidden='true'>{status.icon}</span>
        <div className='job-main'>
          <div className='job-title'>
            {details.length
              ? (
                <button type='button' className='job-name-btn' aria-expanded={!!shown} onClick={toggleDetails} title={name}>
                  <h3 className='job-name'>{name}</h3>
                </button>
                )
              : <h3 className='job-name selectable' title={name}>{name}</h3>}
            {categoryName && <span className='tag'>{categoryName}</span>}
            {job.tags.map((tag) => <span key={tag} className='tag label-tag'>#{tag}</span>)}
            {job.priority !== 'normal' && !finished && <span className={`tag${job.priority === 'high' ? ' accent' : ''}`}>{PRIORITY_LABELS[job.priority]}</span>}
            {job.kind === 'http' && <span className='tag'>Direct</span>}
            {(job.dest === 'storageTo' || job.delivery?.state === 'done') && <span className='tag' title={job.delivery ? `Envoyé sur ${hostName}` : 'Envoyé en ligne une fois terminé'}><CloudArrowUp size={11} /> En ligne</span>}
          </div>
          {showProgress && (
            <ProgressBar
              value={progressValue}
              tone={progressTone(job)}
              indeterminate={job.status === 'metadata' || (job.status === 'connecting' && !job.wantedBytes)}
            />
          )}
          <Meta job={job} />
        </div>

        <div className='job-state'>
          <span className={`status ${status.tone}`}>{status.label}</span>
          {figure && <span className='job-figure'>{figure}</span>}
        </div>

        <div className='job-actions'>
          {canResume
            ? (
              <button type='button' className='icon-btn primary-action' title={resumeLabel} aria-label={resumeLabel} disabled={busy} onClick={() => run(() => api.resume(job.id))}>
                {job.status === 'error' ? <ArrowClockwise size={16} /> : <Play size={16} weight='fill' />}
              </button>
              )
            : (
              <button type='button' className='icon-btn primary-action' title={pauseLabel} aria-label={pauseLabel} disabled={busy || !canPause} onClick={() => run(() => api.pause(job.id))}>
                <Pause size={16} weight='fill' />
              </button>
              )}
          {shareLink && (
            <button
              type='button' className='icon-btn' title={linkExpired ? `Lien ${hostName} expiré` : `Copier le lien ${hostName}`}
              aria-label={`Copier le lien ${hostName}`} disabled={linkExpired} onClick={() => run(() => copyText(shareLink.url), `Lien ${hostName} copié`)}
            >
              <LinkSimple size={18} />
            </button>
          )}
          <button type='button' className='icon-btn' title='Ouvrir le dossier' aria-label='Ouvrir le dossier' disabled={isPending} onClick={() => run(() => api.openFolder(job.id))}>
            <FolderOpen size={18} />
          </button>
          <button
            type='button' className='icon-btn' title='Détails' aria-label='Détails' aria-expanded={!!shown}
            disabled={!details.length} onClick={toggleDetails}
          >
            <CaretDown size={16} style={{ transform: shown ? 'rotate(180deg)' : undefined, transition: 'transform 150ms' }} />
          </button>
          <Menu label='Plus d’actions' items={menu} />
          <button
            type='button' className='icon-btn danger' title={removeLabel} aria-label={removeLabel}
            onClick={() => onDelete(job)}
          >
            <X size={16} weight='bold' />
          </button>
        </div>
      </div>

      {job.error && <p className='job-alert tone-danger selectable'><WarningCircle size={16} /> {job.error}</p>}
      {job.warning && !job.error && <p className='job-alert tone-warning'><HardDrives size={16} /> {job.warning}</p>}
      <ScanLine job={job} />
      {sending && <SendDialog job={job} onClose={() => setSending(false)} onSent={onChanged} />}
      {form === 'tags' && (
        <TagsForm
          job={job} busy={busy} onClose={() => setForm(null)}
          onApply={(tags) => submit(() => api.setTags(job.id, tags), 'Étiquettes enregistrées')}
        />
      )}
      {form === 'seeding' && (
        <SeedingForm
          job={job} busy={busy} onClose={() => setForm(null)}
          onApply={(seeding) => submit(() => api.setSeeding(job.id, seeding), 'Limites de partage enregistrées')}
        />
      )}
      {form === 'limit' && (
        <LimitForm
          job={job}
          busy={busy}
          onClose={() => setForm(null)}
          onApply={(kbps) => submit(() => api.setLimit(job.id, kbps), kbps ? `Limité à ${formatSpeed(kbps * 1024)}` : 'Limite retirée')}
        />
      )}
      {shown && <JobDetails job={job} details={details} shown={shown} onSelect={setDetail} />}
    </li>
  )
}, sameRow)

/**
 * La liste est relue chaque seconde et chaque téléchargement y arrive comme un nouvel objet :
 * sans cette comparaison, toutes les lignes seraient redessinées à chaque fois, même les
 * téléchargements terminés qui ne bougent plus.
 */
function sameRow (a: JobRowProps, b: JobRowProps): boolean {
  return a.categoryName === b.categoryName && a.onDelete === b.onDelete &&
    a.onChanged === b.onChanged && JSON.stringify(a.job) === JSON.stringify(b.job)
}
