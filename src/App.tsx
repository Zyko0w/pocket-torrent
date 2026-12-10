import { useCallback, useEffect, useState } from 'react'
import { ShieldWarning, WarningCircle } from '@phosphor-icons/react'
import { listen } from '@tauri-apps/api/event'
import { api, isFinished, type Overview } from './api'
import { useInterval } from './hooks'
import { SettingsView, type SettingsTab } from './components/SettingsView'
import { ToastProvider } from './components/Toast'
import { UpdateBanner } from './components/UpdateBanner'
import { LinkHandlerPrompt } from './components/LinkHandlerPrompt'
import { ClipboardPrompt } from './components/ClipboardPrompt'
import { DropZone } from './components/DropZone'
import { ShutdownBanner } from './components/PowerControls'
import { takeLaunchLinks } from './launchLinks'
import { Sidebar } from './components/Sidebar'
import { Downloads } from './components/Downloads'
import type { View } from './navigation'

export default function App () {
  const [view, setView] = useState<View>('active')
  const [settingsTab, setSettingsTab] = useState<SettingsTab>('general')
  const [category, setCategory] = useState('')
  const [overview, setOverview] = useState<Overview | null>(null)
  const [offline, setOffline] = useState(false)
  const [prefill, setPrefill] = useState<string | null>(null)

  const refresh = useCallback(async () => {
    try {
      setOverview(await api.overview())
      setOffline(false)
    } catch {
      setOffline(true)
    }
  }, [])

  useInterval(refresh, 1000)

  // lien magnet ou fichier .torrent reçu au lancement, ou transmis par une autre ouverture de Pocket Torrent
  useEffect(() => {
    const stopTaking = takeLaunchLinks(api.takeLaunchLinks, (links) => {
      setView('active')
      setPrefill(links.join('\n'))
    })
    const unlisten = listen<string>('link-received', (event) => {
      setView('active')
      setPrefill(event.payload)
    })
    return () => {
      stopTaking()
      unlisten.then((stop) => stop())
    }
  }, [])

  // catégorie supprimée dans les réglages
  const categories = overview?.categories
  useEffect(() => { if (category && categories && !categories.some((c) => c.id === category)) setCategory('') }, [categories, category])

  const onPrefillUsed = useCallback(() => setPrefill(null), [])

  const onDropped = useCallback((items: string[]) => {
    setView('active')
    setPrefill(items.join('\n'))
  }, [])

  const inCategory = (overview?.jobs ?? []).filter((j) => !category || j.category === category)
  const activeJobs = inCategory.filter((j) => !isFinished(j))
  const doneJobs = inCategory.filter(isFinished)

  return (
    <ToastProvider>
      <DropZone onDropped={onDropped} />
      <LinkHandlerPrompt />
      <div className='app'>
        <Sidebar
          view={view}
          onView={setView}
          overview={overview}
          counts={{ active: activeJobs.length, done: doneJobs.length }}
          category={category}
          onCategory={setCategory}
          onOpenVpn={() => { setSettingsTab('network'); setView('settings') }}
          refresh={refresh}
        />
        <main className='content'>
          <div className='wrap'>
            {offline && (
              <div className='banner danger' role='alert'><WarningCircle size={16} /> Le moteur de téléchargement ne répond pas.</div>
            )}
            <UpdateBanner />
            <ClipboardPrompt onEdit={(link) => { setView('active'); setPrefill(link) }} onAdded={() => { setView('active'); refresh() }} />
            <ShutdownBanner overview={overview} refresh={refresh} />
            {overview?.vpn.state === 'blocked' && view !== 'settings' && (
              <div className='banner danger' role='status'>
                <ShieldWarning size={16} /> VPN coupé : les téléchargements sont en pause et rien ne passe sans lui. Ils reprendront dès son retour.
              </div>
            )}
            {view === 'settings'
              ? <SettingsView tab={settingsTab} onTabChange={setSettingsTab} onSaved={refresh} />
              : (
                <Downloads
                  key={view}
                  view={view}
                  overview={overview}
                  jobs={view === 'active' ? activeJobs : doneJobs}
                  category={category}
                  refresh={refresh}
                  prefill={prefill}
                  onPrefillUsed={onPrefillUsed}
                  onAdded={() => { setView('active'); refresh() }}
                />
                )}
          </div>
        </main>
      </div>
    </ToastProvider>
  )
}
