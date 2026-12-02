import type { Policy } from './policyTypes'

function toStringArray(value: unknown): string[] {
  if (Array.isArray(value)) {
    return value.map((item) => String(item)).filter(Boolean)
  }
  if (typeof value === 'string' && value.trim()) {
    return [value.trim()]
  }
  return []
}

function normalizeStatement(raw: any): {
  effect: 'Allow' | 'Deny'
  action: string[]
  resource: string
  resources: string[]
} {
  const effectRaw = String(raw?.effect ?? raw?.Effect ?? 'Allow')
  const effect: 'Allow' | 'Deny' = effectRaw.toLowerCase() === 'deny' ? 'Deny' : 'Allow'
  const action = toStringArray(raw?.action ?? raw?.Action)
  const resources = toStringArray(raw?.resource ?? raw?.Resource)
  return {
    effect,
    action,
    resource: resources.join(', ') || '*',
    resources: resources.length > 0 ? resources : ['*'],
  }
}

export interface NormalizedPolicy extends Policy {
  statement: Array<{
    effect: 'Allow' | 'Deny'
    action: string[]
    resource: string
    resources: string[]
  }>
}

/**
 * Normalizes either a backend PolicyRecord (`{ name, data }`) or a structured
 * IAM Policy object (`{ name, version, statement | Statement }`) into a unified shape.
 */
export function parsePolicyRecord(raw: any): NormalizedPolicy {
  let doc: any = raw
  if (typeof raw?.data === 'string') {
    try {
      doc = JSON.parse(raw.data)
    } catch {
      doc = {}
    }
  } else if (raw?.data && typeof raw.data === 'object') {
    doc = raw.data
  } else if (raw?.policy && typeof raw.policy === 'object') {
    doc = raw.policy
  }

  const rawStatements = doc?.statement ?? doc?.Statement ?? raw?.statement ?? raw?.Statement
  const statementList = Array.isArray(rawStatements) ? rawStatements : []

  return {
    name: String(raw?.name ?? doc?.name ?? ''),
    version: String(doc?.version ?? doc?.Version ?? raw?.version ?? raw?.Version ?? '2012-10-17'),
    statement: statementList.map(normalizeStatement),
  }
}

export function formatPolicyDocument(raw: any): string {
  const normalized = parsePolicyRecord(raw)
  return JSON.stringify(
    {
      Version: normalized.version || '2012-10-17',
      Statement: normalized.statement.map((s) => ({
        Effect: s.effect,
        Action: s.action,
        Resource: s.resources,
      })),
    },
    null,
    2,
  )
}
