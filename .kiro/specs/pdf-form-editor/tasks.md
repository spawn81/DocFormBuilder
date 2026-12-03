# Piano dei task

Legenda: `[x]` fatto, `[ ]` da fare. I numeri R-x rimandano a `requirements.md`.
L'ordine riduce il rischio: prima il punto più difficile (modifica del testo), poi l'interfaccia.

## 0. Base del progetto
- [x] 0.1 Verificare Node 22.17.1 e scegliere versioni compatibili (Nuxt 4.4.8, Nuxt UI 4.13.1, Tauri 2.13, pnpm 12.23).
- [x] 0.2 Installare dipendenze: `@tauri-apps/cli`, `@tauri-apps/api`, `pdfjs-dist`.
- [x] 0.3 `tauri init`, `ssr: false`, finestra e identificatore app, `cargo check` ok.
- [x] 0.4 Workflow `release.yml` per Windows e macOS (R-9).
- [x] 0.5 PDF di esempio in `src-tauri/crates/docbuilder-pdf/tests/Modulo iscrizione concorso PNRR3 2025 - secondaria.pdf`.
- [x] 0.6 Prima esecuzione `pnpm tauri dev` e verifica della finestra. (avviata `pnpm tauri dev`: finestra e comandi Rust partono senza errori; la finestra nativa non è stata ispezionata a schermo)
- [x] 0.7 Aggiungere a `ci.yml` i job Rust (`cargo fmt --all --check`, `clippy --workspace -D warnings`, `cargo test -p docbuilder-pdf` senza dipendenze di sistema di Tauri) su ubuntu e windows, con le dipendenze di sistema di Tauri su Linux.
- [x] 0.8 Attivare la CSP e restringere le capability (design: Sicurezza).

## 1. Analisi del documento di esempio (de-risking)
- [x] 1.1 Esempi `crates/docbuilder-pdf/examples/inspect.rs`, `inspect2.rs`, `runs.rs`, `coverage.rs` (qpdf non è installato): elencare campi, tipi, flag, presenza di `/XFA`, font della pagina 1, struttura di `/Contents`.
- [x] 1.2 Risultati in `docbuilder-tauri/docs/sample-analysis.md` e correggere design e requisiti dove i fatti differiscono.

## 2. Nucleo Rust: lettura e campi (R-2)
- [x] 2.1 `pdf/document.rs`: caricamento con limiti, errori tipizzati (`thiserror`).
- [x] 2.2 (atteso: 1250 widget, 7 annotazioni non-widget da preservare) `pdf/acroform.rs`: lettura ricorsiva dei campi e dei widget, nome pieno, tipo, valore, rettangolo, pagina.
- [x] 2.3 Comando `list_fields` e test di integrazione sul documento di esempio (conteggio atteso da 1.1).
- [x] 2.4 `pdf/xfa.rs`: rilevare e rimuovere `/XFA` (R-8). Il documento di esempio non ha XFA: basta un test su un PDF costruito ad hoc.

## 3. Esportazione base con campi (R-4, R-6)
- [x] 3.1 `export.rs`: applicare `field.value`, `field.update`, `field.move`, `field.delete`.
- [x] 3.2 `appearance.rs`: `/AP` per testo, multilinea, checkbox, radio, combo, comb.
- [x] 3.3 `field.add` per tutti i tipi, con `/DA` e `/DR` coerenti.
- [x] 3.4 Test: esportare, verificare con `qpdf --check`, rileggere i campi, confrontare con l'attesa.
- [x] 3.5 Verifica manuale: i campi del PDF esportato restano compilabili (confermato dall'utente; Anteprima/QuickLook controllato dall'assistente). Acrobat ed Edge non provati.

