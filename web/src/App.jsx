import { createContext, useCallback, useContext, useEffect, useMemo, useState } from 'react'
import {
  Alert,
  Checkbox,
  Breadcrumb,
  Button,
  Card,
  H1,
  H2,
  Input,
  Menu,
  Modal,
  SearchBox,
  Table,
  Tag,
  Tabs,
  TabPanel,
  Text,
  Upload
} from 'tea-component'
import { translate } from './i18n'
import { skillHaystack } from './search'

const T = createContext((text) => text)
const useT = () => useContext(T)

const TARGETS = ['agents', 'claude', 'cline', 'windsurf', 'cursor']
const MenuGroup = Menu.Group
const MenuItem = Menu.Item

const NAV = [
  {
    title: 'Marketplace',
    items: [
      ['market', 'Overview', 'market'],
      ['remote', 'Sources', 'globe']
    ]
  },
  {
    title: 'Local',
    items: [
      ['home', 'Local skills', 'layers'],
      ['checks', 'Health checks', 'shield']
    ]
  },
  {
    title: 'System',
    items: [
      ['about', 'About', 'info'],
      ['settings', 'Settings', 'gear']
    ]
  }
]

const ICONS = {
  market: (
    <>
      <path d="M6 8h12l-1.2 12H7.2L6 8z" />
      <path d="M9 8V6a3 3 0 0 1 6 0v2" />
    </>
  ),
  globe: (
    <>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M3.5 12h17M12 3.5c2.5 2.4 3.8 5.4 3.8 8.5s-1.3 6.1-3.8 8.5c-2.5-2.4-3.8-5.4-3.8-8.5s1.3-6.1 3.8-8.5z" />
    </>
  ),
  layers: (
    <>
      <path d="M12 3.5 20.5 8 12 12.5 3.5 8 12 3.5z" />
      <path d="M3.5 12.5 12 17l8.5-4.5" />
      <path d="M3.5 16.5 12 21l8.5-4.5" />
    </>
  ),
  shield: (
    <>
      <path d="M12 3.5 19 6v5.5c0 4.2-2.9 7.4-7 9-4.1-1.6-7-4.8-7-9V6l7-2.5z" />
      <path d="m9 11.8 2 2 4-4" />
    </>
  ),
  info: (
    <>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M12 11v5.5M12 8h.01" />
    </>
  ),
  gear: (
    <>
      <circle cx="12" cy="12" r="3" />
      <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" />
    </>
  )
}

function SideIcon({ name }) {
  return (
    <svg
      width="16" height="16" viewBox="0 0 24 24" fill="none"
      stroke="currentColor" strokeWidth="1.6"
      strokeLinecap="round" strokeLinejoin="round"
    >
      {ICONS[name] || null}
    </svg>
  )
}

function fmtStamp(value) {
  if (!value) return '—'
  const n = Number(value)
  if (!Number.isFinite(n) || n <= 0) return String(value)
  return new Date(n * 1000).toLocaleString()
}

function summaryOf(checks, id) {
  const check = checks.find((c) => c.check_id === id)
  if (!check) return {}
  const out = {}
  for (const part of check.summary.split(/\s+/)) {
    const [k, v] = part.split('=')
    if (k) out[k] = v
  }
  return out
}

function TopBar({ status, onRescan, onNav, onSearch, view }) {
  const t = useT()
  return (
    <header className="topbar">
      <div className="tb-left">
        <div className="tb-brand">
          <span className="tb-logo">S</span>
          <Text theme="strong">SkillsHub</Text>
        </div>
        <span className="tb-sep" />
        <Button className={`tb-tab ${view === 'market' ? 'on' : ''}`} type="text" size="small" onClick={() => onNav("market")}>{t('Console')}</Button>
        <Button className={`tb-tab ${view === 'home' ? 'on' : ''}`} type="text" size="small" onClick={() => onNav("home")}>{t('My skills')}</Button>
      </div>
      <div className="tb-search">
        <SearchBox placeholder={t('Search skills, packages, sources')} onSearch={onSearch} />
      </div>
      <div className="tb-right">
        <Button className={`tb-tab ${view === 'settings' ? 'on' : ''}`} type="text" size="small" onClick={() => onNav("settings")}>{t('Settings')}</Button>
        <Button className={`tb-tab ${view === 'help' ? 'on' : ''}`} type="text" size="small" onClick={() => onNav("help")}>{t('Help')}</Button>
        <Button className={`tb-tab ${view === 'docs' ? 'on' : ''}`} type="text" size="small" onClick={() => onNav("docs")}>{t('Docs')}</Button>
        <Text theme="weak">
          {status?.scanning ? t('Scanning…') : status ? t('Scanned {secs}s ago', { secs: status.scanned_ago_secs }) : '—'}
        </Text>
        <Button type="primary" size="small" onClick={onRescan}>{t('Rescan')}</Button>
      </div>
    </header>
  )
}

function Sidebar({ view, onNav, collapsed, onToggle }) {
  const t = useT()
  return (
    <aside className="sidebar">
      <div className="side-product">Skill Hub</div>
      <Menu>
        {NAV.map((group) => (
          <MenuGroup key={group.title} title={t(group.title)}>
            {group.items.map(([id, label, icon]) => (
              <MenuItem
                key={id}
                title={t(label)}
                icon={<SideIcon name={icon} />}
                selected={view === id}
                onClick={() => onNav(id)}
              />
            ))}
          </MenuGroup>
        ))}
      </Menu>
      <div className="side-collapse" onClick={onToggle}>{collapsed ? '»' : `«  ${t('Collapse')}`}</div>
    </aside>
  )
}

function Stat({ label, value, tone }) {
  return (
    <Card bordered className="stat-card">
      <Text theme="weak">{label}</Text>
      <div className={`stat-value ${tone || ''}`}>
        <Text theme="text">{value}</Text>
      </div>
    </Card>
  )
}

