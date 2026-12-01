import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { it as messages } from '../app/locales/it'

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((n) => {
    const p = join(dir, n)
    if (statSync(p).isDirectory()) return n === 'locales' ? [] : files(p)
    return /\.(vue|ts)$/.test(n) ? [p] : []
  })
}

const sources = files('app').map(f => readFileSync(f, 'utf8')).join('\n')
const used = new Set([...sources.matchAll(/\bt\(\s*['"`]([a-z0-9_.]+)['"`]/g)].map(m => m[1]!))
const dynamicPrefixes = ['kind.', 'tool.']

describe('testi dell\'interfaccia', () => {
  it('ogni chiave usata esiste nel dizionario', () => {
    const missing = [...used].filter(k => !(k in messages))
    expect(missing).toEqual([])
  })

  it('non restano chiavi inutilizzate', () => {
    const unused = Object.keys(messages).filter(k => !used.has(k) && !dynamicPrefixes.some(p => k.startsWith(p)))
    expect(unused).toEqual([])
  })

  it('i segnaposto dei messaggi sono completi', () => {
    for (const [k, v] of Object.entries(messages)) expect(v.split('{').length, k).toBe(v.split('}').length)
  })
})
