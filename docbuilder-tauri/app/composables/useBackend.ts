import type { ContentPath, DocInfo, ExportInfo, ExportRequest, Project, TextCheck, TextEdit, TextRun } from '#shared/types/doc'

export interface Backend {
  readonly native: boolean
  pickPdf(): Promise<string | null>
  openDocument(path: string, mergeBorders: boolean): Promise<DocInfo>
  newDocument(width: number, height: number, pages: number): Promise<DocInfo>
  documentBytes(): Promise<Uint8Array>
  textRuns(page: number): Promise<TextRun[]>
  contentPaths(page: number): Promise<ContentPath[]>
  checkTextEdit(edit: TextEdit): Promise<TextCheck>
  previewDocument(request: ExportRequest): Promise<Uint8Array>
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
    openDocument: (path, mergeBorders) => call<DocInfo>('open_document', { path, mergeBorders }),
    newDocument: (width, height, pages) => call<DocInfo>('new_document', { width, height, pages }),
    async documentBytes() {
      return new Uint8Array(await call<ArrayBuffer>('document_bytes'))
    },
    textRuns: page => call<TextRun[]>('text_runs', { page }),
    contentPaths: page => call<ContentPath[]>('content_paths', { page }),
    checkTextEdit: edit => call<TextCheck>('check_text_edit', { edit }),
    async previewDocument(request) {
      return new Uint8Array(await call<ArrayBuffer>('preview_document', { request }))
    },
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

/** Solo per lo sviluppo nel browser: usa il motore Rust vero tramite `dev_server` (vedi README). */
function browserBackend(): Backend {
  const base = 'http://127.0.0.1:8787/api'
  const post = async (path: string, body: unknown = {}) => {
    const r = await fetch(`${base}${path}`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) })
    if (!r.ok) throw new Error(await r.text())
    return r
  }
  const unavailable = () => Promise.reject(new Error(t('msg.desktop_only')))
  return {
    native: false,
    pickPdf: async () => '/esempio/modulo.pdf',
    openDocument: async (_path, mergeBorders) => (await post('/open', { mergeBorders })).json(),
    newDocument: async (width, height, pages) => (await post('/new', { width, height, pages })).json(),
    documentBytes: async () => new Uint8Array(await (await fetch(`${base}/bytes`)).arrayBuffer()),
    textRuns: async page => (await post('/runs', { page })).json(),
    contentPaths: async page => (await post('/paths', { page })).json(),
    checkTextEdit: async edit => (await post('/check', { edit })).json(),
    previewDocument: async request => new Uint8Array(await (await post('/preview', { request })).arrayBuffer()),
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