export default function App() {
  const [data, setData] = useState(null)
  const [status, setStatus] = useState(null)
  const [error, setError] = useState('')
  const [view, setView] = useState('market')
  const [query, setQuery] = useState('')
  const [searchTerm, setSearchTerm] = useState('')
  const [onlyBroken, setOnlyBroken] = useState(false)
  const [selected, setSelected] = useState(null)
  const [pkgSel, setPkgSel] = useState(null)
  const [packages, setPackages] = useState([])
  const [installing, setInstalling] = useState(null)
  const [installTargets, setInstallTargets] = useState(['agents', 'claude'])
  const [toast, setToast] = useState('')
  const [collapsed, setCollapsed] = useState(false)
  const [sources, setSources] = useState([])
  const [newSourceUrl, setNewSourceUrl] = useState('')
  const [remoteSourceUrl, setRemoteSourceUrl] = useState('')
  const [remotePackages, setRemotePackages] = useState([])
  const [remoteLoading, setRemoteLoading] = useState(false)
  const [lang, setLang] = useState(() => {
    const saved = localStorage.getItem('skillhub.lang')
    if (saved === 'en' || saved === 'zh') return saved
    return (navigator.language || '').toLowerCase().startsWith('zh') ? 'zh' : 'en'
  })
  const [theme, setTheme] = useState(() => {
    const saved = localStorage.getItem('skillhub.theme')
    return saved === 'dark' ? 'dark' : 'light'
  })

  useEffect(() => {
    localStorage.setItem('skillhub.lang', lang)
    document.documentElement.lang = lang === 'zh' ? 'zh-CN' : 'en'
  }, [lang])

  useEffect(() => {
    localStorage.setItem('skillhub.theme', theme)
    const root = document.documentElement
    if (theme === 'dark') root.setAttribute('theme-mode', 'dark')
    else root.removeAttribute('theme-mode')
  }, [theme])

  const t = useMemo(() => translate(lang), [lang])

  const crumbs = useMemo(() => ({
    market: [t('Marketplace'), t('Overview')],
    remote: [t('Marketplace'), t('Sources')],
    home: [t('Local'), t('Local skills')],
    checks: [t('Local'), t('Health checks')],
    about: [t('System'), t('About')],
    settings: [t('System'), t('Settings')],
    search: [t('Search'), t('Results')],
    skill: [t('Local'), t('Skill detail')],
    help: [t('Help'), t('Getting started')],
    docs: [t('Help'), t('API reference')],
    package: [t('Marketplace'), t('Package detail')]
  }), [t])

  const loadMap = useCallback(() => {
    fetch('/api/map')
      .then((r) => r.json())
      .then((d) => {
        if (d.scanning && (!d.skills || d.skills.length === 0)) {
          setStatus({ scanning: true })
          return
        }
        setData(d)
        setStatus(d.scan || null)
      })
      .catch((e) => setError(String(e)))
  }, [])

  const loadPackages = useCallback(() => {
    fetch('/api/packages')
      .then((r) => r.json())
      .then((d) => setPackages(d.packages || []))
      .catch(() => {})
  }, [])

  const loadSources = useCallback(() => {
    fetch('/api/sources')
      .then((r) => r.json())
      .then((d) => setSources(d.sources || []))
      .catch(() => {})
  }, [])

  useEffect(() => {
    loadMap()
    loadPackages()
    loadSources()
  }, [loadMap, loadPackages, loadSources])

  useEffect(() => {
    if (!status || !status.scanning) return
    const timer = setInterval(loadMap, 1200)
    return () => clearInterval(timer)
  }, [status, loadMap])

  const flash = (msg) => {
    setToast(msg)
    setTimeout(() => setToast(''), 2600)
  }

  const rescan = async () => {
    setStatus({ scanning: true })
    await fetch('/api/rescan', { method: 'POST' })
    loadMap()
  }

  const derived = useMemo(() => {
    if (!data) return null
    const broken = summaryOf(data.checks, 'broken_links')
    const dup = summaryOf(data.checks, 'duplicates')
    const drift = summaryOf(data.checks, 'doc_drift')
    const budget = summaryOf(data.checks, 'listing_budget')
    return {
      skills: data.skills.length,
      edges: data.edges.length,
      sources: new Set(data.skills.map((s) => s.source_id)).size,
      broken: Number(broken.broken ?? 0),
      duplicates: Number(dup.duplicates ?? 0),
      drifted: Number(dup.drifted ?? 0),
      doc_drift: Number(drift.diverged ?? 0),
      dropped: Number(budget.dropped_estimate ?? 0)
    }
  }, [data])

  const rows = useMemo(() => {
    if (!data) return []
    const needle = query.trim().toLowerCase()
    return data.skills
      .filter((s) => {
        if (onlyBroken && !s.broken) return false
        if (!needle) return true
        return skillHaystack(s).includes(needle)
      })
      .slice(0, 300)
  }, [data, query, onlyBroken])

  const searchSkillRows = useMemo(() => {
    const needle = searchTerm.trim().toLowerCase()
    if (!needle || !data) return []
    return data.skills.filter((s) => skillHaystack(s).includes(needle))
  }, [data, searchTerm])

  const searchPackageRows = useMemo(() => {
    const needle = searchTerm.trim().toLowerCase()
    if (!needle) return []
    return packages.filter(
      (p) =>
        p.name.toLowerCase().includes(needle) ||
        (p.description || '').toLowerCase().includes(needle)
    )
  }, [packages, searchTerm])

  const packagesInstalled = packages.filter((p) => p.installed.length > 0).length

  const doInstall = async () => {
    if (!installing) return
    const res = await fetch('/api/install', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ name: installing.name, targets: installTargets })
    }).then((r) => r.json())
    setInstalling(null)
    flash(res.errors?.length
      ? t('Install failed: {errors}', { errors: res.errors.join('; ') })
      : t('Installed into {targets}', { targets: res.installed.map((i) => i.target).join(', ') }))
    loadPackages()
  }

  const addSource = async () => {
    const url = newSourceUrl.trim()
    if (!url) return
    const res = await fetch('/api/sources/add', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ url })
    }).then((r) => r.json())
    if (res.ok) {
      flash(t('Added {id}', { id: res.source.id }))
      setNewSourceUrl('')
      loadSources()
    } else flash(t('Add failed: {error}', { error: res.error }))
  }

  const removeSource = async (id) => {
    const res = await fetch('/api/sources/remove', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ id })
    }).then((r) => r.json())
    if (res.ok) { flash(t('Removed {id}', { id })); loadSources() }
    else flash(t('Remove failed: {error}', { error: res.error }))
  }

  const toggleSource = async (entry) => {
    const res = await fetch('/api/sources/toggle', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ id: entry.id, enabled: !entry.enabled })
    }).then((r) => r.json())
    if (res.ok) {
      flash(t(entry.enabled ? '{id} disabled' : '{id} enabled', { id: entry.id }))
      loadSources()
    } else flash(t('Action failed: {error}', { error: res.error }))
  }

  const syncSource = async (entry) => {
    setRemoteLoading(true)
    setRemotePackages([])
    setRemoteSourceUrl(entry.url)
    const res = await fetch('/api/sources/sync', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ id: entry.id })
    }).then((r) => r.json()).catch((e) => ({ ok: false, error: String(e) }))
    setRemoteLoading(false)
    if (res.ok) {
      setRemotePackages(res.packages || [])
      flash(t('{id} synced {count} packages', { id: entry.id, count: res.count }))
      loadSources()
    } else flash(t('Sync failed: {error}', { error: res.error }))
  }

  const installRemote = async (name) => {
    flash(t('Fetching {name}…', { name }))
    const res = await fetch('/api/remote/install', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ source: remoteSourceUrl, name, targets: ['agents', 'claude'] })
    }).then((r) => r.json())
    if (res.ok) {
      flash(t('{name} installed', { name }))
      loadPackages()
    } else flash(t('Install failed: {error}', { error: res.error }))
  }

  const [c1, c2] = crumbs[view] || []

  const go = (v) => {
    setView(v)
    window.scrollTo({ top: 0 })
  }

  const onSearch = (term) => {
    const next = (term || '').trim()
    if (!next) return
    setSearchTerm(next)
    go('search')
  }

  const packageColumns = [
    { key: 'name', header: t('Package'), render: (r) => <Text theme="strong">{r.name}</Text> },
    { key: 'latest', header: t('Version'), width: 110, render: (r) => `v${r.latest}` },
    { key: 'description', header: t('Description'), render: (r) => <Text theme="weak" className="desc-text">{r.description || '—'}</Text> },
    {
      key: 'installed',
      header: t('Installed'),
      width: 220,
      render: (r) =>
        r.installed.length ? (
          <span className="tags-inline">{r.installed.map((tag) => <Tag key={tag} theme="success">{tag}</Tag>)}</span>
        ) : (
          <Text theme="weak">{t('Not installed')}</Text>
        )
    },
    {
      key: 'ops',
      header: t('Actions'),
      width: 170,
      render: (r) => (
        <span className="tags-inline">
          <Button size="small" type="text" onClick={() => { setPkgSel({ name: r.name }); go('package') }}>
            {t('Details')}
          </Button>
          <Button size="small" type="primary" onClick={() => setInstalling(r)}>{t('Install')}</Button>
        </span>
      )
    }
  ]

  const sourceColumns = [
    { key: 'name', header: t('Name'), width: 180, render: (r) => <Text theme="strong">{r.name}</Text> },
    { key: 'url', header: t('URL'), render: (r) => <Text theme="weak">{r.url}</Text> },
    {
      key: 'enabled',
      header: t('Status'),
      width: 90,
      render: (r) => (r.enabled ? <Tag theme="success">{t('Enabled')}</Tag> : <Tag>{t('Disabled')}</Tag>)
    },
    { key: 'package_count', header: t('Package count'), width: 80, render: (r) => (r.package_count ?? '—') },
    { key: 'last_sync', header: t('Last sync'), width: 160, render: (r) => fmtStamp(r.last_sync) },
    {
      key: 'ops',
      header: t('Actions'),
      width: 230,
      render: (r) => (
        <span className="tags-inline">
          <Button size="small" type="primary" onClick={() => syncSource(r)} disabled={remoteLoading}>
            {t('Sync')}
          </Button>
          <Button size="small" type="text" onClick={() => toggleSource(r)}>
            {r.enabled ? t('Disable') : t('Enable')}
          </Button>
          <Button size="small" type="text" onClick={() => removeSource(r.id)}>{t('Remove')}</Button>
        </span>
      )
    }
  ]

  const remoteColumns = [
    { key: 'name', header: t('Package'), width: 240, render: (r) => <Text theme="strong">{r.name}</Text> },
    { key: 'version', header: t('Version'), width: 160, render: (r) => `v${r.version} · ${r.kind}` },
    { key: 'description', header: t('Description'), render: (r) => <Text theme="weak" className="desc-text">{r.description || '—'}</Text> },
    {
      key: 'ops',
      header: t('Actions'),
      width: 120,
      render: (r) => <Button size="small" onClick={() => installRemote(r.name)}>{t('Install')}</Button>
    }
  ]

  const skillColumns = [
    { key: 'name', header: t('Name'), width: 220, render: (r) => <Text theme="strong">{r.name}</Text> },
    { key: 'source', header: t('Source'), width: 300, render: (r) => <Text theme="weak">{r.source_id}</Text> },
    { key: 'desc', header: t('Description'), render: (r) => <Text theme="weak" className="desc-text">{r.description || '—'}</Text> },
    {
      key: 'state',
      header: t('Status'),
      width: 100,
      render: (r) =>
        r.broken ? <Tag theme="error">{t('Broken')}</Tag> : r.is_symlink ? <Tag theme="primary">{t('Symlink')}</Tag> : <Tag>{t('Directory')}</Tag>
    },
    {
      key: 'ops',
      header: t('Actions'),
      width: 90,
      render: (r) => (
        <Button size="small" type="text" onClick={() => { setSelected(r); go('skill') }}>{t('Details')}</Button>
      )
    }
  ]

  const searchPackageColumns = [
    { key: 'name', header: t('Package'), render: (r) => <Text theme="strong">{r.name}</Text> },
    { key: 'latest', header: t('Version'), width: 110, render: (r) => `v${r.latest}` },
    { key: 'description', header: t('Description'), render: (r) => <Text theme="weak" className="desc-text">{r.description || '—'}</Text> },
    {
      key: 'installed',
      header: t('Installed'),
      width: 220,
      render: (r) => {
        const installed = r.installed || []
        return installed.length ? (
          <span className="tags-inline">{installed.map((tag) => <Tag key={tag} theme="success">{tag}</Tag>)}</span>
        ) : (
          <Text theme="weak">{t('Not installed')}</Text>
        )
      }
    },
    {
      key: 'ops',
      header: t('Actions'),
      width: 90,
      render: (r) => (
        <Button size="small" type="text" onClick={() => { setPkgSel({ name: r.name }); go('package') }}>{t('Details')}</Button>
      )
    }
  ]

  return (
    <T.Provider value={t}>
      <div className={`console ${collapsed ? 'collapsed' : ''}`}>
        <TopBar status={status} onRescan={rescan} onNav={go} onSearch={onSearch} view={view} />
        <div className="console-body">
          <Sidebar view={view} onNav={go} collapsed={collapsed} onToggle={() => setCollapsed((v) => !v)} />
          <main className="content">
            <div className="announce">
              <span>{t('Publish a skill package once, install it into all five agents. Add external marketplaces under Sources.')}</span>
              <a onClick={() => go('remote')}>{t('Learn more ›')}</a>
            </div>
            <Breadcrumb>
              <Breadcrumb.Item>{c1}</Breadcrumb.Item>
              <Breadcrumb.Item current>{c2}</Breadcrumb.Item>
            </Breadcrumb>

            {error && <Alert type="error" visible>{t('Load failed: {error}', { error })}</Alert>}

            {view === 'market' && (
              <>
                <div className="page-head">
                  <div>
                    <H1>{t('Overview')}</H1>
                    <div className="page-sub">{t('Local package registry · publish, version and distribute')}</div>
                  </div>
                  <div className="page-actions">
                    <StaticUpload onDone={(msg) => { flash(msg); loadPackages() }} />
                    <Button type="primary" onClick={loadPackages}>{t('Refresh')}</Button>
                  </div>
                </div>

                <div className="stats-row">
                  <Stat label={t('Published')} value={packages.length} />
                  <Stat label={t('Installed')} value={packagesInstalled} />
                  <Stat label={t('Remote sources')} value={sources.length} />
                  <Stat label={t('Local skills')} value={derived ? derived.skills : '—'} />
                </div>

                <Card bordered className="panel-card">
                  <Card.Header>
                    <Text theme="strong">{t('Published')}</Text>
                    <Text theme="weak">{t('{count} packages', { count: packages.length })}</Text>
                  </Card.Header>
                  {packages.length === 0 ? (
                    <div className="empty">
                      <Text theme="weak">
                        {t('The registry is empty. Use Upload package in the top right, or run skillhub publish ./your-skill --version 0.1.0')}
                      </Text>
                    </div>
                  ) : (
                    <Table columns={packageColumns} records={packages} recordKey="name" bordered="all" compact />
                  )}
                </Card>
              </>
            )}

            {view === 'remote' && (
              <>
                <div className="page-head">
                  <div>
                    <H1>{t('Sources')}</H1>
                    <div className="page-sub">{t('Manage external marketplaces; sync to browse and install')}</div>
                  </div>
                </div>

                <Card bordered className="panel-card">
                  <Card.Header><Text theme="strong">{t('Add a source')}</Text><Text theme="weak">{t('Requires an http(s) marketplace.json URL')}</Text></Card.Header>
                  <Card.Body>
                    <div className="remote-bar">
                      <Input
                        value={newSourceUrl}
                        onChange={setNewSourceUrl}
                        placeholder="https://example.com/.claude-plugin/marketplace.json"
                        style={{ flex: 1, maxWidth: 620 }}
                      />
                      <Button type="primary" onClick={addSource}>{t('Add')}</Button>
                    </div>
                  </Card.Body>
                </Card>

                <Card bordered className="panel-card">
                  <Card.Header>
                    <Text theme="strong">{t('Connected')}</Text>
                    <Text theme="weak">{t('{count} connected', { count: sources.length })}</Text>
                  </Card.Header>
                  <Table
                    columns={sourceColumns}
                    records={sources}
                    recordKey="id"
                    bordered="all"
                    compact
                  />
                </Card>

                {remotePackages.length > 0 && (
                  <Card bordered className="panel-card">
                    <Card.Header>
                      <Text theme="strong">{t('Remote packages')}</Text>
                      <Text theme="weak">{t('{count} · installed with git clone into a temp dir', { count: remotePackages.length })}</Text>
                    </Card.Header>
                    <Table
                      columns={remoteColumns}
                      records={remotePackages.slice(0, 80)}
                      recordKey="name"
                      bordered="all"
                      compact
                    />
                    {remotePackages.length > 80 && (
                      <Card.Body>
                        <Text theme="weak">{t('Showing first {shown} of {total}', { shown: 80, total: remotePackages.length })}</Text>
                      </Card.Body>
                    )}
                  </Card>
                )}
              </>
            )}

            {view === 'home' && (
              <>
                <div className="page-head">
                  <div>
                    <H1>{t('Local skills')}</H1>
                    <div className="page-sub">{t('Read-only scan of every skill source on this machine')}</div>
                  </div>
                  <div className="page-actions">
                    <Input value={query} onChange={setQuery} placeholder={t('Search name / description / source')} />
                    <Button onClick={() => setOnlyBroken((v) => !v)}>
                      {onlyBroken ? t('Show all') : t('Broken only')}
                    </Button>
                  </div>
                </div>

                {derived && (
                  <>
                    <div className="stats-row">
                      <Stat label={t('Total skills')} value={derived.skills} />
                      <Stat label={t('Skill sources')} value={derived.sources} />
                      <Stat label={t('Distribution')} value={derived.edges} />
                      <Stat label={t('Broken')} value={derived.broken} tone={derived.broken ? 'danger' : ''} />
                      <Stat label={t('Duplicates (drifted)')} value={`${derived.duplicates} (${derived.drifted})`} tone="warn" />
                      <Stat label={t('Dropped descriptions')} value={derived.dropped} tone="warn" />
                    </div>
                    <Alert
                      type="info"
                      visible
                      extra={<Button type="text" onClick={() => go('checks')}>{t('View health report')}</Button>}
                    >
                      {t('{broken} broken links · {drift} repos with drifted docs · about {dropped} skill descriptions no longer fit the listing budget', {
                        broken: derived.broken, drift: derived.doc_drift, dropped: derived.dropped
                      })}
                    </Alert>
                    <div style={{ height: 12 }} />
                  </>
                )}

                <Card bordered className="panel-card">
                  <Card.Header>
                    <Text theme="strong">{t('Skills')}</Text>
                    <Text theme="weak">
                      {derived && derived.skills > rows.length && rows.length >= 300
                        ? t('Showing first {shown} of {total}', { shown: rows.length, total: derived.skills })
                        : `${rows.length} / ${derived ? derived.skills : 0}`}
                    </Text>
                  </Card.Header>
                  <Table
                    columns={skillColumns}
                    records={rows}
                    recordKey={(r) => `${r.source_id}:${r.name}`}
                    bordered="all"
                    compact
                  />
                </Card>
              </>
            )}

            {view === 'search' && (
              <>
                <div className="page-head">
                  <div>
                    <H1>{t('Search results')}</H1>
                    <div className="page-sub">{t('“{term}” · local skills and packages', { term: searchTerm })}</div>
                  </div>
                </div>

                {searchSkillRows.length === 0 && searchPackageRows.length === 0 ? (
                  <Alert type="info" visible>{t('No matches')}</Alert>
                ) : (
                  <>
                    <Card bordered className="panel-card">
                      <Card.Header>
                        <Text theme="strong">{t('Local skills')}</Text>
                        <Text theme="weak">
                          {searchSkillRows.length > 100
                            ? t('{count} results · showing first 100', { count: searchSkillRows.length })
                            : t('{count} results', { count: searchSkillRows.length })}
                        </Text>
                      </Card.Header>
                      <Table
                        columns={skillColumns}
                        records={searchSkillRows.slice(0, 100)}
                        recordKey={(r) => `${r.source_id}:${r.name}`}
                        bordered="all"
                        compact
                      />
                    </Card>

                    <Card bordered className="panel-card">
                      <Card.Header>
                        <Text theme="strong">{t('Packages')}</Text>
                        <Text theme="weak">{t('{count} results', { count: searchPackageRows.length })}</Text>
                      </Card.Header>
                      <Table
                        columns={searchPackageColumns}
                        records={searchPackageRows}
                        recordKey="name"
                        bordered="all"
                        compact
                      />
                    </Card>
                  </>
                )}
              </>
            )}

            {view === 'checks' && data && (
              <>
                <div className="page-head"><H1>{t('Health checks')}</H1></div>
                <div className="stats-row">
                  {data.checks.map((c) => (
                    <Stat
                      key={c.check_id}
                      label={t(c.title)}
                      value={c.summary.split(' ')[0].split('=')[1]}
                      tone={c.severity === 'error' ? 'danger' : c.severity === 'warn' ? 'warn' : 'ok'}
                    />
                  ))}
                  <Stat label={t('Scan errors')} value={data.scan_errors.length} />
                </div>

                {data.checks.map((c) => (
                  <Card bordered className="panel-card" key={c.check_id}>
                    <Card.Header>
                      <Text theme="strong">{t(c.title)}</Text>
                      <Tag theme={c.severity === 'error' ? 'error' : c.severity === 'warn' ? 'warning' : 'success'}>
                        {c.severity}
                      </Tag>
                      <Text theme="weak">{c.summary}</Text>
                    </Card.Header>
                    {c.items.length === 0 ? (
                      <Text theme="success">{t('No issues')}</Text>
                    ) : (
                      <Table
                        columns={[{ key: 'detail', header: t('Detail'), render: (r) => <Text theme="weak">{r.detail}</Text> }]}
                        records={c.items.slice(0, 60).map((it, i) => ({ ...it, id: i }))}
                        recordKey="id"
                        bordered="all"
                        compact
                      />
                    )}
                    {c.items.length > 60 && (
                      <Card.Body>
                        <Text theme="weak">{t('Showing first {shown} of {total}', { shown: 60, total: c.items.length })}</Text>
                      </Card.Body>
                    )}
                  </Card>
                ))}

                <Card bordered className="panel-card">
                  <Card.Header>
                    <Text theme="strong">{t('Scan errors')}</Text>
                    <Text theme="weak">{data.scan_errors.length}</Text>
                  </Card.Header>
                  <Table
                    columns={[{ key: 'msg', header: t('Error'), render: (r) => <Text theme="weak">{r.msg}</Text> }]}
                    records={data.scan_errors.map((msg, i) => ({ msg, id: i }))}
                    recordKey="id"
                    bordered="all"
                    compact
                  />
                </Card>
              </>
            )}

            {view === 'about' && (
              <>
                <div className="page-head"><H1>{t('About')}</H1></div>
                <Card bordered className="panel-card">
                  <Card.Body>
                    <H2>{t('Local skill marketplace')}</H2>
                    <Text theme="text">{t('Upload, version and install skills into multiple agents, while seeing the state of every skill on this machine.')}</Text>
                    <H2>{t('Scanning')}</H2>
                    <Text theme="text">{t('Scans run in the background and land in SQLite. Unchanged skills are served from a fingerprint cache instead of being re-read.')}</Text>
                    <H2>{t('Sources')}</H2>
                    <Text theme="text">{t('Reads Claude Code marketplace.json files. Installing runs git clone into a temp directory, publishes into the local registry, then copies into the agent.')}</Text>
                    <H2>{t('Stack')}</H2>
                    <Text theme="text">{t('Rust (scanning / registry / HTTP) × React + tea-component.')}</Text>
                  </Card.Body>
                </Card>
              </>
            )}

            {view === 'settings' && (
              <SettingsPage lang={lang} onLang={setLang} theme={theme} onTheme={setTheme} />
            )}

            {view === 'help' && <HelpPage />}
            {view === 'docs' && <DocsPage />}

            {view === 'skill' && selected && (
              <SkillDetailPage record={selected} onBack={() => go('home')} />
            )}

            {view === 'package' && pkgSel && (
              <PackageDetailPage
                name={pkgSel.name}
                onBack={() => go('market')}
                onChanged={loadPackages}
              />
            )}
          </main>
        </div>

        <Modal
          visible={!!installing}
          caption={installing ? t('Install {name}', { name: installing.name }) : ''}
          size="s"
          onClose={() => setInstalling(null)}
        >
          <Modal.Body>
            <Text theme="weak">{t('Select target agents')}</Text>
            <div className="targets">
              {TARGETS.map((target) => (
                <Checkbox
                  key={target}
                  value={installTargets.includes(target)}
                  onChange={(checked) =>
                    setInstallTargets((cur) => (checked ? [...cur, target] : cur.filter((x) => x !== target)))
                  }
                >
                  {target}
                </Checkbox>
              ))}
            </div>
          </Modal.Body>
          <Modal.Footer>
            <div className="modal-actions">
              <Button onClick={() => setInstalling(null)}>{t('Cancel')}</Button>
              <Button type="primary" onClick={doInstall}>{t('Install')}</Button>
            </div>
          </Modal.Footer>
        </Modal>

        {toast && <Alert type="success" visible className="toast">{toast}</Alert>}
      </div>
    </T.Provider>
  )
}

