import { describe, expect, it } from 'vitest'
import { skillHaystack } from './search'

const skill = {
  name: 'Code-Review',
  source_id: 'claude-personal',
  description: 'Review a diff',
  keywords: ['Security', 'a11y']
}

describe('skillHaystack', () => {
  it('matches name, description, source and keywords case-insensitively', () => {
    expect(skillHaystack(skill)).toContain('code-review')
    expect(skillHaystack(skill)).toContain('review a diff')
    expect(skillHaystack(skill)).toContain('claude-personal')
    expect(skillHaystack(skill)).toContain('security')
  })

  it('tolerates records without keywords', () => {
    expect(skillHaystack({ name: 'x', source_id: 'agents' })).toBe('x  agents ')
  })
})
