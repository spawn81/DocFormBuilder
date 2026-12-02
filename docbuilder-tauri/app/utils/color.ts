import type { Rgb } from '#shared/types/doc'

export const toHex = (c: Rgb | null | undefined): string => (c ? `#${c.map(v => Math.round(v * 255).toString(16).padStart(2, '0')).join('')}` : '#000000')

export const fromHex = (h: string): Rgb => [1, 3, 5].map(i => Number.parseInt(h.slice(i, i + 2), 16) / 255) as Rgb
