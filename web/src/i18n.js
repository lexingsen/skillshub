// UI strings are keyed by their English text. `zh` holds the Chinese
// translation; anything missing falls back to the key itself.
const zh = {
  // navigation
  'Marketplace': '技能市场',
  'Overview': '市场总览',
  'Sources': '三方接入',
  'Local': '本地环境',
  'Local skills': '本地技能',
  'Health checks': '体检报告',
  'System': '系统',
  'About': '关于',
  'Settings': '设置',
  'Search': '搜索',
  'Results': '结果',
  'Skill detail': '技能详情',
  'Package detail': '包详情',
  'Help': '帮助',
  'Docs': '文档',
  'Getting started': '使用帮助',
  'API reference': '接口文档',

  // top bar
  'Console': '控制台',
  'My skills': '我的技能',
  'Search skills, packages, sources': '搜索技能、包、来源',
  'Scanning…': '扫描中…',
  'Scanned {secs}s ago': '扫描于 {secs}s 前',
  'Rescan': '重新扫描',

  // sidebar
  'Collapse': '收起',

  // common actions and labels
  'Package': '包名',
  'Version': '版本',
  'Description': '描述',
  'Installed': '已安装',
  'Actions': '操作',
  'Details': '详情',
  'Install': '安装',
  'Not installed': '未安装',
  'Name': '名称',
  'URL': '地址',
  'Status': '状态',
  'Enabled': '启用',
  'Disabled': '停用',
  'Packages': '技能包',
  'Package count': '包数',
  'Last sync': '最近同步',
  'Sync': '同步',
  'Disable': '停用',
  'Enable': '启用',
  'Remove': '删除',
  'Source': '来源',
  'Broken': '断链',
  'Symlink': '软链',
  'Directory': '实体目录',
  'Field': '字段',
  'Value': '值',
  'Kind': '类型',
  'From': '从',
  'To': '到',
  'Detail': '明细',
  'Error': '错误',
  'Method': '方法',
  'Path': '路径',
  'Refresh': '刷新',
  'Add': '添加',
  'Cancel': '取消',
  'Upload package': '上传技能包',
  'View health report': '查看体检报告',

  // marketplace
  'Local package registry · publish, version and distribute': '本地包仓库 · 发布、版本与多 Agent 分发',
  'Published': '已发布',
  '{count} packages': '{count} 个包',
  'The registry is empty. Use Upload package in the top right, or run skillhub publish ./your-skill --version 0.1.0':
    '仓库还是空的。点右上角「上传技能包」，或运行 skillhub publish ./your-skill --version 0.1.0',
  'Publish a skill package once, install it into all five agents. Add external marketplaces under Sources.':
    '上传一个技能包，一条命令装到 5 种 Agent；也可以在「三方接入」添加外部市场。',
  'Learn more ›': '去看看 ›',
  'Remote sources': '远程市场',

  // sources
  'Manage external marketplaces; sync to browse and install': '管理外部 marketplace，同步后可直接拉取安装',
  'Add a source': '添加市场',
  'Requires an http(s) marketplace.json URL': '只接受 http(s) 的 marketplace.json',
  'Connected': '已接入',
  '{count} connected': '{count} 个',
  'Remote packages': '远程包',
  '{count} · installed with git clone into a temp dir': '{count} 个 · 拉取会 git clone 到临时目录',

  // local skills
  'Read-only scan of every skill source on this machine': '扫描本机全部 skill 源，只读',
  'Search name / description / source': '搜索名称 / 描述 / 来源',
  'Show all': '显示全部',
  'Broken only': '只看断链',
  'Total skills': '技能总数',
  'Skill sources': '来源',
  'Distribution': '分发关系',
  'Duplicates (drifted)': '重复（分叉）',
  'Dropped descriptions': '描述丢失',
  '{broken} broken links · {drift} repos with drifted docs · about {dropped} skill descriptions no longer fit the listing budget':
    '发现 {broken} 条断链 · {drift} 个仓库双写文档不一致 · 约 {dropped} 个 skill 的描述进不了上下文',
  'Skills': '技能清单',

  // search
  'Search results': '搜索结果',
  '“{term}” · local skills and packages': '“{term}” · 本地技能与技能包',
  'No matches': '没有找到匹配项',
  '{count} results · showing first 100': '共 {count} 条，显示前 100',
  '{count} results': '共 {count} 条',
  'Showing first {shown} of {total}': '显示前 {shown} 条，共 {total} 条',

  // checks
  'Broken links': '断链',
  'Duplicates': '重复副本',
  'Doc drift': '双写文档分叉',
  'Lock mismatch': 'lock 不一致',
  'Listing budget': '列表预算',
  'Orphan skills': '孤儿 skill',
  'Compiled artifacts': '编译产物过期',
  'Scan errors': '扫描错误',
  'No issues': '没有问题',

  // about
  'Local skill marketplace': '本地 skill 市场',
  'Upload, version and install skills into multiple agents, while seeing the state of every skill on this machine.':
    '上传、版本、安装到多个 Agent，同时能看本机全部 skill 的现状。',
  'Scanning': '扫描',
  'Scans run in the background and land in SQLite. Unchanged skills are served from a fingerprint cache instead of being re-read.':
    '后台扫描，结果写进 SQLite；内容没变的 skill 走指纹缓存，不重复读文件。',
  'Reads Claude Code marketplace.json files. Installing runs git clone into a temp directory, publishes into the local registry, then copies into the agent.':
    '支持 Claude Code 的 marketplace.json；拉取时 git clone 到临时目录，发布进本地仓库后再安装。',
  'Stack': '技术栈',
  'Rust (scanning / registry / HTTP) × React + tea-component.': 'Rust（扫描 / 仓库 / HTTP）× React + tea-component。',

  // skill detail
  'Symlink target': '软链目标',
  'Description chars': '描述字符',
  'Content hash': '内容 hash',
  '← Back to local skills': '← 返回本地技能',
  'OK': '可用',
  '(no description)': '（没有描述）',
  '{count} edges': '{count} 条',
  '(could not read content)': '（读不到内容）',
  'Loading…': '加载中…',

  // package detail
  '← Back to marketplace': '← 返回市场',
  '{count} versions': '{count} 个版本',
  '1 version': '1 个版本',
  'Install status': '安装状态',
  'Uninstall': '卸载',
  'Viewing v{version}': '正在查看 v{version}',
  'Back to latest': '回到最新',
  'Version history': '版本历史',
  'Delete package': '删除技能包',
  'Delete version': '删除该版本',
  'Delete {name} v{version}? This cannot be undone.': '删除 {name} v{version}？此操作不可撤销。',
  'Delete {name} and every version? This cannot be undone.': '删除 {name} 及其全部版本？此操作不可撤销。',
  'Delete failed: {error}': '删除失败：{error}',
  'Delete': '删除',

  // modal
  'Install {name}': '安装 {name}',
  'Select target agents': '选择目标 Agent',

  // toasts
  'Load failed: {error}': '加载失败：{error}',
  'Install failed: {errors}': '安装报错：{errors}',
  'Installed into {targets}': '已安装到 {targets}',
  'Added {id}': '已添加 {id}',
  'Add failed: {error}': '添加失败：{error}',
  'Removed {id}': '已删除 {id}',
  'Remove failed: {error}': '删除失败：{error}',
  '{id} disabled': '{id} 已停用',
  '{id} enabled': '{id} 已启用',
  'Action failed: {error}': '操作失败：{error}',
  '{id} synced {count} packages': '{id} 同步到 {count} 个包',
  'Sync failed: {error}': '同步失败：{error}',
  'Fetching {name}…': '正在拉取 {name}…',
  '{name} installed': '{name} 已安装',
  'Install failed: {error}': '安装失败：{error}',
  'Published {name}': '已发布 {name}',
  'Upload failed: {error}': '上传失败：{error}',
  'unknown error': '未知错误',
  'Removed from {target}': '已从 {target} 移除',
  'Installed into {target}': '已装到 {target}',

  // help
  'Get the local skill marketplace running in five minutes': '五分钟跑通本地 skill 市场',
  'Start the server': '启动服务',
  'Run ./target/release/skillhub serve from the repo root, then open http://127.0.0.1:7070.':
    '在仓库根目录运行 ./target/release/skillhub serve，浏览器打开 http://127.0.0.1:7070。',
  'Publish a package': '发布技能包',
  'Use Upload package on the overview page for a .zip or SKILL.md, or run skillhub publish ./my-skill --version 0.1.0.':
    '市场总览右上角「上传技能包」上传 .zip 或 SKILL.md；也可以运行 skillhub publish ./my-skill --version 0.1.0。',
  'Install into an agent': '安装到 Agent',
  'Pick Install on a package, then tick the target agents. Uninstall from the package detail page.':
    '包列表点「安装」勾选目标 Agent；已安装的可以在包详情页卸载。',
  'Add a third-party marketplace': '接入三方市场',
  'Sources lists the marketplaces configured in ~/.claude/settings.json. Sync one to install from it directly.':
    '三方接入页选择 ~/.claude/settings.json 里配置的 marketplace，同步后可直接拉取安装。',
  'Inspect this machine': '本机体检',
  'Fix what the report finds': '修掉体检发现的问题',
  'Use reconcile link to replace identical copies with symlinks, and reconcile sync-doc to converge AGENTS.md / CLAUDE.md. Every write can be reverted with skillhub undo <id>.':
    '用 reconcile link 把内容一致的副本换成软链，用 reconcile sync-doc 收敛 AGENTS.md / CLAUDE.md。所有写入都能用 skillhub undo <id> 回滚。',
  'Compile and publish': '编译与发布',
  'compile skills copies a skill into Cline, Windsurf and Cursor; compile rules renders the other dialects; marketplace writes a marketplace.json for Claude Code.':
    'compile skills 把技能复制到 Cline / Windsurf / Cursor；compile rules 生成其他方言的规则；marketplace 生成 Claude Code 的 marketplace.json。',
  'Local skills shows how skills are distributed across agents; Health checks reports broken links, duplicates and doc drift.':
    '本地技能页查看 skill 的分发关系；体检报告页给出断链、重复、文档分叉等问题。',
  'Concepts': '概念',
  'The registry keeps every published version of every package. Installing copies one version into an agent skills directory. Scanning is a read-only inventory of what is already on this machine; the two do not affect each other.':
    '仓库（registry）保存每个包的所有版本；安装是把某个版本复制到 Agent 的 skills 目录；扫描是只读地对账本机已有的 skill，两者互不影响。',

  // docs
  'Every endpoint binds 127.0.0.1 only': '全部接口只监听 127.0.0.1',
  'Scan snapshot: skills / edges / checks / scan': '扫描快照：skills / edges / checks / scan',
  'Scan status: scanning, duration, cache hits': '扫描状态：scanning、耗时、缓存命中',
  'Start a background rescan': '触发后台重新扫描',
  'One local skill by source and name': '单个本机技能详情（source + name）',
  'Published packages and where they are installed': '已发布包列表与安装状态',
  'One package by name and version': '包详情（name + version）',
  'Install into target agents': '安装到目标 Agent',
  'Uninstall from target agents': '从目标 Agent 卸载',
  'Delete a version or a package': '删除某个版本或整个包',
  'Publish from a local directory': '从本地目录发布',
  'Upload a zip or SKILL.md and publish it': '上传 zip / SKILL.md 并发布',
  'Marketplaces configured in settings.json': 'settings.json 里配置的市场',
  'Fetch a marketplace package list': '拉取 marketplace 包列表',
  'Clone, publish and install': 'git clone 并发布安装',

  // settings
  'Language and appearance apply immediately': '语言与外观修改后立即生效',
  'Language': '语言',
  'Interface language': '界面语言',
  'Appearance': '外观',
  'Light': '浅色',
  'Dark': '深色',
  'Stored in this browser only.': '仅保存在当前浏览器。',
}

export function translate(lang) {
  return (text, vars) => {
    let out = lang === 'zh' ? (zh[text] ?? text) : text
    if (vars) {
      for (const [key, value] of Object.entries(vars)) {
        out = out.split(`{${key}}`).join(String(value))
      }
    }
    return out
  }
}
