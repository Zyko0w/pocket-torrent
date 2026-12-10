// Affichage de l'état d'un téléchargement : libellé et icône, couleur de la barre, chiffre de
// la colonne de droite, ligne d'informations, résultat de l'analyse antivirus.
import type { ReactNode } from 'react'
import {
  ArrowDown, CheckCircle, Clock, CloudArrowUp, FileZip, GameController, Gauge, HardDrives, Pause, ShareNetwork,
  ShieldCheck, ShieldWarning, SpinnerGap, Users, WarningCircle
} from '@phosphor-icons/react'
import type { Job } from '../api'
import { formatDate, formatEta, formatRatio, formatSize, formatSpeed, percent, plural } from '../format'
import type { ProgressTone } from './ProgressBar'

export interface StatusInfo { label: string; tone: string; icon: ReactNode }

export function statusOf (job: Job): StatusInfo {
  const spinner = <SpinnerGap size={16} className='spin' />
  switch (job.status) {
    case 'metadata': return { label: 'Recherche', tone: 'tone-info', icon: spinner }
    case 'checking': return { label: 'Vérification', tone: 'tone-info', icon: spinner }
    case 'connecting': return { label: 'Connexion', tone: 'tone-info', icon: spinner }
    case 'queued': return { label: job.queuePosition ? `En attente · ${job.queuePosition}` : 'En attente', tone: '', icon: <Clock size={16} /> }
    case 'downloading': return { label: 'Téléchargement', tone: 'tone-active', icon: <ArrowDown size={16} weight='bold' /> }
    case 'paused':
      if (job.hold === 'game') return { label: 'Pause · jeu', tone: 'tone-warning', icon: <GameController size={16} /> }
      if (job.hold === 'disk') return { label: 'Pause · disque', tone: 'tone-danger', icon: <HardDrives size={16} /> }
      if (job.hold === 'vpn') return { label: 'Pause · VPN', tone: 'tone-danger', icon: <ShieldWarning size={16} /> }
      return { label: 'En pause', tone: 'tone-warning', icon: <Pause size={16} /> }
    case 'seeding': return { label: 'Partage', tone: 'tone-success', icon: <ShareNetwork size={16} /> }
    case 'uploading':
      if (job.delivery?.compressing) return { label: 'Préparation du zip', tone: 'tone-active', icon: <FileZip size={16} /> }
      return { label: 'Envoi en ligne', tone: 'tone-active', icon: <CloudArrowUp size={16} /> }
    case 'done':
      if (job.hold === 'seeded') return { label: 'Ratio atteint', tone: 'tone-success', icon: <CheckCircle size={16} /> }
      return { label: 'Terminé', tone: 'tone-success', icon: <CheckCircle size={16} /> }
    default: return { label: 'Erreur', tone: 'tone-danger', icon: <WarningCircle size={16} /> }
  }
}

export function progressTone (job: Job): ProgressTone {
  switch (job.status) {
    case 'downloading': return 'active'
    case 'uploading': return 'upload'
    case 'checking':
    case 'connecting':
    case 'metadata': return 'checking'
    case 'queued': return 'queued'
    default: return 'paused'
  }
}

/** Chiffre principal de la colonne de droite : vitesse, pourcentage ou taille selon l'état. */
export function figureOf (job: Job): ReactNode {
  const pct = Math.floor(percent(job.progressBytes, job.wantedBytes) * 100)
  switch (job.status) {
    case 'downloading': return formatSpeed(job.downSpeed)
    case 'seeding': return <><small>↑ </small>{formatSpeed(job.upSpeed)}</>
    case 'uploading': return job.delivery ? `${Math.floor(percent(job.delivery.sentBytes, job.delivery.totalBytes) * 100)} %` : null
    case 'done': return job.wantedBytes ? formatSize(job.wantedBytes) : null
    case 'metadata': return null
    default: return job.wantedBytes ? `${pct} %` : null
  }
}

export function Meta ({ job }: { job: Job }) {
  const items: ReactNode[] = []
  const finished = job.status === 'done' || job.status === 'seeding'

  if (job.status === 'uploading' && job.delivery) {
    items.push(`${formatSize(job.delivery.sentBytes)} / ${formatSize(job.delivery.totalBytes)}`)
  } else if (finished) {
    if (job.kind === 'torrent' && job.uploadedBytes > 0) {
      items.push(`${formatSize(job.uploadedBytes)} envoyés`, `ratio ${formatRatio(job.uploadedBytes, job.wantedBytes)}`)
    }
    if (job.finishedAt) items.push(formatDate(job.finishedAt))
  } else if (job.status === 'metadata') {
    if (job.searchSecs !== null) items.push(<><Clock size={12} /> depuis {formatEta(job.searchSecs)}</>)
    if (job.peersFound !== null) {
      items.push(<><Users size={12} /> {job.peersFound ? `${plural(job.peersFound, 'pair')} trouvé${job.peersFound > 1 ? 's' : ''}` : 'aucun pair pour l’instant'}</>)
    }
  } else {
    if (job.wantedBytes) items.push(`${formatSize(job.progressBytes)} / ${formatSize(job.wantedBytes)}`)
    else if (job.progressBytes) items.push(formatSize(job.progressBytes))
    if (job.status === 'downloading' && job.etaSecs !== null) items.push(<><Clock size={12} /> {formatEta(job.etaSecs)}</>)
    if (job.limitKbps > 0) items.push(<><Gauge size={12} /> max {formatSpeed(job.limitKbps * 1024)}</>)
  }
  if (job.kind === 'torrent' && ['downloading', 'seeding', 'checking'].includes(job.status)) {
    items.push(<><Users size={12} /> {plural(job.peersLive, 'pair')}</>)
  }
  if (job.kind === 'torrent' && job.fileCount > 1) {
    items.push(job.selectedFiles < job.fileCount ? `${job.selectedFiles}/${job.fileCount} fichiers` : plural(job.fileCount, 'fichier'))
  }
  if (!items.length) return null

  return (
    <div className='job-meta'>
      {items.map((item, i) => (
        <span key={i} className='meta-item'>
          {i > 0 && <span className='sep' aria-hidden='true'>/</span>}
          {item}
        </span>
      ))}
    </div>
  )
}

/** Résultat de l'analyse Microsoft Defender, sous un téléchargement terminé. */
export function ScanLine ({ job }: { job: Job }) {
  const scan = job.scan
  if (!scan) return null
  switch (scan.state) {
    case 'running':
      return <p className='job-note'><SpinnerGap size={14} className='spin' /> Analyse Microsoft Defender en cours…</p>
    case 'clean':
      return <p className='job-note'><ShieldCheck size={14} className='tone-success' /> Analysé par Microsoft Defender : aucune menace</p>
    case 'threat':
      return (
        <p className='job-alert tone-danger selectable'>
          <ShieldWarning size={16} /> Microsoft Defender a détecté : {scan.threats.join(', ')}. Le fichier n’a pas été supprimé : ne l’ouvre pas.
        </p>
      )
    case 'unavailable':
      return (
        <p className='job-alert tone-warning'>
          <ShieldWarning size={16} /> Analyse Microsoft Defender impossible (désactivé, ou remplacé par un autre antivirus).
        </p>
      )
  }
}
