// Données échangées avec le cœur Rust : le miroir des structures sérialisées côté Rust
// (manager/views.rs, settings/, engine/views.rs), en camelCase. Un champ changé là-bas
// change ici aussi.
import type { CustomHost, UploadHost } from '../uploadHosts'

export type JobKind = 'torrent' | 'http'
export type JobStatus =
  | 'metadata' | 'checking' | 'connecting' | 'queued' | 'downloading'
  | 'paused' | 'seeding' | 'uploading' | 'done' | 'error'
export type Hold = 'user' | 'queue' | 'game' | 'disk' | 'vpn' | 'seeded'
export type VpnMode = 'off' | 'adapter' | 'wireguard' | 'proxy'
export type Priority = 'high' | 'normal' | 'low'
/** « storageTo » : envoyer en ligne une fois terminé, sur le service choisi dans les réglages. */
export type Dest = 'local' | 'storageTo'

export interface DeliveryLink { name: string; size: number; key: string; url: string; kind: 'file' | 'collection' }

export interface Delivery {
  /** Absent : envoi d'une version précédente (storage.to). */
  host?: UploadHost
  /** Nom du service au moment de l'envoi. */
  hostName?: string
  state: 'uploading' | 'done' | 'error'
  /** Préparation du zip avant l'envoi (plusieurs fichiers ou un exécutable). */
  compressing?: boolean
  sentBytes: number
  totalBytes: number
  links: DeliveryLink[]
  /** `null` : le service efface les fichiers lui-même, après inactivité. */
  expiresAt: number | null
  /** Les fichiers en ligne peuvent être supprimés depuis Pocket Torrent. */
  deletable?: boolean
  /** Copies laissées en ligne par des envois interrompus. */
  leftovers?: { links: DeliveryLink[] }[]
}

/** Statistiques cumulées (octets). `since` : début du décompte en ms, 0 si rien compté. */
export interface TrafficStats {
  downloaded: number
  uploaded: number
  since: number
  sessionDownloaded: number
  sessionUploaded: number
}

export interface Job {
  id: string
  kind: JobKind
  name: string | null
  link: string | null
  status: JobStatus
  hold: Hold | null
  error: string | null
  warning: string | null
  progressBytes: number
  wantedBytes: number
  uploadedBytes: number
  downSpeed: number
  upSpeed: number
  etaSecs: number | null
  peersLive: number
  fileCount: number
  selectedFiles: number
  category: string | null
  tags: string[]
  priority: Priority
  dest: Dest
  queuePosition: number | null
  addedAt: number
  finishedAt: number | null
  delivery: Delivery | null
  limitKbps: number
  /** Limites de partage propres à ce torrent (`null` : celles des réglages). */
  seeding: SeedingLimits | null
  /** Pièces téléchargées dans l'ordre. */
  sequential: boolean
  /** Super-partage (BEP 16) une fois terminé. */
  superSeeding: boolean
  inEngine: boolean
  /** Fichier .torrent local d'origine, s'il existe encore. */
  sourceFile: string | null
  /** Recherche des infos d'un magnet : secondes écoulées et pairs trouvés (sinon `null`). */
  searchSecs: number | null
  peersFound: number | null
  /** Analyse Microsoft Defender du téléchargement terminé (option des réglages). */
  scan: Scan | null
  /** Torrent créé dans Pocket Torrent : ses fichiers (les originaux) ne sont jamais effacés. */
  created: boolean
}

/** 0 = illimité. */
export interface SeedingLimits { ratioLimit: number; timeLimitMinutes: number }

export type Scan =
  | { state: 'running' | 'clean' | 'unavailable' }
  | { state: 'threat', threats: string[] }

export type GameModeSwitch = 'auto' | 'on' | 'off'
export type GameAction = 'limit' | 'pause'

export interface Overview {
  jobs: Job[]
  downSpeed: number
  upSpeed: number
  game: { active: boolean; process: string | null; mode: GameModeSwitch; action: GameAction }
  categories: { id: string; name: string }[]
  vpn: VpnState
  /** Arrêt du PC à la fin : option active, et heure prévue (ms) si l'arrêt est programmé. */
  power: { shutdownWhenDone: boolean; shutdownAt: number | null }
}

export interface VpnState {
  mode: VpnMode
  /** off : pas de VPN · protected : tout passe par le VPN · blocked : VPN coupé, tout est bloqué */
  state: 'off' | 'protected' | 'blocked'
  adapter: string | null
  ip: string | null
  /** Protégé mais serveur du tunnel muet. */
  warning: string | null
}

export interface NetworkAdapter {
  name: string
  description: string
  up: boolean
  ipv4: string | null
  ipv6: string | null
  likelyVpn: boolean
}

export type TunnelServiceState = 'notInstalled' | 'stopped' | 'running' | 'outdated'

export interface TunnelInfo {
  service: TunnelServiceState
  config: { addresses: string[]; endpoint: string | null; peers: number; ipv6: boolean } | null
  status: { up: boolean; addresses: string[]; endpoint: string | null; handshakeAgeSecs: number | null; rxBytes: number; txBytes: number } | null
  lastError: string | null
}

export interface TorrentFile {
  index: number
  path: string
  length: number
  included: boolean
  progressBytes: number
  /** Raison de se méfier de ce fichier (extension dangereuse, nom trompeur), ou `null` s'il est inoffensif. */
  danger: string | null
}

