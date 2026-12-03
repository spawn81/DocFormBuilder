import type { ContentItem, HistoryOp, Rect } from '#shared/types/doc'
import { moveRect, normalize } from '~/utils/geometry'

/** Chiave di un widget nella selezione multipla. */
export const widgetKey = (fieldId: string, index: number) => `f:${fieldId}:${index}`
export const itemKey = (id: string) => `i:${id}`

/** Riquadro che contiene un elemento disegnato. */
export function itemBounds(i: ContentItem): Rect {
  return i.type === 'line' ? normalize([i.x1, i.y1, i.x2, i.y2]) : normalize(i.rect)
}

export function itemMoved(i: ContentItem, dx: number, dy: number): ContentItem {
  if (i.type === 'line') return { ...i, x1: i.x1 + dx, y1: i.y1 + dy, x2: i.x2 + dx, y2: i.y2 + dy }
  return { ...i, rect: moveRect(i.rect, dx, dy) }
}

/** Vero se i due rettangoli hanno almeno un punto in comune. */
export function intersects(a: Rect, b: Rect): boolean {
  const [p, q] = [normalize(a), normalize(b)]
  return p[0] <= q[2] && p[2] >= q[0] && p[1] <= q[3] && p[3] >= q[1]
}

export interface Bounded {
  rect: Rect
  pageW: number
  pageH: number
}

/** Limita lo spostamento di gruppo in modo che nessun elemento esca dalla propria pagina. */
export function clampGroupDelta(items: Bounded[], dx: number, dy: number): { dx: number, dy: number } {
  let minX = -Infinity
  let maxX = Infinity
  let minY = -Infinity
  let maxY = Infinity
  for (const { rect, pageW, pageH } of items) {
    const r = normalize(rect)
    minX = Math.max(minX, -r[0])
    maxX = Math.min(maxX, pageW - r[2])
    minY = Math.max(minY, -r[1])
    maxY = Math.min(maxY, pageH - r[3])
  }
  // se il gruppo è più largo della pagina non c'è un intervallo valido: lo spostamento si annulla
  return {
    dx: minX > maxX ? 0 : Math.min(Math.max(dx, minX), maxX),
    dy: minY > maxY ? 0 : Math.min(Math.max(dy, minY), maxY)
  }
}

/** Posizione nella cronologia dopo un annulla: le voci dello stesso gruppo si annullano insieme. */
export function undoTarget(history: HistoryOp[], cursor: number): number {
  let c = cursor - 1
  while (c > 0 && history[c]?.batch !== undefined && history[c - 1]?.batch === history[c]!.batch) c -= 1
  return Math.max(0, c)
}

/** Posizione dopo un ripristina: le voci dello stesso gruppo si ripristinano insieme. */
export function redoTarget(history: HistoryOp[], cursor: number): number {
  const b = history[cursor]?.batch
  let c = cursor + 1
  while (b !== undefined && history[c]?.batch === b) c += 1
  return Math.min(c, history.length)
}
