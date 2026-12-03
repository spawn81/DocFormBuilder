/** Scorciatoie da tastiera globali. Ignorate mentre si scrive in un campo di input. */
export function useShortcuts() {
  const editor = useEditor()
  const zoomNow = () => (editor.fit.value === 'custom' ? editor.zoom.value : Math.round(editor.pageScaleNow.value / (96 / 72) * 100))

  const typing = (t: EventTarget | null) => {
    const el = t as HTMLElement | null
    if (!el) return false
    return el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || el.isContentEditable
  }

  /** Scorciatoie con Cmd/Ctrl. Restituisce true se gestita. */
  function withModifier(e: KeyboardEvent, inField: boolean) {
    const key = e.key.toLowerCase()
    const always: Record<string, () => void> = {
      o: () => editor.openDialog(),
      s: () => editor.saveProject(),
      e: () => editor.exportPdf()
    }
    const outside: Record<string, () => void> = {
      'a': () => editor.selectAllOnPage(),
      'z': () => (e.shiftKey ? editor.redo() : editor.undo()),
      'y': () => editor.redo(),
      'c': () => editor.copyField(),
      'v': () => editor.pasteField(),
      'd': () => editor.duplicateField(),
      '=': () => editor.setZoom(zoomNow() + 25),
      '+': () => editor.setZoom(zoomNow() + 25),
      '-': () => editor.setZoom(zoomNow() - 25),
      '0': () => {
        editor.fit.value = 'width'
      }
    }
    const action = always[key] ?? (inField ? undefined : outside[key])
    if (!action) return
    // Copia e incolla restano quelli del sistema se non c'è un campo da gestire
    if ((key === 'c' && !editor.selectedFieldId.value) || (key === 'v' && !editor.clipboard.value)) return
    e.preventDefault()
    action()
  }

  function nudge(e: KeyboardEvent) {
    const f = editor.selectedField.value
    const grouped = editor.group.value.size > 0
    if ((!f && !grouped) || editor.tool.value !== 'select' || !e.key.startsWith('Arrow')) return
    e.preventDefault()
    const step = e.shiftKey ? 10 : 1
    const dx = e.key === 'ArrowLeft' ? -step : e.key === 'ArrowRight' ? step : 0
    const dy = e.key === 'ArrowDown' ? -step : e.key === 'ArrowUp' ? step : 0
    if (grouped) {
      editor.moveSelection(dx, dy)
      return
    }
    if (!f) return
    const r = f.widgets[0]!.rect
    editor.moveWidget(f.id, 0, [r[0] + dx, r[1] + dy, r[2] + dx, r[3] + dy])
  }

  function plainKey(e: KeyboardEvent) {
    const tools: Record<string, 'select' | 'text' | 'fill'> = { v: 'select', t: 'text', f: 'fill' }
    const tool = tools[e.key.toLowerCase()]
    if (tool) {
      editor.tool.value = tool
      return
    }
    if (e.key === 'Escape') {
      editor.clearSelection()
      editor.tool.value = 'select'
    } else if ((e.key === 'Delete' || e.key === 'Backspace') && editor.group.value.size > 0) {
      e.preventDefault()
      editor.deleteSelection()
    } else if ((e.key === 'Delete' || e.key === 'Backspace') && editor.selectedItemId.value) {
      e.preventDefault()
      editor.deleteItem(editor.selectedItemId.value)
    } else if ((e.key === 'Delete' || e.key === 'Backspace') && editor.selectedFieldId.value) {
      e.preventDefault()
      editor.deleteField(editor.selectedFieldId.value)
    } else if (e.key === 'PageDown' || e.key === 'PageUp') {
      e.preventDefault()
      editor.goToPage(editor.currentPage.value + (e.key === 'PageDown' ? 1 : -1))
    } else {
      nudge(e)
    }
  }

  function onKey(e: KeyboardEvent) {
    const inField = typing(e.target)
    if (e.metaKey || e.ctrlKey) {
      withModifier(e, inField)
      return
    }
    if (inField) {
      if (e.key === 'Escape') (e.target as HTMLElement).blur()
      return
    }
    if (editor.info.value) plainKey(e)
  }

  onMounted(() => window.addEventListener('keydown', onKey))
  onBeforeUnmount(() => window.removeEventListener('keydown', onKey))
}