function SettingsPage({ lang, onLang, theme, onTheme }) {
  const t = useT()
  return (
    <>
      <div className="page-head">
        <div>
          <H1>{t('Settings')}</H1>
          <div className="page-sub">{t('Language and appearance apply immediately')}</div>
        </div>
      </div>
      <Card bordered className="panel-card">
        <Card.Body>
          <div className="setting-row">
            <div>
              <Text theme="strong">{t('Language')}</Text>
              <div className="setting-hint">{t('Interface language')}</div>
            </div>
            <div className="tags-inline">
              <Button size="small" type={lang === 'en' ? 'primary' : undefined} onClick={() => onLang('en')}>English</Button>
              <Button size="small" type={lang === 'zh' ? 'primary' : undefined} onClick={() => onLang('zh')}>简体中文</Button>
            </div>
          </div>
          <div className="setting-row">
            <div>
              <Text theme="strong">{t('Appearance')}</Text>
              <div className="setting-hint">{t('Stored in this browser only.')}</div>
            </div>
            <div className="tags-inline">
              <Button size="small" type={theme === 'light' ? 'primary' : undefined} onClick={() => onTheme('light')}>{t('Light')}</Button>
              <Button size="small" type={theme === 'dark' ? 'primary' : undefined} onClick={() => onTheme('dark')}>{t('Dark')}</Button>
            </div>
          </div>
        </Card.Body>
      </Card>
    </>
  )
}

