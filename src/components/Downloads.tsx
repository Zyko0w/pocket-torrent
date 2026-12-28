import { useMemo, useState } from 'react'
import { Broom, MagnifyingGlass, Pause, Play, Tray } from '@phosphor-icons/react'
import { api, errorMessage, type Job, type Overview } from '../api'
import { plural } from '../format'
import { SORTS, loadSort, saveSort, searchJobs, sortJobs, tagsOf, withTag, type SortKey } from '../jobList'
import { AddDialog, type AddRequest } from './AddDialog'
import { CreateTorrentDialog } from './CreateTorrentDialog'
import { Composer } from './Composer'
import { Select } from './Select'
import { DeleteDialog } from './DeleteDialog'
import { JobRow } from './JobRow'
import { useToast } from './Toast'

interface DownloadsProps {
  view: 'active' | 'done'
  overview: Overview | null
  jobs: Job[]
  category: string
  refresh: () => void
  prefill: string | null
  onPrefillUsed: () => void
  onAdded: () => void
}

export function Downloads ({ view, overview, jobs, category, refresh, prefill, onPrefillUsed, onAdded }: DownloadsProps) {
  const toast = useToast()
  const [query, setQuery] = useState('')
  const [sort, setSort] = useState<SortKey>(loadSort)
  const [tag, setTag] = useState('')
  const [choosing, setChoosing] = useState<AddRequest | null>(null)
  const [deleting, setDeleting] = useState<Job | null>(null)
  const [creating, setCreating] = useState(false)

  const categories = overview?.categories ?? []
  const categoryNames = useMemo(() => new Map(categories.map((c) => [c.id, c.name])), [categories])
  const tags = tagsOf(jobs)
  // étiquette retirée partout, ou absente de cette vue : le filtre ne doit pas tout cacher
  const activeTag = tags.find((t) => t.toLowerCase() === tag.toLowerCase()) ?? ''
  const shown = sortJobs(searchJobs(withTag(jobs, activeTag), query), sort)
  const changeSort = (key: SortKey) => { setSort(key); saveSort(key) }
  const categoryName = category ? categoryNames.get(category) : null

  const confirmDelete = async (deleteFiles: boolean, deleteOnline: boolean, deleteSource: boolean) => {
    if (!deleting) return
    const target = deleting
    setDeleting(null)
    try {
      await api.remove(target.id, deleteFiles, deleteOnline, deleteSource)
      toast(deleteFiles || deleteOnline || deleteSource ? 'Téléchargement et fichiers supprimés' : 'Retiré de la liste')
      refresh()
    } catch (err) {
      toast(errorMessage(err))
    }
  }

  const bulk = async (action: 'pause' | 'resume' | 'clear') => {
    try {
      if (action === 'clear') {
        const count = await api.clearFinished()
        toast(count ? `${plural(count, 'téléchargement')} retiré${count > 1 ? 's' : ''} de la liste` : 'Rien à retirer')
      } else {
        const count = action === 'pause' ? await api.pauseAll() : await api.resumeAll()
        toast(action === 'pause' ? `${plural(count, 'téléchargement')} en pause` : `${plural(count, 'téléchargement')} repris`)
      }
      refresh()
    } catch (err) {
      toast(errorMessage(err))
    }
  }

  const active = view === 'active'

  return (
    <>
      <header className='page-head'>
        <div>
          <div className='crumbs eyebrow'>
            <span>/transferts</span><span>›</span><span>{active ? '/en-cours' : '/terminés'}</span>
            {categoryName && <><span>›</span><span>{categoryName}</span></>}
          </div>
          <h1 className='page-title'>
            {active ? 'En cours' : 'Terminés'}
            <span className='count-big'>{jobs.length}</span>
          </h1>
        </div>
        <div className='page-actions'>
          {active
            ? (
              <div className='btn-group' role='group' aria-label='Actions sur tous les téléchargements'>
                <button type='button' className='btn btn-ghost btn-sm' onClick={() => bulk('pause')}><Pause size={14} /> Tout en pause</button>
                <button type='button' className='btn btn-ghost btn-sm' onClick={() => bulk('resume')}><Play size={14} /> Tout reprendre</button>
              </div>
              )
            : (
              <button type='button' className='btn btn-ghost btn-sm' disabled={!jobs.some((j) => j.status === 'done')} onClick={() => bulk('clear')}>
                <Broom size={14} /> Vider la liste
              </button>
              )}
        </div>
      </header>

      {active && (
        <Composer
          prefill={prefill}
          onPrefillUsed={onPrefillUsed}
          categories={categories}
          defaultCategory={category}
          onChooseFiles={setChoosing}
          onAdded={onAdded}
          onCreateTorrent={() => setCreating(true)}
        />
      )}

      <div className='list-tools'>
        <label className='search-inline'>
          <MagnifyingGlass size={14} aria-hidden='true' />
          <span className='sr-only'>Rechercher un téléchargement</span>
          <input
            type='search'
            value={query}
            placeholder='Rechercher par nom ou lien'
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => { if (e.key === 'Escape') setQuery('') }}
          />
        </label>
        <span className='spacer' />
        {tags.length > 0 && (
          <Select
            compact ariaLabel='Filtrer par étiquette' value={activeTag} onChange={setTag}
            options={[{ value: '', label: 'Toutes les étiquettes' }, ...tags.map((t) => ({ value: t, label: `#${t}` }))]}
          />
        )}
        <Select
          compact ariaLabel='Trier' value={sort} onChange={(v) => changeSort(v as SortKey)}
          options={SORTS.map((s) => ({ value: s.key, label: s.label }))}
        />
      </div>

      {shown.length
        ? (
          <ul className='jobs' aria-label={active ? 'Téléchargements en cours' : 'Téléchargements terminés'}>
            {shown.map((job) => (
              <JobRow
                key={job.id}
                job={job}
                categoryName={job.category ? categoryNames.get(job.category) ?? null : null}
                onDelete={setDeleting}
                onChanged={refresh}
              />
            ))}
          </ul>
          )
        : (
          <div className='empty'>
            <Tray size={28} />
            <p>{query ? `Aucun téléchargement ne correspond à « ${query} ».` : active ? 'Aucun téléchargement en cours. Colle un lien ci-dessus ou glisse un .torrent dans la fenêtre.' : 'Rien de terminé pour l’instant.'}</p>
          </div>
          )}

      <AddDialog request={choosing} onClose={() => setChoosing(null)} onAdded={(name) => { toast(`« ${name} » ajouté`); onAdded() }} />
      <DeleteDialog job={deleting} onCancel={() => setDeleting(null)} onConfirm={confirmDelete} />
      <CreateTorrentDialog open={creating} onClose={() => setCreating(false)} onCreated={onAdded} />
    </>
  )
}
