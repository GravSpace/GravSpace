export type KeyGenMode = 'random' | 'passphrase'

const ALPHANUMERIC = 'ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789'

const WORDS = [
  'amber', 'anchor', 'arch', 'atlas', 'autumn', 'beacon', 'birch', 'breeze',
  'bridge', 'brook', 'canyon', 'cedar', 'cinder', 'cloud', 'clover', 'cobalt',
  'comet', 'copper', 'coral', 'crater', 'crest', 'crystal', 'delta', 'drift',
  'dune', 'ember', 'falcon', 'fennel', 'fern', 'fjord', 'flint', 'forest',
  'frost', 'garden', 'glacier', 'granite', 'grove', 'harbor', 'hazel', 'horizon',
  'indigo', 'island', 'ivory', 'jasper', 'juniper', 'kelp', 'kestrel', 'lagoon',
  'lantern', 'larch', 'laurel', 'linen', 'lotus', 'lunar', 'maple', 'meadow',
  'mesa', 'mineral', 'mist', 'moss', 'nectar', 'nimbus', 'north', 'oak',
  'obsidian', 'ocean', 'olive', 'onyx', 'orchid', 'osprey', 'pebble', 'pine',
  'plaza', 'polar', 'poppy', 'prairie', 'prism', 'quartz', 'raven', 'reed',
  'ridge', 'ripple', 'river', 'robin', 'saffron', 'sage', 'sierra', 'silver',
  'slate', 'solstice', 'sparrow', 'spruce', 'stone', 'summit', 'sunbeam', 'swift',
  'tarn', 'thistle', 'timber', 'topaz', 'trail', 'tulip', 'valley', 'velvet',
  'verve', 'willow', 'wind', 'winter', 'yarrow', 'zenith',
]

function secureRandomInt(max: number): number {
  const limit = Math.floor(0x1_0000_0000 / max) * max
  const buf = new Uint32Array(1)
  do {
    crypto.getRandomValues(buf)
  } while (buf[0] >= limit)
  return buf[0] % max
}

/** Generates a CSPRNG random key grouped in 4-character blocks for readability. */
export function generateRandomKey(length = 28): string {
  const clamped = Math.max(16, Math.min(64, length))
  let raw = ''
  for (let i = 0; i < clamped; i++) {
    raw += ALPHANUMERIC[secureRandomInt(ALPHANUMERIC.length)]
  }
  const chunks: string[] = []
  for (let i = 0; i < raw.length; i += 4) {
    chunks.push(raw.slice(i, i + 4))
  }
  return chunks.join('-')
}

/** Generates a 6-word CSPRNG passphrase joined with hyphens. */
export function generatePassphrase(wordCount = 6): string {
  const count = Math.max(4, Math.min(10, wordCount))
  const picked: string[] = []
  for (let i = 0; i < count; i++) {
    picked.push(WORDS[secureRandomInt(WORDS.length)])
  }
  return picked.join('-')
}

export function generateUnlockKey(mode: KeyGenMode): string {
  return mode === 'passphrase' ? generatePassphrase(6) : generateRandomKey(28)
}
