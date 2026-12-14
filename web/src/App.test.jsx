import { describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import App from './App'

function skill(name, description, keywords) {
  return {
    name,
    source_id: 'claude-personal',
    path: `/tmp/${name}`,
    entry_path: `/tmp/${name}`,
    is_symlink: false,
    link_target: null,
    broken: false,
    description,
    desc_chars: description.length,
    content_hash: 'h',
    mtime: 1,
    version: null,
    keywords
  }
}

const mapPayload = {
  skills: [
    skill('alpha', 'does alpha', ['security']),
    skill('beta', 'does beta', [])
  ],
  edges: [],
  checks: [],
  scan_errors: [],
  project_docs: [],
  scan: { scanning: false, scanned_ago_secs: 2, duration_ms: 4, cache_hits: 0, cache_misses: 2 }
}

function mockFetch() {
  global.fetch = vi.fn((url, init) => {
    let body = {}
    if (url === '/api/map') body = mapPayload
    else if (url === '/api/packages') body = { packages: [], targets: [] }
    else if (url === '/api/sources') body = { sources: [] }
    else if (init?.method === 'POST') body = { ok: true }
    return Promise.resolve({ json: () => Promise.resolve(body) })
  })
}

describe('console', () => {
  it('switches language and theme from Settings', async () => {
    mockFetch()
    render(<App />)
    await screen.findByRole('heading', { name: 'Overview' })

    fireEvent.click(screen.getAllByRole('button', { name: 'Settings' })[0])
    await screen.findByRole('heading', { name: 'Settings' })

    fireEvent.click(screen.getByRole('button', { name: '简体中文' }))
    await screen.findByRole('heading', { name: '设置' })
    expect(localStorage.getItem('skillhub.lang')).toBe('zh')
    expect(screen.getByText('技能市场')).toBeTruthy()

    fireEvent.click(screen.getByRole('button', { name: 'English' }))
    await screen.findByRole('heading', { name: 'Settings' })
    expect(localStorage.getItem('skillhub.lang')).toBe('en')

    fireEvent.click(screen.getByRole('button', { name: 'Dark' }))
    await waitFor(() => {
      expect(document.documentElement.getAttribute('theme-mode')).toBe('dark')
    })
    expect(localStorage.getItem('skillhub.theme')).toBe('dark')

    fireEvent.click(screen.getByRole('button', { name: 'Light' }))
    await waitFor(() => {
      expect(document.documentElement.getAttribute('theme-mode')).toBeNull()
    })
  })

  it('filters local skills by name, description and keywords', async () => {
    mockFetch()
    render(<App />)
    await screen.findByRole('heading', { name: 'Overview' })

    fireEvent.click(screen.getAllByRole('button', { name: 'My skills' })[0])
    await screen.findByRole('heading', { name: 'Local skills' })
    expect(screen.getByText('alpha')).toBeTruthy()
    expect(screen.getByText('beta')).toBeTruthy()

    const input = screen.getByPlaceholderText('Search name / description / source')
    fireEvent.change(input, { target: { value: 'security' } })
    await waitFor(() => {
      expect(screen.queryByText('beta')).toBeNull()
    })
    expect(screen.getByText('alpha')).toBeTruthy()
  })
})
