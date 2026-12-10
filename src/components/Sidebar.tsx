import { ArrowDown, ArrowUp, CheckCircle, DownloadSimple, GameController, GearSix, Tag } from '@phosphor-icons/react'
import { api, errorMessage, type GameModeSwitch, type Overview } from '../api'
import { formatSpeed } from '../format'
import { Logo } from './Logo'
import { useToast } from './Toast'
import { SpeedChart } from './SpeedChart'
import { ShutdownToggle } from './PowerControls'
import type { View } from '../navigation'

const GAME_MODES: { mode: GameModeSwitch; short: string; label: string }[] = [
  { mode: 'auto', short: 'Auto', label: 'Automatique : s’active quand un jeu de la liste est lancé' },
  { mode: 'on', short: 'On', label: 'Toujours activé' },
  { mode: 'off', short: 'Off', label: 'Désactivé' }
]

interface SidebarProps {
  view: View
  onView: (view: View) => void
  overview: Overview | null
  counts: { active: number; done: number }
  category: string
  onCategory: (id: string) => void
  onOpenVpn: () => void
  refresh: () => void
}

export function Sidebar ({ view, onView, overview, counts, category, onCategory, onOpenVpn, refresh }: SidebarProps) {
  const toast = useToast()
  const categories = overview?.categories ?? []
  const vpn = overview?.vpn
  const game = overview?.game
  const isList = view !== 'settings'

  const vpnInfo = !vpn || vpn.state === 'off'
    ? null
    : vpn.state === 'protected' && vpn.warning
      ? { dot: 'warn', text: 'VPN sans réponse', title: `${vpn.warning} Rien ne sort sans le VPN : les téléchargements attendent.` }
      : vpn.state === 'protected'
        ? { dot: 'ok', text: `${vpn.mode === 'proxy' ? 'Proxy' : 'VPN'} · ${vpn.adapter ?? 'actif'}`, title: `Téléchargements protégés${vpn.ip ? ` (${vpn.ip})` : ''}` }
        : { dot: 'bad', text: 'VPN coupé', title: 'Tous les téléchargements sont bloqués jusqu’à son retour' }

  const setGameMode = async (mode: GameModeSwitch) => {
    try {
      await api.setGameMode(mode)
      refresh()
    } catch (err) {
      toast(errorMessage(err))
    }
  }

  return (
    <aside className='sidebar'>
      <div className='brand'>
        <Logo size={30} />
        <span className='brand-name'>Pocket<span>.</span>Torrent</span>
      </div>

      <nav className='side-scroll' aria-label='Sections'>
        <div className='nav-group'>Transferts</div>
        <button type='button' className='nav-item' aria-current={view === 'active' ? 'page' : undefined} onClick={() => onView('active')}>
          <DownloadSimple size={16} /> <span className='nav-label'>En cours</span> <span className='count'>{counts.active}</span>
        </button>
        <button type='button' className='nav-item' aria-current={view === 'done' ? 'page' : undefined} onClick={() => onView('done')}>
          <CheckCircle size={16} /> <span className='nav-label'>Terminés</span> <span className='count'>{counts.done}</span>
        </button>

        {categories.length > 0 && (
          <>
            <div className='nav-group'>Catégories</div>
            <button
              type='button' className='nav-item' aria-current={isList && category === '' ? 'true' : undefined}
              onClick={() => { onCategory(''); if (!isList) onView('active') }}
            >
              <Tag size={16} /> <span className='nav-label'>Toutes</span>
            </button>
            {categories.map((c) => (
              <button
                key={c.id} type='button' className='nav-item' aria-current={isList && category === c.id ? 'true' : undefined}
                onClick={() => { onCategory(c.id); if (!isList) onView('active') }}
              >
                <Tag size={16} /> <span className='nav-label'>{c.name}</span>
              </button>
            ))}
          </>
        )}

        <div className='nav-group'>Application</div>
        <button type='button' className='nav-item' aria-current={view === 'settings' ? 'page' : undefined} onClick={() => onView('settings')}>
          <GearSix size={16} /> <span className='nav-label'>Réglages</span>
        </button>
      </nav>

      <div className='side-status'>
        <div className='speed-block' aria-label='Vitesses totales'>
          <div className={`speed${(overview?.downSpeed ?? 0) > 0 ? ' moving' : ''}`} title='Réception totale'>
            <span className='eyebrow'><ArrowDown size={11} /> Réception</span>
            <b>{formatSpeed(overview?.downSpeed ?? 0)}</b>
          </div>
          <div className={`speed${(overview?.upSpeed ?? 0) > 0 ? ' moving' : ''}`} title='Envoi total'>
            <span className='eyebrow'><ArrowUp size={11} /> Envoi</span>
            <b>{formatSpeed(overview?.upSpeed ?? 0)}</b>
          </div>
        <SpeedChart compact />
        </div>
        {vpnInfo && (
          <button type='button' className='status-row' title={vpnInfo.title} onClick={onOpenVpn}>
            <span className={`dot ${vpnInfo.dot}`} aria-hidden='true' />
            <span className='status-text'>{vpnInfo.text}</span>
          </button>
        )}
        {game && (
          <div className='status-row' title={game.active ? `Mode jeu actif : ${game.action === 'pause' ? 'téléchargements en pause' : 'vitesse limitée'}` : 'Mode jeu inactif'}>
            <GameController size={15} weight={game.active ? 'fill' : 'regular'} className={game.active ? 'tone-active' : undefined} aria-hidden='true' />
            <span className='status-text'>{game.active ? <b>{game.process ?? 'Jeu en cours'}</b> : 'Mode jeu'}</span>
            <div className='segmented' role='radiogroup' aria-label='Mode jeu'>
              {GAME_MODES.map(({ mode, short, label }) => (
                <button
                  key={mode} type='button' role='radio' aria-checked={game.mode === mode} title={label}
                  onClick={() => { if (game.mode !== mode) setGameMode(mode) }}
                >
                  {short}
                </button>
              ))}
            </div>
          </div>
        )}
        <ShutdownToggle overview={overview} refresh={refresh} />
      </div>
    </aside>
  )
}
