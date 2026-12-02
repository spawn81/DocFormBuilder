import type { Rect } from '#shared/types/doc'

export interface Obstacle {
  x1: number
  x2: number
  y1: number
  y2: number
}

const overlapsVertically = (a: Rect, o: Obstacle) => a[1] < o.y2 && a[3] > o.y1

/**
 * Nuove posizioni dei campi da spostare a destra perché il testo (che arriva a `textEnd`) non li copra.
 * Tutti i campi si spostano della stessa quantità. Se più a destra c'è altro, il campo si restringe
 * (non sotto `minWidth`, o sotto la sua larghezza attuale se è già più stretto). Restituisce `null`
 * se non c'è spazio.
 */
export function planShift(targets: Rect[], textEnd: number, obstacles: Obstacle[], pageWidth: number, gap = 4, minWidth = 24): Rect[] | null {
  if (!targets.length) return []
  const dx = textEnd + gap - Math.min(...targets.map(t => t[0]))
  const out: Rect[] = []
  for (const r of targets) {
    const left = r[0] + dx
    const blockers = obstacles.filter(o => overlapsVertically(r, o) && o.x1 >= r[2] - 1).map(o => o.x1 - gap)
    const limit = Math.min(pageWidth - 8, ...blockers)
    const right = Math.min(r[2] + dx, limit)
    if (right - left < Math.min(minWidth, r[2] - r[0])) return null
    out.push([left, r[1], right, r[3]])
  }
  return out
}