function StaticUpload({ onDone }) {
  const t = useT()
  return (
    <Upload
      action="/api/upload"
      name="file"
      accept={['.zip', '.md']}
      onSuccess={(res) => onDone(res?.ok
        ? t('Published {name}', { name: res.package.name })
        : t('Upload failed: {error}', { error: res?.error || t('unknown error') }))}
      onError={(e) => onDone(t('Upload failed: {error}', { error: e.message }))}
    >
      {({ open }) => <Button type="primary" onClick={open}>{t('Upload package')}</Button>}
    </Upload>
  )
}

function SkillDetailPage({ record, onBack }) {
  const t = useT()
  const [detail, setDetail] = useState(null)
  useEffect(() => {
    const url = `/api/skill?source=${encodeURIComponent(record.source_id)}&name=${encodeURIComponent(record.name)}`
    fetch(url).then((r) => r.json()).then(setDetail).catch(() => setDetail({ error: true }))
  }, [record])

  const info = [
    { k: t('Path'), v: record.path },
    { k: t('Symlink target'), v: record.link_target || '—' },
    { k: t('Description chars'), v: String(record.desc_chars) },
    { k: t('Content hash'), v: String(record.content_hash).slice(0, 16) || '—' }
  ]

  return (
    <>
      <div className="back-row"><Button type="text" onClick={onBack}>{t('← Back to local skills')}</Button></div>

      <Card bordered className="panel-card">
        <Card.Header>
          <Text theme="strong">{record.name}</Text>
          {record.broken ? <Tag theme="error">{t('Broken')}</Tag> : <Tag theme="success">{t('OK')}</Tag>}
          {record.is_symlink ? <Tag theme="primary">{t('Symlink')}</Tag> : <Tag>{t('Directory')}</Tag>}
          <Tag>{record.source_id}</Tag>
        </Card.Header>
        <Card.Body><Text theme="text">{record.description || t('(no description)')}</Text></Card.Body>
        <Table
          columns={[
            { key: 'k', header: t('Field'), width: 120, render: (r) => <Text theme="weak">{r.k}</Text> },
            { key: 'v', header: t('Value'), render: (r) => <Text theme="text">{r.v}</Text> }
          ]}
          records={info}
          recordKey="k"
          bordered="all"
          compact
        />
      </Card>

      <Card bordered className="panel-card">
        <Card.Header>
          <Text theme="strong">{t('Distribution')}</Text>
          <Text theme="weak">{t('{count} edges', { count: detail?.edges?.length ?? 0 })}</Text>
        </Card.Header>
        <Table
          columns={[
            {
              key: 'kind',
              header: t('Kind'),
              width: 110,
              render: (r) => (
                <Tag theme={r.kind === 'symlink' ? 'primary' : r.kind === 'copy' ? 'warning' : 'error'}>
                  {r.kind}
                </Tag>
              )
            },
            { key: 'src', header: t('From'), render: (r) => <Text theme="text">{r.src}</Text> },
            { key: 'dst', header: t('To'), render: (r) => <Text theme="text">{r.dst}</Text> }
          ]}
          records={(detail?.edges || []).map((e, i) => ({ ...e, id: i }))}
          recordKey="id"
          bordered="all"
          compact
        />
      </Card>

      <Card bordered className="panel-card">
        <Tabs tabs={[{ id: 'md', label: 'SKILL.md' }]} defaultActiveId="md">
          <TabPanel id="md">
            <Text parent="pre" className="code">{detail ? (detail.content || t('(could not read content)')) : t('Loading…')}</Text>
          </TabPanel>
        </Tabs>
      </Card>
    </>
  )
}

