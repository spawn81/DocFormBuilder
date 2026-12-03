import { describe, expect, it } from 'vitest'
import type { HistoryOp } from '../shared/types/doc'
import { reduceTextEdits, toExportRequest } from '../app/utils/fieldModel'
import { colorFromHex, hexColor, parseCssColor, segments, styledChars, toSpans } from '../app/utils/richText'

describe('testo con stili', () => {
  it('i caratteri prendono lo stile degli intervalli, l\'ultimo vince per ogni campo', () => {
    const chars = styledChars('abcdef', [
      { start: 1, end: 4, bold: true, scale: 1.5 },
      { start: 3, end: 5, bold: false, color: [1, 0, 0] }
    ])
    expect(chars.map(c => c.style)).toEqual([
      {},
      { bold: true, scale: 1.5 },
      { bold: true, scale: 1.5 },
      { bold: false, scale: 1.5, color: [1, 0, 0] },
      { bold: false, color: [1, 0, 0] },
      {}
    ])
  })
  it('segments e toSpans sono l\'uno l\'inverso dell\'altro', () => {
    const spans = [{ start: 2, end: 5, italic: true }, { start: 7, end: 9, color: [0, 0, 1] as [number, number, number] }]
    const chars = styledChars('0123456789', spans)
    expect(segments(chars).map(s => s.text)).toEqual(['01', '234', '56', '78', '9'])
    expect(toSpans(chars)).toEqual({ text: '0123456789', styles: spans })
  })
  it('gli indici contano i caratteri, non le unità UTF-16', () => {
    const chars = styledChars('a😀b', [{ start: 1, end: 2, bold: true }])
    expect(chars.map(c => c.ch)).toEqual(['a', '😀', 'b'])
    expect(toSpans(chars).styles).toEqual([{ start: 1, end: 2, bold: true }])
  })
  it('senza stili non ci sono intervalli', () => {
    expect(toSpans(styledChars('ciao')).styles).toEqual([])
  })
  it('i colori si convertono da e verso CSS ed esadecimale', () => {
    expect(parseCssColor('rgb(255, 0, 51)')).toEqual([1, 0, 0.2])
    expect(parseCssColor('rgba(0, 128, 0, 0.5)')?.[1]).toBeCloseTo(0.502, 3)
    expect(parseCssColor('red')).toBeUndefined()
    expect(hexColor([1, 0.5, 0])).toBe('#ff8000')
    expect(colorFromHex('#ff8000')).toEqual([1, 0.502, 0])
  })
  it('una riga con soli stili viaggia nella richiesta anche se il testo è uguale', () => {
    const h: HistoryOp[] = [{ kind: 'text', page: 1, run: 0, text: 'orig', styles: [{ start: 0, end: 2, bold: true }] }]
    expect(reduceTextEdits(h, 1).get('1:0')?.styles).toHaveLength(1)
    const req = toExportRequest(h, 1, [{ w: 595, h: 842 }], () => 'orig')
    expect(req.textEdits).toEqual([{ page: 1, run: 0, text: 'orig', fitTo: undefined, styles: [{ start: 0, end: 2, bold: true }] }])
    const plain: HistoryOp[] = [{ kind: 'text', page: 1, run: 0, text: 'orig', styles: [] }]
    expect(toExportRequest(plain, 1, [{ w: 595, h: 842 }], () => 'orig').textEdits).toEqual([])
  })
})
