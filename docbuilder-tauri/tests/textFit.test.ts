import { describe, expect, it } from 'vitest'
import { planShift } from '../app/utils/textFit'

const field: [number, number, number, number] = [120, 516, 294, 531]

describe('planShift', () => {
  it('sposta il campo oltre il testo mantenendo la larghezza se a destra c\'è posto', () => {
    const [r] = planShift([field], 150, [], 595)!
    expect(r).toEqual([154, 516, 328, 531])
  })

  it('restringe il campo per non coprire ciò che sta a destra', () => {
    // un\'etichetta inizia a 320: il campo finisce 4 punti prima
    const [r] = planShift([field], 150, [{ x1: 320, x2: 370, y1: 514, y2: 530 }], 595)!
    expect(r).toEqual([154, 516, 316, 531])
  })

  it('ignora gli ostacoli su altre righe', () => {
    const [r] = planShift([field], 150, [{ x1: 320, x2: 370, y1: 300, y2: 320 }], 595)!
    expect(r[2]).toBe(328)
  })

  it('non sposta se il campo resterebbe troppo stretto', () => {
    // campo stretto (60 pt), testo fino a 160 e un'etichetta a 185: resterebbero 17 pt
    expect(planShift([[120, 516, 180, 531]], 160, [{ x1: 185, x2: 230, y1: 514, y2: 530 }], 595)).toBeNull()
  })

  it('non esce dalla pagina', () => {
    const [r] = planShift([field], 400, [], 440)!
    expect(r[2]).toBe(432)
    expect(planShift([field], 430, [], 440)).toBeNull()
  })

  it('sposta più campi della stessa quantità', () => {
    const second: [number, number, number, number] = [130, 500, 200, 512]
    const out = planShift([field, second], 150, [], 595)!
    expect(out[0]![0] - field[0]).toBe(out[1]![0] - second[0])
  })
})
