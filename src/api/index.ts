// Appels au moteur Rust (commandes Tauri, voir src-tauri/src/commands/) et petites aides.
import { invoke } from '@tauri-apps/api/core'
import type {
  AddOptions, AddReport, CreateOptions, CreatedView, FeedStatus, GameModeSwitch, Job, NetworkAdapter, Overview, Peer, PerfSnapshot, PieceMap,
  Preview, Priority, SecretsInput, SeedingLimits, SendOptions, Settings, SettingsView, SpeedHistory, TorrentFile, Tracker,
  TrafficStats, TunnelInfo
} from './types'
import type { UploadHost } from '../uploadHosts'

export type * from './types'

export const api = {
  overview: () => invoke<Overview>('overview'),
  preview: (link: string) => invoke<Preview>('preview_torrent', { link }),
  addLinks: (links: string[], options: AddOptions) => invoke<AddReport>('add_links', { links, options }),
  pause: (id: string) => invoke<void>('pause_job', { id }),
  resume: (id: string) => invoke<void>('resume_job', { id }),
  sendOnline: (id: string, options: SendOptions) => invoke<void>('send_job_online', { id, options }),
  startNow: (id: string) => invoke<void>('start_job_now', { id }),
  pauseAll: () => invoke<number>('pause_all'),
  resumeAll: () => invoke<number>('resume_all'),
  setPriority: (id: string, priority: Priority) => invoke<void>('set_job_priority', { id, priority }),
  setLimit: (id: string, limitKbps: number) => invoke<void>('set_job_limit', { id, limitKbps }),
  setTags: (id: string, tags: string[]) => invoke<void>('set_job_tags', { id, tags }),
  /** `null` : limites de partage des réglages. */
  setSeeding: (id: string, seeding: SeedingLimits | null) => invoke<void>('set_job_seeding', { id, seeding }),
  setModes: (id: string, sequential: boolean, superSeeding: boolean) =>
    invoke<void>('set_job_modes', { id, sequential, superSeeding }),
  renameFile: (id: string, index: number, name: string) => invoke<void>('rename_job_file', { id, index, name }),
  /** Trackers séparés par des espaces ou des retours à la ligne. */
  addTrackers: (id: string, trackers: string) => invoke<void>('add_job_trackers', { id, trackers }),
  removeTracker: (id: string, url: string) => invoke<void>('remove_job_tracker', { id, url }),
  remove: (id: string, deleteFiles: boolean, deleteOnline: boolean, deleteSource: boolean) =>
    invoke<void>('delete_job', { id, deleteFiles, deleteOnline, deleteSource }),
  clearFinished: () => invoke<number>('clear_finished'),
  files: (id: string) => invoke<TorrentFile[]>('job_files', { id }),
  setFiles: (id: string, files: number[]) => invoke<void>('set_job_files', { id, files }),
  moveFilePriority: (id: string, index: number, up: boolean) => invoke<void>('move_file_priority', { id, index, up }),
  recheck: (id: string) => invoke<void>('recheck_job', { id }),
  peers: (id: string) => invoke<Peer[]>('job_peers', { id }),
  trackers: (id: string) => invoke<Tracker[]>('job_trackers', { id }),
  pieceMap: (id: string) => invoke<PieceMap>('job_piece_map', { id }),
  magnet: (id: string) => invoke<string>('job_magnet', { id }),
  openFolder: (id: string) => invoke<void>('open_job_folder', { id }),
  takeLaunchLinks: () => invoke<string[]>('take_launch_links'),
  rssStatus: () => invoke<FeedStatus[]>('rss_status'),
  rssCheckNow: () => invoke<FeedStatus[]>('rss_check_now'),
  /** Éléments d'un flux et ceux qui passent les filtres, sans rien ajouter. */
  rssPreview: (url: string, include: string, exclude: string, regex: boolean) =>
    invoke<{ title: string; matched: boolean }[]>('rss_preview', { url, include, exclude, regex }),
  /** Débits des 5 dernières minutes d'un téléchargement, ou de l'ensemble (`null`). */
  speedHistory: (id: string | null) => invoke<SpeedHistory>('speed_history', { id }),
  /** Lien magnet copié ailleurs, à proposer au retour sur la fenêtre (sinon `null`). */
  clipboardMagnet: () => invoke<{ link: string; name: string | null } | null>('clipboard_magnet'),
  /** Redirection de port par le VPN (NAT-PMP) : port obtenu ou dernière erreur. */
  forwardingView: () => invoke<{ enabled: boolean; port: number | null; error: string | null }>('forwarding_view'),
  /** Premier lancement : proposer d'ouvrir les liens magnet et .torrent avec Pocket Torrent ? */
  shouldAskLinkHandler: () => invoke<boolean>('should_ask_link_handler'),
  /** `false` : mode dev, rien n'est changé dans Windows. */
  answerLinkHandler: (enable: boolean) => invoke<boolean>('answer_link_handler', { enable }),
  /** Page GitHub du projet (versions publiées), dans le navigateur. */
  openProjectPage: () => invoke<void>('open_project_page'),
  setGameMode: (mode: GameModeSwitch) => invoke<void>('set_game_mode', { mode }),
  getSettings: () => invoke<SettingsView>('get_settings'),
  saveSettings: (input: { settings: Settings; secrets: SecretsInput; startWithWindows: boolean; magnetHandler: boolean }) =>
    invoke<SettingsView>('save_settings', { input }),
  testNotification: () => invoke<void>('test_notification'),
  /** Renvoie une phrase sur l'état du compte ou le quota restant. */
  testUploadHost: (host: UploadHost) => invoke<string>('test_upload_host', { host }),
  testDefender: () => invoke<string>('test_defender'),
  performanceSnapshot: () => invoke<PerfSnapshot>('performance_snapshot'),
  exportPerformanceSnapshot: (path: string) => invoke<void>('export_performance_snapshot', { path }),
  readLog: (maxLines: number) => invoke<string>('read_log', { maxLines }),
  exportLog: (path: string) => invoke<void>('export_log', { path }),
  openLogFolder: () => invoke<void>('open_log_folder'),
  trafficStats: () => invoke<TrafficStats>('traffic_stats'),
  exportList: (path: string) => invoke<number>('export_list', { path }),
  importList: (path: string, includeFinished: boolean) =>
    invoke<{ added: number; skipped: number; errors: string[] }>('import_list', { path, includeFinished }),
  setShutdownWhenDone: (enabled: boolean) => invoke<void>('set_shutdown_when_done', { enabled }),
  cancelShutdown: () => invoke<void>('cancel_shutdown'),
  /** Arrête proprement le moteur (état sauvegardé, redirections de ports retirées) avant l'installeur. */
  prepareForUpdate: () => invoke<void>('prepare_for_update'),
  resetTrafficStats: () => invoke<TrafficStats>('reset_traffic_stats'),
  createTorrent: (path: string, options: CreateOptions) => invoke<CreatedView>('create_torrent', { path, options }),
  exportTorrentFile: (id: string, path: string) => invoke<void>('export_torrent_file', { id, path }),
  /** Envoie un .torrent déposé dans la fenêtre (en binaire) ; renvoie le chemin où il est rangé. */
  dropTorrentFile: (name: string, bytes: Uint8Array) =>
    invoke<string>('drop_torrent_file', bytes, { headers: { 'x-file-name': encodeURIComponent(name) } }),
  networkAdapters: () => invoke<NetworkAdapter[]>('network_adapters'),
  checkPublicIp: () => invoke<{ vpn: string | null; normal: string | null; error: string | null }>('check_public_ip'),
  tunnelView: () => invoke<TunnelInfo>('tunnel_view'),
  tunnelImport: (path: string) => invoke<NonNullable<TunnelInfo['config']>>('tunnel_import', { path }),
  tunnelForget: () => invoke<void>('tunnel_forget'),
  tunnelInstallService: () => invoke<void>('tunnel_install_service'),
  tunnelUninstallService: () => invoke<void>('tunnel_uninstall_service'),
  tunnelConnect: () => invoke<void>('tunnel_connect'),
  tunnelDisconnect: () => invoke<void>('tunnel_disconnect')
}

export function errorMessage (err: unknown): string {
  if (typeof err === 'string') return err
  if (err instanceof Error) return err.message
  return String(err)
}

/** Envoi en ligne d'un téléchargement terminé, en cours ou raté : le téléchargement reste « terminé ». */
export const isSending = (job: Job) =>
  job.finishedAt != null && job.delivery != null && (job.status === 'uploading' || job.status === 'error')

export const isFinished = (job: Job) => job.status === 'done' || job.status === 'seeding' || isSending(job)

/** Copie dans le presse-papiers (côté Rust : l'API du navigateur exige que la page ait le focus). */
export async function copyText (text: string) {
  await invoke<void>('copy_text', { text })
}
