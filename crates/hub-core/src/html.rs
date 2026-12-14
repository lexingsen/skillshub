use crate::checks::CheckResult;
use crate::topology::Topology;

/// A single self-contained HTML file: no network, no build step, no server.
pub fn to_html(t: &Topology, checks: &[CheckResult]) -> String {
    let data = serde_json::json!({
        "skills": t.skills,
        "checks": checks,
        "scan_errors": t.scan_errors,
        "generated_at": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    });
    let json = data.to_string().replace("</", "<\\/");

    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>skill-hub report</title>
<style>
  :root {{ --ink:#1d2129; --muted:#6b7280; --line:#e7e9ed; --bg:#f2f3f5; --red:#d54941; --amber:#e37318; --green:#12b886; }}
  * {{ box-sizing: border-box; }}
  body {{ margin:0; font:13px/1.5 -apple-system,BlinkMacSystemFont,"Segoe UI",Helvetica,Arial,sans-serif; color:var(--ink); background:var(--bg); }}
  header {{ background:#fff; border-bottom:1px solid var(--line); padding:18px 28px; }}
  h1 {{ margin:0 0 4px; font-size:20px; }}
  main {{ padding:20px 28px 60px; }}
  .stats {{ display:flex; gap:12px; flex-wrap:wrap; margin-bottom:18px; }}
  .stat {{ background:#fff; border:1px solid var(--line); border-radius:3px; padding:10px 16px; min-width:120px; }}
  .stat b {{ display:block; font-size:22px; margin-top:4px; }}
  .card {{ background:#fff; border:1px solid var(--line); border-radius:3px; margin-bottom:14px; overflow:hidden; }}
  .card h2 {{ margin:0; padding:12px 18px; font-size:14px; border-bottom:1px solid var(--line); }}
  .card .body {{ padding:14px 18px; }}
  table {{ width:100%; border-collapse:collapse; }}
  th,td {{ text-align:left; padding:9px 18px; border-bottom:1px solid #f0f1f4; }}
  th {{ font-size:12px; color:var(--muted); font-weight:500; background:#fafbfc; }}
  tr:hover td {{ background:#f7faff; }}
  .muted {{ color:var(--muted); }}
  .red {{ color:var(--red); }} .amber {{ color:var(--amber); }} .green {{ color:var(--green); }}
  input {{ width:320px; height:32px; padding:0 10px; border:1px solid var(--line); border-radius:3px; font-size:13px; }}
  .toolbar {{ display:flex; align-items:center; gap:12px; margin-bottom:14px; }}
  code {{ font-family:ui-monospace,Menlo,monospace; font-size:12px; }}
</style>
</head>
<body>
<header>
  <h1>skill-hub report</h1>
  <div class="muted">Offline snapshot generated from this machine. No network calls.</div>
</header>
<main>
  <div class="stats">
    <div class="stat">Skills<b id="s-skills">0</b></div>
    <div class="stat">Broken links<b id="s-broken" class="red">0</b></div>
    <div class="stat">Checks not OK<b id="s-checks" class="amber">0</b></div>
  </div>
  <div class="toolbar"><input id="q" placeholder="Filter by name, source or description"></div>
  <div id="checks"></div>
  <div class="card">
    <h2>Skills <span id="count" class="muted"></span></h2>
    <table>
      <thead><tr><th>Name</th><th>Source</th><th>Description</th><th>State</th><th>Path</th></tr></thead>
      <tbody id="rows"></tbody>
    </table>
  </div>
</main>
<script>
const DATA = {json};
const state = (s) => s.broken ? ['broken', 'Broken', 'red'] : s.is_symlink ? ['symlink', 'Symlink', ''] : ['dir', 'Directory', ''];
function renderChecks() {{
  const root = document.getElementById('checks');
  root.innerHTML = DATA.checks.map((c) => {{
    const sev = c.severity === 'ok' ? 'green' : c.severity === 'error' ? 'red' : 'amber';
    const items = c.items.length
      ? '<table><thead><tr><th>Detail</th><th>Suggestion</th></tr></thead><tbody>' +
        c.items.map((i) => '<tr><td><code>' + esc(i.detail) + '</code></td><td class="muted">' + esc(i.suggestion) + '</td></tr>').join('') +
        '</tbody></table>'
      : '<div class="body green">No issues</div>';
    return '<div class="card"><h2>' + esc(c.title) + ' <span class="' + sev + '">(' + esc(c.severity) + ')</span> <span class="muted">' + esc(c.summary) + '</span></h2>' + items + '</div>';
  }}).join('');
}}
function esc(v) {{ return String(v == null ? '' : v).replace(/[&<>"]/g, (ch) => ({{'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}})[ch]); }}
let filtered = DATA.skills;
function renderRows() {{
  document.getElementById('rows').innerHTML = filtered.map((s) => {{
    const [, label, cls] = state(s);
    return '<tr><td><b>' + esc(s.name) + '</b></td><td class="muted">' + esc(s.source_id) + '</td><td class="muted">' + esc(s.description || '—') + '</td><td class="' + cls + '">' + label + '</td><td><code>' + esc(s.path) + '</code></td></tr>';
  }}).join('');
  document.getElementById('count').textContent = filtered.length + ' / ' + DATA.skills.length;
}}
document.getElementById('q').addEventListener('input', (e) => {{
  const q = e.target.value.trim().toLowerCase();
  filtered = !q ? DATA.skills : DATA.skills.filter((s) =>
    (s.name + ' ' + (s.description || '') + ' ' + s.source_id).toLowerCase().includes(q));
  renderRows();
}});
document.getElementById('s-skills').textContent = DATA.skills.length;
document.getElementById('s-broken').textContent = DATA.skills.filter((s) => s.broken).length;
document.getElementById('s-checks').textContent = DATA.checks.filter((c) => c.severity !== 'ok').length;
renderChecks();
renderRows();
</script>
</body>
</html>
"#,
        json = json,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::run_checks;
    use crate::config::Paths;
    use crate::model::SkillRecord;
    use std::path::PathBuf;

    fn rec(name: &str, broken: bool) -> SkillRecord {
        SkillRecord {
            name: name.into(),
            source_id: "claude-personal".into(),
            path: PathBuf::from(format!("/home/u/.claude/skills/{name}")),
            entry_path: PathBuf::from(format!("/home/u/.claude/skills/{name}")),
            is_symlink: false,
            link_target: None,
            broken,
            description: format!("{name} description"),
            desc_chars: 10,
            content_hash: "h".into(),
            keywords: Vec::new(),
            mtime: 0.0,
            version: None,
        }
    }

    #[test]
    fn html_is_self_contained_and_contains_the_skills() {
        let t = crate::topology::build(vec![rec("alpha", false), rec("beta", true)], vec![]);
        let paths = Paths {
            home: PathBuf::from("/home/u"),
            sources: vec![],
            consumers: vec![],
            project_roots: vec![],
            lock_files: vec![],
            listing_budget_tokens: 200_000,
            listing_budget_fraction: 0.01,
        };
        let checks = run_checks(&paths, &t, &[]);
        let html = to_html(&t, &checks);
        assert!(html.starts_with("<!doctype html>"));
        assert!(html.contains("alpha"));
        assert!(html.contains("beta"));
        assert!(html.contains("Broken links"));
        assert!(!html.contains("src=\"http"));
        assert!(!html.contains("href=\"http"));
    }
}
