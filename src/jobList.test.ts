import { describe, expect, it } from 'vitest'
import { tagsOf, withTag } from './jobList'
import { makeJob } from './test/job'

describe('étiquettes', () => {
  const jobs = [makeJob({ id: 'a', tags: ['Film', 'à voir'] }), makeJob({ id: 'b', tags: ['film'] }), makeJob({ id: 'c' })]

  it('liste sans doublon et triée', () => expect(tagsOf(jobs)).toEqual(['à voir', 'Film']))

  it('filtre sans tenir compte des majuscules', () => {
    expect(withTag(jobs, 'FILM').map((j) => j.id)).toEqual(['a', 'b'])
    expect(withTag(jobs, '')).toHaveLength(3)
  })
})
