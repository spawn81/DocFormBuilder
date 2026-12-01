# Design: DocBuilder

## Versioni installate

Node del progetto: 22.17.1.

| Pacchetto | Versione | Nota |
|---|---|---|
| nuxt | 4.4.8 (fissa) | Le 4.5+ richiedono Node ≥ 22.19 e le 4.6+ ≥ 22.22.3. Si può passare a Nuxt 4.7 dopo aver aggiornato Node. |
| @nuxt/ui | 4.13.1 | Richiede Node ≥ 22.12 |
| @tauri-apps/cli, @tauri-apps/api | 2.13.0 | |
| tauri, tauri-build (Rust) | 2.13 / 2.8 | Rust 1.100 installato |
| pdfjs-dist | 6.5.438 | Richiede Node ≥ 22.13 |
| pnpm | 12.23.0 | già indicato in `packageManager` |

Il progetto sta in `docbuilder-tauri/` ed è partito dallo starter Nuxt UI già presente.
Nuxt gira in modalità SPA (`ssr: false`) e produce file statici in `.output/public`, che Tauri incorpora.

## Scelta tecnica centrale

Leggere, mostrare e scrivere un PDF sono tre problemi distinti. Ognuno usa lo strumento adatto.

| Compito | Strumento | Motivo |
|---|---|---|
| Rendering e posizione del testo | `pdfjs-dist` nella webview | Fedele, già in JS, fornisce testo con coordinate, font e trasformazioni. Non serve distribuire binari nativi (PDFium richiederebbe una libreria per piattaforma nella CI). |
| Lettura/scrittura struttura, stream di contenuto, AcroForm | `lopdf` in Rust | Accesso diretto a oggetti, dizionari e stream. Salvataggio anche incrementale. |
| Font sostitutivo e subset | `ttf-parser` + `subsetter` + Liberation Sans (OFL) incorporata nel binario | Il modulo usa Arial Narrow: si usa Liberation Sans con `Tz` ~82% (Arial Narrow è circa l'82% di Arial), oppure Liberation Sans Narrow 1.x (GPL con eccezione font), da valutare. |

Alternative scartate:
- **pdf-lib (JS)**: non modifica gli stream di contenuto esistenti. Il progetto vecchio `Editor_Moduli_PDF` lo usava e arrivava al limite del "copri e riscrivi".
- **Copri con rettangolo bianco e ridisegna**: il testo vecchio resta nel file, selezionabile e copiabile. È un difetto di privacy e di correttezza, quindi escluso da R-3.4.
- **Convertire in HTML**: perde impaginazione e font.

## Architettura

```
┌─────────────────────── Webview (Nuxt + Vue + Nuxt UI) ───────────────────────┐
│ pages/index.vue ─ AppShell                                                    │
│   Toolbar │ ThumbnailRail │ PageCanvas (pdf.js) + OverlayLayer │ Inspector    │
│                                                                               │
│ stores (Pinia-less: composables con state condiviso)                          │
│   useDocument   file, pdf.js doc, pagine, zoom                                │
│   useEditModel  elenco operazioni, undo/redo, selezione                       │
│   useFields     campi esistenti + nuovi (modello unificato)                   │
└───────────────┬───────────────────────────────────────────────────────────────┘
                │ invoke() (comandi Tauri, JSON)
┌───────────────▼──────────────── Rust (src-tauri) ─────────────────────────────┐
│ commands.rs   open_pdf_info, list_fields, export_pdf, save_project, load_project │
│ pdf/                                                                          │
│   document.rs   carica con lopdf, ricerca pagine, risorse                     │
│   acroform.rs   lettura/creazione campi, albero nomi, /DA, /Q, /MaxLen, /Ff   │
│   appearance.rs generazione /AP per ogni tipo di campo                        │
│   textedit.rs   riscrittura operatori Tj/TJ/Tf/Tm, rimozione testo sostituito │
│   fonts.rs      riuso font originale o incorporamento sostitutivo (subset)    │
│   xfa.rs        rimozione /XFA                                                │
│   export.rs     applica le operazioni in ordine e scrive il file              │
└───────────────────────────────────────────────────────────────────────────────┘
```

Il frontend non modifica mai il PDF. Costruisce un elenco di **operazioni** e Rust le applica in un unico passaggio all'esportazione. Questo dà annulla/ripristina gratuito, un file originale sempre intatto e un formato di progetto banale.

### Modello delle operazioni (contratto frontend ↔ Rust)

```ts
type Op =
  | { type: 'text.replace'; page: number; runId: string; newText: string }
  | { type: 'field.add';    field: NewField }
  | { type: 'field.update'; id: string; patch: Partial<FieldProps> }
  | { type: 'field.move';   id: string; rect: Rect }
  | { type: 'field.delete'; id: string }
  | { type: 'field.value';  id: string; value: string | boolean | string[] }
```

`runId` identifica una "riga di testo": per ogni pagina l'app calcola raggruppando i frammenti di pdf.js
per baseline e font. Rust ricava gli stessi gruppi dallo stream di contenuto e li fa coincidere per posizione, con una tolleranza.
Un test di integrazione garantisce che i due calcoli concordino sul documento di esempio.

Le definizioni dei tipi vivono in un solo posto (`shared/types.ts`) e il lato Rust usa `serde` con gli stessi nomi, verificati da un test di serializzazione.

### Modifica del testo (R-3)

1. Rust decodifica lo stream di contenuto di pagina (concatenando `/Contents`, applicando i filtri).
2. Percorre gli operatori mantenendo lo stato grafico e di testo (`Tf`, `Tm`, `Td`, `TL`, `Tc`, `Tw`, `Tz`, `q/Q`, `cm`), come richiesto per sapere dove cade ogni stringa.
3. Per la riga da modificare:
   - **Caso A, font utilizzabile**: se il font incorporato contiene tutti i glifi del nuovo testo, sostituisce la stringa nell'operatore con i codici del font. Il kerning del `TJ` viene azzerato per la riga.
   - **Caso B, glifi mancanti** (tipico con font subset): elimina gli operatori della riga, incorpora un subset di Liberation Sans nelle risorse della pagina e scrive il nuovo testo nella stessa posizione, con corpo e colore uguali. La riga è marcata come "font sostituito" per l'avviso in UI.
4. Rimozione reale: in entrambi i casi il testo originale non rimane nello stream.
5. Larghezza: viene calcolata con le metriche del font usato. Se supera la larghezza di partenza oltre una tolleranza, l'UI mostra l'avviso.
6. Font con codifica composita (Type0/Identity-H) usano la mappa `ToUnicode` inversa per trovare i glifi.

Questo è il punto più rischioso del progetto: si prototipa per primo (task 4) sul documento di esempio prima di costruire il resto.

#### Esito del prototipo (task 4.1-4.3, 4.5)

Implementato in `src-tauri/crates/docbuilder-pdf/src/textedit.rs`, con 6 test su pagina 1 del documento reale.

- Una **riga** è l'insieme dei frammenti `Tj`/`TJ` con la stessa baseline nello stesso `BT`, separati da meno di 3 corpi (il testo giustificato ha spazi larghi). Il font può cambiare nella riga.
- La modifica usa il **diff**: prefisso e suffisso comuni restano intatti. Solo i frammenti toccati vengono riscritti, ciascuno nel proprio font.
- Ogni frammento riscritto diventa `[stringa  n] TJ`. `n` compensa la differenza di larghezza, quindi il punto corrente dopo l'operatore coincide con l'originale e il resto della pagina non si sposta.
- Quando mancano glifi nel font del frammento il risultato è l'errore `MissingGlyphs`. Il caso B (font sostitutivo) non è ancora implementato ed è necessario: vedi `docs/sample-analysis.md`.
- Dettaglio non ancora gestito: gli operatori `'` e `"` aggiornano la posizione ma non producono righe modificabili.

### Campi (R-2, R-4)

- Lettura: si attraversa `/AcroForm /Fields` ricorsivamente. Il nome pieno è la concatenazione dei `/T` con il punto. Il tipo deriva da `/FT` e `/Ff` (radio, pushbutton, combo, comb, multiline). I widget dei radio condividono un padre.
- Scrittura nuovi campi: dizionario widget + campo, aggiunto a `/Annots` della pagina e a `/Fields`. Per ogni campo `/DA` coerente con `/DR` dell'AcroForm.
- Appearance: Rust genera `/AP /N` per ogni campo (testo, caselle, radio, combo) in modo che il file appaia correttamente anche in lettori che non rigenerano. Si imposta `/NeedAppearances true` come rete di sicurezza.
- Comb: `/Ff` con bit 25 e `/MaxLen`; l'aspetto disegna un carattere per casella.
- Unicità del nome: validata in UI, riverificata in Rust (errore chiaro in caso di collisione).

### Interfaccia

**Direzione visiva** (per evitare l'aspetto generico da template):
- Strumento di lavoro, non pagina di marketing. Nessun gradiente, nessun effetto vetro, nessuna ombra decorativa, nessuna emoji, nessun hero.
- Un solo colore d'accento (blu desaturato, definito in `app.config.ts` e nei token CSS), il resto grigio neutro. Rosso e giallo solo per errori e avvisi.
- Font di sistema (`-apple-system`, `Segoe UI`) per l'interfaccia, monospazio per i nomi di campo.
- Griglia a 4 px, angoli piccoli (4 px), bordi sottili da 1 px al posto delle ombre.
- Densità alta: righe da 28-32 px nel pannello campi, icone Lucide a 16 px, etichette corte.
- Lo stato è visibile: le modifiche non salvate, i campi con avvisi, la modalità attiva.
- Le regole ESLint già attive di Nuxt UI vietano colori della palette fissa: si usano solo token semantici (`primary`, `neutral`, `error`).

**Layout** (finestra minima 1024×640):

```
┌ Barra titolo: nome file ● · Apri · Esporta ─────────────────────────────────────┐
│ Strumenti: Seleziona │ Testo │ Compila │ ─ │ Testo▭ Casella ☑ Radio ◉ Menu ▾ …  │
├────────┬──────────────────────────────────────────────────────┬────────────────┤
│ Pagine │                                                      │ Proprietà      │
│ (miniat│             Pagina (canvas + overlay)                │  / Campi       │
│ ure)   │                                                      │ (tab)          │
├────────┴──────────────────────────────────────────────────────┴────────────────┤
│ Pagina 3/32 · Zoom 100% · 412 campi · modalità Testo                            │
└─────────────────────────────────────────────────────────────────────────────────┘
```

Componenti Nuxt UI usati: `UApp`, `UButton`, `UTooltip`, `UTabs`, `UInput`, `USelect`, `UCheckbox`, `USwitch`, `UFormField`, `UTable` (elenco campi), `UModal`, `UToast`, `UDropdownMenu`, `UKbd`, `UProgress`, `UEmpty`.
Il canvas della pagina e il livello di overlay sono componenti propri.

**Overlay**: un livello DOM sopra il canvas con un elemento per ogni campo e riga di testo modificabile.
Le coordinate PDF (origine in basso a sinistra, punti) si convertono con la matrice di viewport di pdf.js, a ogni zoom.
Campi esistenti e nuovi hanno lo stesso modello e lo stesso componente di rendering.

### Struttura delle cartelle

```
docbuilder-tauri/
  app/
    app.vue, app.config.ts, assets/css/main.css
    pages/index.vue
    components/  Toolbar.vue ThumbnailRail.vue PageView.vue FieldOverlay.vue
                 TextRunEditor.vue Inspector.vue FieldList.vue ExportDialog.vue
    composables/ useDocument.ts useEditModel.ts useFields.ts useTauri.ts useShortcuts.ts
    utils/       geometry.ts textRuns.ts
  shared/types.ts
  src-tauri/
    src/ main.rs lib.rs commands.rs pdf/{...}
    assets/fonts/LiberationSans-{Regular,Bold,Italic,BoldItalic}.ttf
    tests/ fixtures/ (PDF di prova) *.rs
  .github/workflows/ ci.yml release.yml
```

### Sicurezza

- CSP attivata (oggi `null` nel `tauri.conf.json`): `default-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; worker-src 'self' blob:`.
- Permessi minimi nelle capability: solo `core:default`, `dialog:default` e lettura/scrittura sui percorsi scelti dall'utente.
- I percorsi arrivano a Rust dal dialogo di sistema. I comandi non accettano percorsi arbitrari dall'interfaccia senza essere stati scelti prima.
- Il PDF è considerato input non attendibile: limiti su dimensione, profondità di ricorsione e numero di oggetti nel parser; nessuna esecuzione di JavaScript incorporato (pdf.js con `isEvalSupported: false`).

### Test

| Livello | Cosa |
|---|---|
| Rust, unità | Parser di stream, stato grafico, calcolo larghezza, generazione `/AP` |
| Rust, integrazione | Documento di esempio: conteggio campi, esportazione, `qpdf --check`, assenza del testo vecchio in `pdftotext` |
| Frontend, unità (Vitest) | Conversione coordinate, raggruppamento di righe, modello operazioni e undo |
| Frontend, componenti | Pannello proprietà, validazione nomi |
| Manuale | Acrobat Reader, Anteprima, Chrome, Edge (checklist nel repo) |

### Rischi

| Rischio | Effetto | Mitigazione |
|---|---|---|
| Font subset senza i glifi nuovi | Testo non rappresentabile | Caso B con font sostitutivo, avviso |
| XFA nel modulo | Acrobat ignora le modifiche | R-8: rimozione di `/XFA` |
| Righe divise in più `Tj` o con `TJ` complessi | Mappatura errata riga/stream | Raggruppamento per baseline, test sul documento di esempio, prototipo anticipato |
| `lopdf` non copre un caso (filtri rari, xref stream) | Errore in apertura | Messaggio chiaro; valutare `pdf-writer`/`qpdf` solo se necessario |
| Nomi di campo duplicati dopo la duplicazione | Campi che si sovrascrivono | Suffisso automatico e validazione |
| Firma macOS/Windows assente | Avvisi di sistema alla prima apertura | Documentato nel README; firma in una fase successiva |

### Workspace Rust

`src-tauri/` contiene l'app Tauri e il crate `crates/docbuilder-pdf` (lopdf, nessuna dipendenza da Tauri). Test ed esempi del PDF compilano solo il secondo: circa 210 MB di `target` invece di 1,4 GB, e senza ricompilare Tauri. Il crate dell'app dipenderà da `docbuilder-pdf` quando si collegheranno i comandi. Profilo `dev` senza info di debug e senza build incrementale. Profilo `release` con LTO, `opt-level = "s"`, `strip` e `panic = "abort"` per ridurre l'eseguibile.
