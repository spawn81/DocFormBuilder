import type { DocInfo, ExportInfo, ExportRequest, Project, TextCheck, TextRun } from '#shared/types/doc'

export interface Backend {
  readonly native: boolean
  pickPdf(): Promise<string | null>
  openDocument(path: string): Promise<DocInfo>
  documentBytes(): Promise<Uint8Array>
  textRuns(page: number): Promise<TextRun[]>
  checkTextEdit(page: number, run: number, text: string): Promise<TextCheck>
  pickExportPath(defaultName: string): Promise<string | null>
  exportDocument(request: ExportRequest, outPath: string): Promise<ExportInfo>
  pickProjectSave(defaultName: string): Promise<string | null>
  pickProjectOpen(): Promise<string | null>
  saveProject(path: string, project: Project): Promise<unknown>
  loadProject(path: string): Promise<Project>
  onFileDrop(handler: (paths: string[]) => void): Promise<() => void>
  confirmDiscard(message: string): Promise<boolean>
  onCloseRequested(handler: () => Promise<boolean>): Promise<() => void>
}

export function errorMessage(e: unknown): string {
  if (typeof e === 'string') return e
  if (e instanceof Error) return e.message
  return t('msg.unknown_error')
}

function tauriBackend(): Backend {
  const call = async <T>(cmd: string, args?: Record<string, unknown>) => {
    const { invoke } = await import('@tauri-apps/api/core')
    return invoke<T>(cmd, args)
  }
  return {
    native: true,
    async pickPdf() {
      const { open } = await import('@tauri-apps/plugin-dialog')
      const r = await open({ multiple: false, directory: false, filters: [{ name: t('dialog.pdf'), extensions: ['pdf'] }] })
      return typeof r === 'string' ? r : null
    },
    openDocument: path => call<DocInfo>('open_document', { path }),
    async documentBytes() {
      return new Uint8Array(await call<ArrayBuffer>('document_bytes'))
    },
    textRuns: page => call<TextRun[]>('text_runs', { page }),
    checkTextEdit: (page, run, text) => call<TextCheck>('check_text_edit', { page, run, text }),
    async pickExportPath(defaultName) {
      const { save } = await import('@tauri-apps/plugin-dialog')
      return save({ defaultPath: defaultName, filters: [{ name: t('dialog.pdf'), extensions: ['pdf'] }] })
    },
    exportDocument: (request, outPath) => call<ExportInfo>('export_document', { request, outPath }),
    async pickProjectSave(defaultName) {
      const { save } = await import('@tauri-apps/plugin-dialog')
      return save({ defaultPath: defaultName, filters: [{ name: t('dialog.project'), extensions: ['dbproj'] }] })
    },
    async pickProjectOpen() {
      const { open } = await import('@tauri-apps/plugin-dialog')
      const r = await open({ multiple: false, directory: false, filters: [{ name: t('dialog.project'), extensions: ['dbproj'] }] })
      return typeof r === 'string' ? r : null
    },
    saveProject: (path, project) => call<null>('save_project', { path, project }),
    loadProject: path => call<Project>('load_project', { path }),
    async onFileDrop(handler) {
      const { getCurrentWebview } = await import('@tauri-apps/api/webview')
      return getCurrentWebview().onDragDropEvent((e) => {
        if (e.payload.type === 'drop') handler(e.payload.paths)
      })
    },
    async confirmDiscard(message) {
      const { ask } = await import('@tauri-apps/plugin-dialog')
      return ask(message, { title: t('app.name'), kind: 'warning', okLabel: t('dialog.discard_ok'), cancelLabel: t('dialog.cancel') })
    },
    async onCloseRequested(handler) {
      const { getCurrentWindow } = await import('@tauri-apps/api/window')
      const win = getCurrentWindow()
      return win.onCloseRequested(async (event) => {
        event.preventDefault()
        if (await handler()) await win.destroy()
      })
    }
  }
}

/** Solo per lo sviluppo nel browser: dati di prova generati da `dump_fixture`. */
function browserBackend(): Backend {
  let fixture: { info: DocInfo, runs: Record<string, TextRun[]> } | null = null
  const load = async () => (fixture ??= await (await fetch('/dev/fixture.json')).json())
  const unavailable = () => Promise.reject(new Error(t('msg.desktop_only')))
  return {
    native: false,
    pickPdf: async () => '/esempio/modulo.pdf',
    openDocument: async () => (await load()).info,
    documentBytes: async () => new Uint8Array(await (await fetch('/dev/sample.pdf')).arrayBuffer()),
    textRuns: async page => (await load()).runs[String(page)] ?? [],
    checkTextEdit: async (_p, _r, text) => ({ ok: true, overflow: text.length > 60, usedFallback: /[wkyj€]/i.test(text), missing: [], error: null }),
    pickExportPath: unavailable,
    exportDocument: unavailable,
    pickProjectSave: unavailable,
    pickProjectOpen: unavailable,
    saveProject: unavailable,
    loadProject: unavailable,
    onFileDrop: async () => () => {},
    confirmDiscard: async () => true,
    onCloseRequested: async () => () => {}
  }
}

let instance: Backend | null = null

export function useBackend(): Backend {
  if (!instance) {
    const native = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
    instance = native || !import.meta.dev ? tauriBackend() : browserBackend()
  }
  return instance
}