## 4. Modifica del testo (R-3), il punto più rischioso
- [x] 4.1 Interprete dello stream di contenuto con stato grafico e di testo.
- [x] 4.2 Estrazione delle righe di testo (posizione, font, corpo, colore) e confronto con quelle di pdf.js sul documento di esempio.
- [x] 4.3 Caso A: sostituzione nel font esistente con codifica semplice e composita (`ToUnicode`).
- [x] 4.4 **Obbligatorio** (vedi analisi: il grassetto non ha 21 caratteri comuni). Caso B: incorporamento subset di Liberation Sans, rimozione delle righe originali, nuova riga.
- [x] 4.5 Calcolo della larghezza e segnalazione di overflow.
- [x] 4.6 Test (fatti per il caso A in `crates/docbuilder-pdf/tests/textedit.rs`: sostituzione, testo vecchio assente, resto invariato, glifi mancanti, overflow; mancano caso B e verifica visiva): `pdftotext` non contiene più il testo vecchio, contiene il nuovo; il resto della pagina è invariato (confronto del raster fuori dall'area modificata). Verifica A3 e A4.
- [x] 4.7 (risposta provvisoria: il caso A funziona sul documento reale; il caso B è inevitabile) **Punto di decisione**: se la fedeltà su più righe non è accettabile, fermarsi e rivedere il design con l'utente prima di proseguire.

- [x] 4.8 Se il frammento in cui cade la modifica ha un font troppo povero (`C2_n`), provare prima i font dei frammenti vicini della stessa riga, poi il caso B. (sostituito da una soluzione migliore: ogni carattere mancante va nel font di ripiego, gli altri restano nel font originale)
- [x] 4.9 Raggruppamento a livello di pagina completa (le righe di pdf.js e quelle di Rust devono coincidere): test di confronto. (non più necessario: le righe vengono sempre calcolate da Rust, la UI non le ricalcola)

## 5. Interfaccia base (R-1, R-7)
- [x] 5.1 Token di tema in `app.config.ts` e `main.css` (accento unico, neutri, raggio 4 px, font di sistema).
- [x] 5.2 `AppShell`: barra strumenti, binari laterali, barra di stato, tema chiaro/scuro.
- [x] 5.3 Dialogo di apertura, drag & drop, stato vuoto con `UEmpty`.
- [x] 5.4 `useDocument` con pdf.js (worker locale, `isEvalSupported: false`), rendering a richiesta delle pagine visibili, miniature.
- [x] 5.5 Zoom, adattamento a larghezza e pagina, scorrimento continuo.
- [x] 5.6 Errori di apertura (R-1.5) con messaggi specifici.

## 6. Campi nell'interfaccia (R-2, R-4)
- [x] 6.1 Comando `list_fields` collegato, `useFields`, `FieldOverlay` con conversione coordinate.
- [x] 6.2 Elenco campi con ricerca, selezione sincronizzata con la pagina.
- [x] 6.3 Modalità Compila con tutti i tipi di campo.
- [x] 6.4 Strumenti di creazione per trascinamento, maniglie, frecce, scatto a griglia, guide di allineamento.
- [x] 6.5 Pannello proprietà con validazione del nome (unicità, caratteri).
- [x] 6.6 Duplica, elimina, copia/incolla, rinomina automatica dei blocchi duplicati.

## 7. Modifica del testo nell'interfaccia (R-3)
- [x] 7.1 Raggruppamento delle righe da pdf.js (`utils/textRuns.ts`), con test. (le righe arrivano da Rust con `text_runs`, quindi niente raggruppamento in TypeScript)
- [x] 7.2 `TextRunEditor`: modifica sul posto, stile identico, indicatori di avviso (font sostituito, overflow).
- [x] 7.3 Collegamento all'elenco delle operazioni.

## 8. Modello di modifica, annulla, progetto (R-5, R-6)
- [x] 8.1 `useEditModel`: elenco operazioni, undo/redo, indicatore di modifiche non salvate.
- [x] 8.2 Scorciatoie da tastiera (`useShortcuts`), `UKbd` nei tooltip.
- [x] 8.3 Esportazione con dialogo di salvataggio e avanzamento.
- [x] 8.4 Salvataggio e apertura di `.dbproj`.
- [x] 8.5 Conferma all'uscita con modifiche non salvate.

## 9. Rifinitura e accessibilità (R-7)
- [x] 9.1 Verifica contrasto AA, focus visibile, navigazione da tastiera. (axe-core su tema chiaro e scuro: nessuna violazione; vedi `docs/verification.md`)
- [x] 9.2 Stringhe in file separato (`i18n` minimale, solo italiano).
- [x] 9.3 Icona app e nome (`pnpm tauri icon`), pagina "Informazioni".
- [x] 9.4 Revisione visiva con la checklist "non sembra un template": nessun gradiente/ombre/emoji, accento unico, densità coerente.

## 10. Distribuzione (R-9)
- [ ] 10.1 Provare `release.yml` con un tag `v0.1.0-rc1`: verificare `.msi`/`.exe` e `.dmg` allegati alla release in bozza.
- [ ] 10.2 Provare l'installer su una macchina Windows pulita (WebView2 è installato da Windows 11 e, di norma, da Windows 10 aggiornato).
- [x] 10.3 README con istruzioni di build, avvisi di firma assente (SmartScreen, Gatekeeper).
- [ ] 10.4 Valutare firma del codice (certificato Windows, Apple Developer ID) come fase successiva.

## 11. Verifica finale
- [x] 11.1 Eseguire tutti i criteri A1-A9 con il documento di esempio e registrare l'esito.

## 12. Seconda fase: anteprima fedele, bordi, testo più lungo, PDF da zero
- [x] 12.1 Anteprima fedele: il motore genera il PDF reale a ogni modifica (`preview_document`), al posto dei riquadri approssimati.
- [x] 12.2 `Session` condivisa tra l'app e `examples/dev_server.rs` (motore vero nel browser per provare l'interfaccia).
- [x] 12.3 Bordi: eliminare, spostare e ridimensionare un campo segue il riquadro disegnato nella pagina (`borders.rs`). Interruttore "Elimina anche il riquadro".
- [x] 12.4 Testo più lungo: rileva i campi e il testo coperti (`collisions`), propone Adatta (Tz fino al 75%, corpo fino all'80%), Sposta i campi (restringendoli se serve) o Lascia così.
- [x] 12.5 PDF da zero: nuovo documento (formato, orientamento, pagine), casella di testo libera, linea, rettangolo, intestazione e piè di pagina con segnaposto, aggiunta di pagine in fondo.
- [x] 12.6 Progetti `.dbproj` con elementi, intestazione, pagine e documento vuoto.
- [x] 12.7 Eliminare, duplicare e riordinare le pagine (menu e trascinamento nelle miniature). Ogni pagina ha una chiave stabile (`PageSpec`, `pages.rs`); la copia ha contenuto ed elementi liberi ma non i campi del modulo.
- [x] 12.7b Bordi a quattro linee uniti in un rettangolo all'apertura (opzione nel menu Progetto).
- [x] 12.7c Selezione multipla di campi ed elementi liberi: rettangolo di selezione, Maiusc/Cmd/Ctrl + clic, Cmd/Ctrl + A; spostamento col mouse, con le frecce o di un valore preciso; elimina; un solo passo di annulla.
- [x] 12.7d Spostare righe di testo, linee e riquadri del PDF originale (anche insieme ai campi): `Edit.dx/dy` nel motore del testo (matrice del testo spostata e ripristinata, ritaglio allargato) e `ContentMove` per i tracciati (`borders::move_paths`).
- [x] 12.7e Eliminare righe di testo, linee, riquadri e immagini originali; simboli e immagini selezionabili e spostabili; cornici grandi cliccabili sul bordo.
- [x] 12.8a Font installati (se si possono incorporare) e famiglie libere Carlito e Caladea per le lettere mancanti (`fonts.rs`).
- [x] 12.8b Stile di parti di una riga: grassetto, corsivo, corpo e colore (`Edit.styles`, `RunEditor`).
- [ ] 12.8c Liberation Mono e font di sistema per il testo libero.
- [ ] 12.9 Pagine ruotate, PDF con password, firme (vedi piano).
