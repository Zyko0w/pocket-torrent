// Volet de détails d'un téléchargement : onglets disponibles selon son état, et leur contenu.
import type { ReactNode } from 'react'
import { Broadcast, ChartLine, LinkSimple, ListChecks, SquaresFour, Users } from '@phosphor-icons/react'
import type { Job } from '../api'
import { FilesPanel } from './FilesPanel'
import { LinksPanel } from './LinksPanel'
import { PeersPanel } from './PeersPanel'
import { PieceMapPanel } from './PieceMapPanel'
import { SpeedChart } from './SpeedChart'
import { TrackersPanel } from './TrackersPanel'

export type Detail = 'files' | 'speed' | 'peers' | 'trackers' | 'pieces' | 'links'

export interface DetailTab { id: Detail; label: string; icon: ReactNode }

/** Onglets disponibles pour ce téléchargement, dans l'ordre d'affichage. */
export function detailsOf (job: Job): DetailTab[] {
  const isTorrent = job.kind === 'torrent'
  const finished = job.status === 'done' || job.status === 'seeding'
  const canShowPeers = isTorrent && job.inEngine && (job.status === 'downloading' || job.status === 'seeding')
  const details: DetailTab[] = []
  if (isTorrent && job.inEngine) details.push({ id: 'files', label: 'Fichiers', icon: <ListChecks size={14} /> })
  if ((isTorrent && job.inEngine) || (!isTorrent && !finished)) details.push({ id: 'speed', label: 'Débit', icon: <ChartLine size={14} /> })
  if (canShowPeers) details.push({ id: 'peers', label: 'Pairs', icon: <Users size={14} /> })
  if (isTorrent && job.inEngine) details.push({ id: 'trackers', label: 'Trackers', icon: <Broadcast size={14} /> })
  if (isTorrent && job.inEngine) details.push({ id: 'pieces', label: 'Pièces', icon: <SquaresFour size={14} /> })
  if (job.delivery && job.delivery.links.length > 0) details.push({ id: 'links', label: 'Liens', icon: <LinkSimple size={14} /> })
  return details
}

interface JobDetailsProps {
  job: Job
  details: DetailTab[]
  shown: Detail
  onSelect: (detail: Detail) => void
}

export function JobDetails ({ job, details, shown, onSelect }: JobDetailsProps) {
  return (
    <div className='job-details'>
      <div className='subtabs' role='tablist' aria-label='Détails'>
        {details.map((d) => (
          <button key={d.id} type='button' role='tab' className='subtab' aria-selected={d.id === shown} onClick={() => onSelect(d.id)}>
            {d.icon} {d.label}
          </button>
        ))}
      </div>
      {shown === 'files' && <FilesPanel jobId={job.id} />}
      {shown === 'peers' && <PeersPanel jobId={job.id} />}
      {shown === 'trackers' && <TrackersPanel jobId={job.id} />}
      {shown === 'pieces' && <PieceMapPanel jobId={job.id} />}
      {shown === 'speed' && <div className='panel'><SpeedChart jobId={job.id} /></div>}
      {shown === 'links' && job.delivery && <LinksPanel delivery={job.delivery} />}
    </div>
  )
}
