import { describe, expect, it } from 'vitest'
import { translate } from './i18n'

describe('translate', () => {
  it('returns the English key unchanged', () => {
    expect(translate('en')('Packages')).toBe('Packages')
  })

  it('translates known keys to Chinese', () => {
    expect(translate('zh')('Packages')).toBe('技能包')
    expect(translate('zh')('Settings')).toBe('设置')
  })

  it('fills placeholders in both languages', () => {
    expect(translate('en')('{count} packages', { count: 3 })).toBe('3 packages')
    expect(translate('zh')('{count} packages', { count: 3 })).toBe('3 个包')
    expect(translate('zh')('{id} disabled', { id: 'community' })).toBe('community 已停用')
  })

  it('falls back to the key when no Chinese entry exists', () => {
    expect(translate('zh')('Some untranslated text')).toBe('Some untranslated text')
  })
})
