export function skillHaystack(s) {
  return `${s.name} ${s.description || ''} ${s.source_id} ${(s.keywords || []).join(' ')}`.toLowerCase()
}
