// Menu « Plus d'actions » d'un téléchargement : les entrées dépendent de son état.
import {
  CloudArrowUp, Copy, FloppyDisk, Gauge, Lightning, MagnetStraight, MagnifyingGlass, Trash
} from '@phosphor-icons/react'
import { api, copyText, isSending, type Job, type Priority } from '../api'
import { PRIORITY_LABELS } from '../format'
import type { MenuItem } from './Menu'

/** Ce que le menu peut déclencher dans la ligne du téléchargement. */
export interface JobMenuActions {
  /** Lance une action, puis affiche `done` et rafraîchit la liste (ou affiche l'erreur). */
  run: (action: () => Promise<unknown>, done?: string) => void
  openLimit: () => void
  openSend: () => void
  /** Enregistre le fichier .torrent (fenêtre « Enregistrer »). */
  saveTorrentFile: () => void
  onDelete: (job: Job) => void
}

export function jobMenu (job: Job, { run, openLimit, openSend, saveTorrentFile, onDelete }: JobMenuActions): MenuItem[] {
  const isTorrent = job.kind === 'torrent'
  const isPending = job.id.startsWith('p:')
  const finished = job.status === 'done' || job.status === 'seeding'
  const menu: MenuItem[] = []
  if (job.status === 'queued' || job.status === 'paused') {
    menu.push({ label: 'Démarrer maintenant', icon: <Lightning size={16} />, onSelect: () => run(() => api.startNow(job.id)) })
  }
  if (!finished) {
    // ordre de la file d'attente (queue.rs) et part du débit face aux autres (bandwidth.rs)
    const hints: Record<Priority, string> = {
      high: 'Démarre en premier, plus de débit que les autres',
      normal: 'Ordre d’ajout, débit partagé',
      low: 'Démarre en dernier, cède le débit aux autres'
    };
    (['high', 'normal', 'low'] as Priority[]).forEach((priority, i) => menu.push({
      label: `Priorité ${PRIORITY_LABELS[priority].toLowerCase()}`,
      hint: hints[priority],
      checked: job.priority === priority,
      separated: i === 0 && menu.length > 0,
      onSelect: () => run(() => api.setPriority(job.id, priority))
    }))
  }
  if (!isPending && !['done', 'error', 'seeding'].includes(job.status)) {
    menu.push({ label: 'Limiter la vitesse…', icon: <Gauge size={16} />, separated: true, onSelect: openLimit })
  }
  // aussi après un envoi raté : nouvel essai, avec d'autres choix au besoin
  const sendFailed = isSending(job) && job.delivery?.state === 'error'
  if ((finished || sendFailed) && (!job.delivery || sendFailed) && (!isTorrent || job.inEngine)) {
    menu.push({
      label: 'Envoyer en ligne…',
      hint: 'Lien de partage sur storage.to, GoFile ou VikingFile',
      icon: <CloudArrowUp size={16} />,
      separated: true,
      onSelect: openSend
    })
  }
  if (isTorrent && !isPending) {
    menu.push({
      label: 'Copier le lien magnet',
      icon: <MagnetStraight size={16} />,
      separated: true,
      onSelect: () => run(async () => copyText(await api.magnet(job.id)), 'Lien magnet copié')
    })
  }
  if (isTorrent && job.inEngine) {
    menu.push({ label: 'Enregistrer le fichier .torrent…', icon: <FloppyDisk size={16} />, onSelect: saveTorrentFile })
  }
  if (job.link && !isTorrent) {
    const link = job.link
    menu.push({ label: 'Copier le lien d’origine', icon: <Copy size={16} />, separated: true, onSelect: () => run(() => copyText(link), 'Lien copié') })
  }
  if (isTorrent && job.inEngine) {
    menu.push({ label: 'Revérifier', icon: <MagnifyingGlass size={16} />, onSelect: () => run(() => api.recheck(job.id), 'Vérification relancée') })
  }
  menu.push({ label: 'Supprimer…', icon: <Trash size={16} />, separated: true, danger: true, onSelect: () => onDelete(job) })
  return menu
}