function PackageDetailPage({ name, onBack, onChanged }) {
  const t = useT()
  const [detail, setDetail] = useState(null)
  const [version, setVersion] = useState(null)
  const [busy, setBusy] = useState(false)
  const [msg, setMsg] = useState('')
  const [confirm, setConfirm] = useState(null)

  const load = useCallback(() => {
    const q = version
      ? `?name=${encodeURIComponent(name)}&version=${encodeURIComponent(version)}`
      : `?name=${encodeURIComponent(name)}`
    fetch(`/api/package${q}`).then((r) => r.json()).then(setDetail).catch(() => setDetail({ error: true }))
  }, [name, version])

  useEffect(() => { load() }, [load])

  const act = async (target, uninstall) => {
    setBusy(true)
    const res = await fetch(uninstall ? '/api/uninstall' : '/api/install', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ name, targets: [target] })
    }).then((r) => r.json())
    setBusy(false)
    setMsg(res.errors?.length
      ? res.errors.join('; ')
      : uninstall
        ? t('Removed from {target}', { target })
        : t('Installed into {target}', { target }))
    load()
    onChanged()
  }

  const remove = async () => {
    setBusy(true)
    const res = await fetch('/api/unpublish', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(confirm === 'version' ? { name, version: detail.version } : { name })
    }).then((r) => r.json())
    setBusy(false)
    setConfirm(null)
    if (res.ok) {
      onChanged()
      onBack()
    } else {
      setMsg(t('Delete failed: {error}', { error: res.error }))
    }
  }

  if (!detail) return <Card bordered className="panel-card"><Text theme="weak">{t('Loading…')}</Text></Card>
  if (detail.error) {
    return (
      <>
        <div className="back-row"><Button type="text" onClick={onBack}>{t('← Back to marketplace')}</Button></div>
        <Alert type="error" visible>{t('Load failed: {error}', { error: detail.error })}</Alert>
      </>
    )
  }

  const meta = detail.meta
  return (
    <>
      <div className="back-row"><Button type="text" onClick={onBack}>{t('← Back to marketplace')}</Button></div>

      <Card bordered className="panel-card">
        <Card.Header>
          <Text theme="strong">{name}</Text>
          <Tag theme="primary">v{detail.version}</Tag>
          <Tag>{meta.versions.length === 1 ? t('1 version') : t('{count} versions', { count: meta.versions.length })}</Tag>
          <Button size="small" type="text" onClick={() => setConfirm('version')}>{t('Delete version')}</Button>
          <Button size="small" type="text" onClick={() => setConfirm('package')}>{t('Delete package')}</Button>
        </Card.Header>
        <Card.Body><Text theme="text">{meta.description || t('(no description)')}</Text></Card.Body>
      </Card>

      <div className="detail-grid">
        <div>
          <Card bordered className="panel-card">
            <Card.Header><Text theme="strong">{t('Install status')}</Text></Card.Header>
            <div className="install-row">
              {TARGETS.map((target) => {
                const on = detail.installed.includes(target)
                return (
                  <div className={`target-chip ${on ? 'on' : ''}`} key={target}>
                    <Text theme="text">{target}</Text>
                    <Button size="small" type={on ? 'text' : 'primary'} disabled={busy}
                            onClick={() => act(target, on)}>
                      {on ? t('Uninstall') : t('Install')}
                    </Button>
                  </div>
                )
              })}
            </div>
            {msg && <Text theme="weak">{msg}</Text>}
          </Card>

          <Card bordered className="panel-card">
            <Card.Header>
              <Text theme="strong">SKILL.md</Text>
              {version && <Text theme="weak">{t('Viewing v{version}', { version })}</Text>}
              {version && <Button size="small" type="text" onClick={() => setVersion(null)}>{t('Back to latest')}</Button>}
            </Card.Header>
            <Text parent="pre" className="code">{detail.content || t('(could not read content)')}</Text>
          </Card>
        </div>

        <Card bordered className="panel-card">
          <Card.Header><Text theme="strong">{t('Version history')}</Text></Card.Header>
          <Table
            columns={[
              { key: 'version', header: t('Version'), render: (r) => `${r.version}${r.version === meta.latest ? ' · latest' : ''}` },
              { key: 'published_at', header: t('Published'), render: (r) => <Text theme="weak">{r.published_at}</Text> }
            ]}
            records={meta.versions}
            recordKey="version"
            bordered="all"
            compact
          />
        </Card>
      </div>

      <Modal
        visible={!!confirm}
        caption={confirm === 'version' ? t('Delete version') : t('Delete package')}
        size="s"
        onClose={() => setConfirm(null)}
      >
        <Modal.Body>
          <Text theme="text">
            {confirm === 'version'
              ? t('Delete {name} v{version}? This cannot be undone.', { name, version: detail.version })
              : t('Delete {name} and every version? This cannot be undone.', { name })}
          </Text>
          {msg && <Text theme="weak">{msg}</Text>}
        </Modal.Body>
        <Modal.Footer>
          <div className="modal-actions">
            <Button onClick={() => setConfirm(null)}>{t('Cancel')}</Button>
            <Button type="primary" disabled={busy} onClick={remove}>{t('Delete')}</Button>
          </div>
        </Modal.Footer>
      </Modal>
    </>
  )
}