export interface Preview {
  infoHash: string
  name: string | null
  totalBytes: number
  files: TorrentFile[]
}

export interface FeedStatus {
  id: string
  /** Dernière vérification (ms), `null` si jamais vérifié. */
  checkedAt: number | null
  error: string | null
  added: number
  lastAdded: string[]
  ready: boolean
}

export interface SpeedHistory {
  /** Octets/s, un point par seconde sur 5 min, du plus ancien au plus récent. */
  down: number[]
  up: number[]
}

export interface PieceMap {
  totalPieces: number
  /** Empaqueté 8 pièces par octet, poids fort en premier ; 1 = pièce présente. */
  bits: number[]
}

export interface Peer {
  address: string
  client: string | null
  connection: string | null
  downloaded: number
  uploaded: number
  downSpeed: number
  upSpeed: number
}

export interface Tracker {
  url: string
  /** idle : torrent arrêté, pas d'annonce · skipped : jamais contacté (voir `error`) */
  state: 'idle' | 'connecting' | 'working' | 'failing' | 'skipped'
  peers: number
  /** Sources complètes et clients de l'essaim selon le tracker (null s'il ne les donne pas). */
  seeders: number | null
  leechers: number | null
  error: string | null
  lastSuccessAt: number | null
  nextAnnounceAt: number | null
  /** Ajouté à la main : peut être retiré. */
  removable: boolean
}

export interface Category { id: string; name: string; folder: string }

export interface Settings {
  downloadDir: string
  /** Dossier des téléchargements en cours ('' : désactivé). */
  incompleteDir: string
  categories: Category[]
  limits: { downKbps: number; upKbps: number }
  queue: { maxActive: number; ignoreSlow: boolean; slowThresholdKbps: number }
  schedule: { enabled: boolean; startMinutes: number; endMinutes: number; days: number[]; downKbps: number; upKbps: number }
  gameMode: { mode: GameModeSwitch; processes: string[]; action: GameAction; downKbps: number; upKbps: number }
  notifications: { done: boolean; error: boolean }
  torrentPort: number
  utpEnabled: boolean
  maxPeersPerTorrent: number
  uploadSlots: number
  diskMarginMb: number
  seedWhenDone: boolean
  seeding: SeedingLimits
  closeToTray: boolean
  offerClipboardMagnets: boolean
  preventSleep: boolean
  scanDownloads: boolean
  markDownloads: boolean
  checkUpdates: boolean
  magnetPrevious: string | null
  torrentPrevious: string | null
  storageTo: { host: UploadHost; customHosts: CustomHost[]; expiryDays: number; deleteAfterUpload: boolean; maxDownloads: number }
  rss: {
    intervalMinutes: number
    feeds: { id: string; name: string; url: string; include: string; exclude: string; category: string | null; enabled: boolean; skipRepeats: boolean; regex: boolean }[]
  }
  vpn: { mode: VpnMode; adapter: string; portForwarding: boolean; proxyHost: string; proxyPort: number; proxyUser: string }
  privacy: { encryption: 'off' | 'prefer' | 'require'; hideAnnounces: boolean; hardenedMode: boolean }
  security: { excludedExtensions: string[] }
  blocklist: { enabled: boolean; source: string }
}

export interface SettingsView {
  settings: Settings
  secrets: { storageToToken: boolean; gofileToken: boolean; vikingfileUser: boolean; proxyPassword: boolean; customHostHeaders: string[] }
  startWithWindows: boolean
  magnetHandler: boolean
  listenPort: number | null
  externalPort: number | null
  defenderAvailable: boolean
  /** Réglages d'origine (boutons « valeurs par défaut »). */
  defaults: Settings
}

/** `null` : clé inchangée ; chaîne vide : clé effacée. */
export interface SecretsInput {
  storageToToken: string | null
  gofileToken: string | null
  vikingfileUser: string | null
  proxyPassword: string | null
  /** En-têtes modifiés des hébergeurs personnalisés, par identifiant (chaîne vide : effacer). */
  customHostHeaders: Record<string, string>
}

export interface AddOptions {
  category: string | null
  priority: Priority
  dest: Dest
  limitKbps: number
  onlyFiles: number[] | null
}

/** Envoi en ligne lancé depuis le menu d'un téléchargement terminé. */
export interface SendOptions {
  host: UploadHost
  /** Durée de vie et limite : storage.to seulement (ignorées par les autres services). */
  expiryDays: number
  /** 0 : sans limite. */
  maxDownloads: number
  deleteLocal: boolean
}

export interface AddReport { added: number; failed: string[]; errors: string[] }

/** Choix de la fenêtre « Créer un torrent ». */
export interface CreateOptions {
  /** Trackers, un par ligne (vide : le torrent se trouve par la DHT). */
  trackers: string
  /** Torrent privé (BEP 27), pour un tracker privé. */
  private: boolean
  category: string | null
}

/** Torrent créé et déjà partagé. */
export interface CreatedView { id: string; name: string; size: number; fileCount: number; magnet: string }

export interface PerfSnapshot {
  uptimeSecs: number
  cpuPercent: number
  memoryMb: number
  torrents: number
  peersLive: number
  downSpeed: number
  upSpeed: number
  listenPort: number | null
  diskFreeMb: number | null
}
