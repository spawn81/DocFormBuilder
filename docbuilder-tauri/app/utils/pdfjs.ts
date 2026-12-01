import type * as PdfJs from 'pdfjs-dist'

let lib: typeof PdfJs | null = null

/** Carica pdf.js solo lato client, con il worker incluso nell'app (nessuna rete). */
export async function loadPdfjs() {
  if (!lib) {
    const mod = await import('pdfjs-dist')
    const worker = (await import('pdfjs-dist/build/pdf.worker.min.mjs?url')).default
    mod.GlobalWorkerOptions.workerSrc = worker
    lib = mod
  }
  return lib
}
