import type { Rect } from '#shared/types/doc'

/** 100% di zoom = 96 dpi (1 punto = 4/3 px) */
export const PX_PER_PT = 96 / 72

export type Handle = 'nw' | 'n' | 'ne' | 'e' | 'se' | 's' | 'sw' | 'w'

export interface Box { left: number, top: number, width: number, height: number }

export const rectWidth = (r: Rect) => r[2] - r[0]
export const rectHeight = (r: Rect) => r[3] - r[1]

export function normalize(r: Rect): Rect {
  return [Math.min(r[0], r[2]), Math.min(r[1], r[3]), Math.max(r[0], r[2]), Math.max(r[1], r[3])]
}

export function snap(v: number, grid: number) {
  return grid > 0 ? Math.round(v / grid) * grid : v
}

export function clampRect(r: Rect, pageW: number, pageH: number): Rect {
  const w = r[2] - r[0]
  const h = r[3] - r[1]
  const x = Math.min(Math.max(0, r[0]), Math.max(0, pageW - w))
  const y = Math.min(Math.max(0, r[1]), Math.max(0, pageH - h))
  return [x, y, x + w, y + h]
}

export function moveRect(r: Rect, dx: number, dy: number): Rect {
  return [r[0] + dx, r[1] + dy, r[2] + dx, r[3] + dy]
}

export function resizeRect(r: Rect, handle: Handle, dx: number, dy: number, min = 6): Rect {
  let [x1, y1, x2, y2] = r
  if (handle.includes('w')) x1 = Math.min(x1 + dx, x2 - min)
  if (handle.includes('e')) x2 = Math.max(x2 + dx, x1 + min)
  if (handle.includes('s')) y1 = Math.min(y1 + dy, y2 - min)
  if (handle.includes('n')) y2 = Math.max(y2 + dy, y1 + min)
  return [x1, y1, x2, y2]
}

export function round2(r: Rect): Rect {
  return r.map(v => Math.round(v * 100) / 100) as Rect
}

/** Guide di allineamento: bordi e centri degli altri rettangoli vicini a quelli del rettangolo trascinato. */
export function alignGuides(r: Rect, others: Rect[], tolerance: number): { dx: number, dy: number, x: number[], y: number[] } {
  const xs = [r[0], (r[0] + r[2]) / 2, r[2]]
  const ys = [r[1], (r[1] + r[3]) / 2, r[3]]
  let dx = 0
  let dy = 0
  let bestX = tolerance + 1
  let bestY = tolerance + 1
  const gx: number[] = []
  const gy: number[] = []
  for (const o of others) {
    const oxs = [o[0], (o[0] + o[2]) / 2, o[2]]
    const oys = [o[1], (o[1] + o[3]) / 2, o[3]]
    for (const a of xs) for (const b of oxs) {
      const d = b - a
      if (Math.abs(d) <= tolerance && Math.abs(d) < bestX) {
        bestX = Math.abs(d)
        dx = d
      }
    }
    for (const a of ys) for (const b of oys) {
      const d = b - a
      if (Math.abs(d) <= tolerance && Math.abs(d) < bestY) {
        bestY = Math.abs(d)
        dy = d
      }
    }
  }
  const moved = moveRect(r, dx, dy)
  const mxs = [moved[0], (moved[0] + moved[2]) / 2, moved[2]]
  const mys = [moved[1], (moved[1] + moved[3]) / 2, moved[3]]
  for (const o of others) {
    for (const b of [o[0], (o[0] + o[2]) / 2, o[2]]) if (mxs.some(a => Math.abs(a - b) < 0.01)) gx.push(b)
    for (const b of [o[1], (o[1] + o[3]) / 2, o[3]]) if (mys.some(a => Math.abs(a - b) < 0.01)) gy.push(b)
  }
  return { dx, dy, x: gx, y: gy }
}

/** Stile del font di una riga di testo, dal nome PostScript. */
export function fontStyleOf(baseFont: string) {
  const n = (baseFont ?? '').toLowerCase()
  const serif = /times|serif|minion|georgia/.test(n)
  return {
    family: serif ? '"Times New Roman", Times, serif' : 'Arial, "Helvetica Neue", Helvetica, sans-serif',
    bold: /bold|black|heavy/.test(n),
    italic: /italic|oblique/.test(n),
    narrow: /narrow|condensed/.test(n)
  }
}
