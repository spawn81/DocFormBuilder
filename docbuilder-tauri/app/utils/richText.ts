import type { StyleAttrs, StyleSpan } from '#shared/types/doc'

/** Un carattere con il suo stile (solo ciò che differisce dalla riga originale). */
export interface StyledChar {
  ch: string
  style: StyleAttrs
}

const same = (a?: number[], b?: number[]) => (a === undefined && b === undefined) || (!!a && !!b && a.length === b.length && a.every((v, i) => Math.abs(v - b[i]!) < 0.002))
const sameStyle = (a: StyleAttrs, b: StyleAttrs) => a.bold === b.bold && a.italic === b.italic && a.scale === b.scale && same(a.color, b.color)
export const isPlain = (s: StyleAttrs) => s.bold === undefined && s.italic === undefined && s.scale === undefined && s.color === undefined

/** I caratteri del testo con lo stile dato dagli intervalli (dove si sovrappongono vale l'ultimo per ogni campo). */
export function styledChars(text: string, spans: StyleSpan[] = []): StyledChar[] {
  const chars = Array.from(text).map(ch => ({ ch, style: {} as StyleAttrs }))
  for (const sp of spans) {
    for (let i = Math.max(0, sp.start); i < Math.min(sp.end, chars.length); i++) {
      const st = chars[i]!.style
      if (sp.bold !== undefined) st.bold = sp.bold
      if (sp.italic !== undefined) st.italic = sp.italic
      if (sp.scale !== undefined) st.scale = sp.scale
      if (sp.color !== undefined) st.color = sp.color
    }
  }
  return chars
}

/** Raggruppa i caratteri consecutivi con lo stesso stile. */
export function segments(chars: StyledChar[]): { text: string, style: StyleAttrs }[] {
  const out: { text: string, style: StyleAttrs }[] = []
  for (const c of chars) {
    const last = out.at(-1)
    if (last && sameStyle(last.style, c.style)) last.text += c.ch
    else out.push({ text: c.ch, style: c.style })
  }
  return out
}

/** Testo e intervalli con stile (indici in caratteri) a partire dai caratteri. */
export function toSpans(chars: StyledChar[]): { text: string, styles: StyleSpan[] } {
  const styles: StyleSpan[] = []
  let at = 0
  for (const seg of segments(chars)) {
    const len = Array.from(seg.text).length
    if (!isPlain(seg.style)) styles.push({ start: at, end: at + len, ...seg.style })
    at += len
  }
  return { text: chars.map(c => c.ch).join(''), styles }
}

/** `rgb(12, 34, 56)` o `rgba(...)` come tre numeri da 0 a 1. */
export function parseCssColor(c: string): [number, number, number] | undefined {
  const m = /^rgba?\(\s*(\d+(?:\.\d+)?)[,\s]+(\d+(?:\.\d+)?)[,\s]+(\d+(?:\.\d+)?)/.exec(c.trim())
  if (!m) return undefined
  return [Number(m[1]) / 255, Number(m[2]) / 255, Number(m[3]) / 255].map(v => Math.round(v * 1000) / 1000) as [number, number, number]
}

export const cssColor = (c: number[]) => `rgb(${c.map(v => Math.round(v * 255)).join(', ')})`
export const hexColor = (c: number[]) => `#${c.map(v => Math.round(v * 255).toString(16).padStart(2, '0')).join('')}`
export function colorFromHex(h: string): [number, number, number] | undefined {
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(h)
  return m ? [parseInt(m[1]!, 16) / 255, parseInt(m[2]!, 16) / 255, parseInt(m[3]!, 16) / 255].map(v => Math.round(v * 1000) / 1000) as [number, number, number] : undefined
}
