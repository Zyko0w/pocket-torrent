import { describe, expect, it } from 'vitest'
import { torrentFileName } from './format'

describe('torrentFileName', () => {
  it('nom du torrent, sans caractère interdit par Windows', () => {
    expect(torrentFileName('Mon logiciel')).toBe('Mon logiciel.torrent')
    expect(torrentFileName('a/b:c*?"<>|d')).toBe('a_b_c______d.torrent')
    expect(torrentFileName('Saison 1...')).toBe('Saison 1.torrent')
    expect(torrentFileName('  ')).toBe('torrent.torrent')
  })
})