function HelpPage() {
  const t = useT()
  const steps = [
    [t('Start the server'), t('Run ./target/release/skillhub serve from the repo root, then open http://127.0.0.1:7070.')],
    [t('Publish a package'), t('Use Upload package on the overview page for a .zip or SKILL.md, or run skillhub publish ./my-skill --version 0.1.0.')],
    [t('Install into an agent'), t('Pick Install on a package, then tick the target agents. Uninstall from the package detail page.')],
    [t('Add a third-party marketplace'), t('Sources lists the marketplaces configured in ~/.claude/settings.json. Sync one to install from it directly.')],
    [t('Inspect this machine'), t('Local skills shows how skills are distributed across agents; Health checks reports broken links, duplicates and doc drift.')],
    [t('Fix what the report finds'), t('Use reconcile link to replace identical copies with symlinks, and reconcile sync-doc to converge AGENTS.md / CLAUDE.md. Every write can be reverted with skillhub undo <id>.')],
    [t('Compile and publish'), t('compile skills copies a skill into Cline, Windsurf and Cursor; compile rules renders the other dialects; marketplace writes a marketplace.json for Claude Code.')]
  ]
  return (
    <>
      <div className="page-head"><div><H1>{t('Getting started')}</H1><div className="page-sub">{t('Get the local skill marketplace running in five minutes')}</div></div></div>
      {steps.map(([title, body], i) => (
        <Card bordered className="panel-card" key={title}>
          <Card.Header><Tag theme="primary">{i + 1}</Tag><Text theme="strong">{title}</Text></Card.Header>
          <Card.Body><Text theme="text">{body}</Text></Card.Body>
        </Card>
      ))}
      <Card bordered className="panel-card">
        <Card.Header><Text theme="strong">{t('Concepts')}</Text></Card.Header>
        <Card.Body>
          <Text theme="text">
            {t('The registry keeps every published version of every package. Installing copies one version into an agent skills directory. Scanning is a read-only inventory of what is already on this machine; the two do not affect each other.')}
          </Text>
        </Card.Body>
      </Card>
    </>
  )
}

function DocsPage() {
  const t = useT()
  const rows = [
    ['GET', '/api/map', t('Scan snapshot: skills / edges / checks / scan')],
    ['GET', '/api/status', t('Scan status: scanning, duration, cache hits')],
    ['POST', '/api/rescan', t('Start a background rescan')],
    ['GET', '/api/skill', t('One local skill by source and name')],
    ['GET', '/api/packages', t('Published packages and where they are installed')],
    ['GET', '/api/package', t('One package by name and version')],
    ['POST', '/api/install', t('Install into target agents')],
    ['POST', '/api/uninstall', t('Uninstall from target agents')],
    ['POST', '/api/unpublish', t('Delete a version or a package')],
    ['POST', '/api/publish', t('Publish from a local directory')],
    ['POST', '/api/upload', t('Upload a zip or SKILL.md and publish it')],
    ['GET', '/api/sources', t('Marketplaces configured in settings.json')],
    ['GET', '/api/remote', t('Fetch a marketplace package list')],
    ['POST', '/api/remote/install', t('Clone, publish and install')]
  ]
  return (
    <>
      <div className="page-head"><div><H1>{t('API reference')}</H1><div className="page-sub">{t('Every endpoint binds 127.0.0.1 only')}</div></div></div>
      <Card bordered className="panel-card">
        <Table
          columns={[
            { key: 'method', header: t('Method'), width: 90, render: (r) => <Tag theme={r.method === 'GET' ? 'primary' : 'success'}>{r.method}</Tag> },
            { key: 'path', header: t('Path'), width: 240, render: (r) => <Text theme="strong">{r.path}</Text> },
            { key: 'desc', header: t('Description'), render: (r) => <Text theme="weak">{r.desc}</Text> }
          ]}
          records={rows.map(([method, path, desc], i) => ({ method, path, desc, id: i }))}
          recordKey="id"
          bordered="all"
          compact
        />
      </Card>
    </>
  )
}
