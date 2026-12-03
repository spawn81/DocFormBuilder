# DocBuilder

[![Ultima versione](https://img.shields.io/github/v/release/spawn81/DocFormBuilder?label=ultima%20versione&color=3b5d8a)](https://github.com/spawn81/DocFormBuilder/releases/latest)
[![Scarica](https://img.shields.io/badge/scarica-Windows%20%C2%B7%20macOS-3b5d8a)](https://github.com/spawn81/DocFormBuilder/releases/latest)
[![Licenza: GPL-3.0](https://img.shields.io/badge/licenza-GPL--3.0-3b5d8a)](LICENSE)
[![CI](https://github.com/spawn81/DocFormBuilder/actions/workflows/ci.yml/badge.svg)](https://github.com/spawn81/DocFormBuilder/actions/workflows/ci.yml)

Editor di moduli PDF per Windows e macOS. Apre un PDF con campi compilabili, ne conserva impaginazione e stili,
permette di riscrivere il testo, compilare i campi, aggiungerne di nuovi e di esportare un nuovo PDF con i campi ancora compilabili.
Il file originale non viene mai modificato e nulla lascia il computer.

## Scaricare

Gli installer dell'ultima versione sono nella pagina [**Releases**](https://github.com/spawn81/DocFormBuilder/releases/latest).

| Sistema | File |
|---|---|
| Windows | `DocBuilder_x.y.z_x64-setup.exe` oppure `.msi` |
| macOS Apple Silicon | `DocBuilder_x.y.z_aarch64.dmg` |
| macOS Intel | `DocBuilder_x.y.z_x64.dmg` |

I file non sono firmati. Alla prima apertura:
- **Windows**: SmartScreen mostra "Windows ha protetto il PC". Scegli *Ulteriori informazioni*, poi *Esegui comunque*.
- **macOS**: l'app non è notarizzata da Apple, quindi alla prima apertura compare "Apple non è in grado di verificare che DocBuilder non contenga malware".
  Chiudi la finestra con *Fine*, apri *Impostazioni di Sistema → Privacy e sicurezza*, scorri fino a *Sicurezza* e premi *Apri comunque*
  (su macOS 14 e precedenti basta anche tasto destro sull'app, poi *Apri*). In alternativa, da Terminale:
  `xattr -dr com.apple.quarantine /Applications/DocBuilder.app`.
  Se macOS dice che l'app è "danneggiata", stai usando una versione precedente alla 0.1.2.

## Uso

| Modalità | Tasto | Cosa fa |
|---|---|---|
| Seleziona | `V` | Seleziona, sposta e ridimensiona i campi. Pannello laterale per proprietà e posizione. |
| Modifica testo | `T` | Clic su una riga del documento per riscriverla. |
| Compila | `F` | Inserisce i valori direttamente nei campi. |
| Nuovo campo | menu | Trascina sulla pagina: testo, multilinea, caselle, casella di controllo, scelta singola, menu, elenco. |
| Stile del testo | Modifica testo | Mentre riscrivi una riga selezioni una parte e scegli grassetto, corsivo, corpo o colore dalla barra sopra la riga. Le lettere che il documento non contiene si prendono dallo stesso font installato nel computer (se lo permette), altrimenti da Carlito, Caladea o Liberation. |
| Selezione multipla | Seleziona | Trascina un rettangolo sulla pagina oppure Maiusc/Cmd/Ctrl + clic; Cmd/Ctrl + A seleziona la pagina. Vale anche per le righe di testo, le linee, i riquadri, i simboli e le immagini del PDF originale (quelli che stanno per intero nel rettangolo, oppure clic sul bordo); Canc li elimina. Si spostano col mouse, con le frecce (Maiusc: 10 pt) o inserendo i punti nel pannello. |
| Inserisci | menu | Casella di testo libera, linea, rettangolo (trascina sulla pagina). |
| Pagina | menu | Aggiungi una pagina in fondo (eliminare, duplicare e riordinare: menu `…` o trascinamento nelle miniature); intestazione e piè di pagina con `{page}`, `{pages}`, `{date}`, `{title}`. |
| Nuovo | pulsante | Crea un PDF da zero: formato (A4, A5, A3, Lettera, Legal), orientamento, numero di pagine. |

Scorciatoie: `Ctrl/⌘+Z` annulla, `Ctrl/⌘+Shift+Z` ripristina, `Ctrl/⌘+E` esporta, `Ctrl/⌘+S` salva il progetto (`.dbproj`),
`Ctrl/⌘+C/V/D` copia, incolla, duplica un campo, `Canc` elimina, frecce spostano (`Maiusc` = 10 punti), `Alt` durante il trascinamento disattiva le guide.

## Come funziona la modifica del testo

Il testo originale viene sostituito nello stream del PDF, non coperto da un rettangolo: il vecchio testo non resta nel file.
Cambia solo la parte che hai modificato, nel font del documento. I caratteri che quel font non contiene (nei PDF
i font sono incorporati solo con i glifi usati) vengono scritti con Liberation Sans/Serif, compatibile con Arial/Times;
la riga è segnalata con un avviso. Il resto della pagina non si sposta. Il testo più largo dell'originale può
sovrapporsi al contenuto vicino e viene segnalato.

## Limiti noti

- Non gestisce PDF protetti da password, firme digitali, scansioni (nessun OCR) né pagine ruotate.
- La modifica del testo è per riga, non per paragrafo, e non riflusso la pagina. Se il testo allungato copre un campo o altro testo, l'app propone di adattarlo (stringe fino al 75% della larghezza e all'80% del corpo) o di spostare i campi.
- Una pagina duplicata ha contenuto ed elementi liberi dell'originale, ma non i suoi campi né i collegamenti. Eliminare una pagina elimina anche i suoi campi.
- Il testo libero usa Liberation Sans e Serif (niente font di sistema).
- I riquadri disegnati nella pagina si seguono (eliminazione e spostamento del campo) solo se sono rettangoli o percorsi chiusi che racchiudono il campo con un margine fino a 5 punti.
- Il font sostitutivo di Arial Narrow è Liberation Sans compressa all'82%: molto simile, non identico.
- pdf.js non incorpora i font standard né le mappe dei caratteri CJK: PDF senza font incorporati o con codifiche orientali possono apparire diversi nell'anteprima.
- Le modifiche di testo hanno un'anteprima approssimata sullo schermo. Il risultato esatto è nel PDF esportato.

## Sviluppo

Richiede Node ≥ 22.12 (testato con 22.17), pnpm 12 e Rust stabile.
Su Linux servono anche le dipendenze di sistema di Tauri (`libwebkit2gtk-4.1-dev` e altre, vedi `.github/workflows/ci.yml`).

```bash
cd docbuilder-tauri
pnpm install
pnpm tauri dev        # app desktop
pnpm test             # test del frontend
pnpm test:rust        # test del motore PDF
pnpm tauri build      # installer per il sistema corrente
```

Nuxt è fissato alla 4.4.8: le versioni 4.5+ richiedono Node ≥ 22.19.

### Interfaccia nel browser

Per lavorare sull'interfaccia senza avviare Tauri, con il motore PDF vero:

```bash
# terminale 1: motore PDF sul localhost (porta 8787)
cd docbuilder-tauri/src-tauri
cargo run -p docbuilder-pdf --example dev_server -- "crates/docbuilder-pdf/tests/Modulo iscrizione concorso PNRR3 2025 - secondaria.pdf"

# terminale 2: interfaccia, poi apri http://127.0.0.1:3000/?demo
cd docbuilder-tauri && pnpm dev
```

Senza `?demo` si parte dalla schermata iniziale (Nuovo documento / Apri). Salvataggio ed esportazione funzionano solo nell'app desktop.

### Struttura

```
docbuilder-tauri/
  app/                         interfaccia (Nuxt, Vue, Nuxt UI)
  shared/types/doc.ts          tipi condivisi con il backend
  tests/                       test Vitest
  src-tauri/
    src/                       comandi Tauri
    crates/docbuilder-pdf/     motore PDF (lopdf), senza dipendenze da Tauri
.kiro/specs/pdf-form-editor/   requisiti, design e task
```

## Rilascio

Un tag `v*` avvia `.github/workflows/release.yml`, che compila Windows e macOS (Apple Silicon e Intel) e pubblica la release.

```bash
git tag v0.1.3 && git push origin v0.1.3
```

Il numero di versione dell'app è in `docbuilder-tauri/src-tauri/tauri.conf.json` e in `Cargo.toml`.

## Licenze
DocBuilder è software libero: puoi ridistribuirlo e modificarlo secondo i termini della [GNU General Public License](LICENSE),
versione 3 o successiva. Chi distribuisce versioni modificate deve renderne disponibile il codice sorgente con la stessa licenza.
Il programma è distribuito senza alcuna garanzia.
I font Liberation, Carlito e Caladea (SIL OFL 1.1) sono in `docbuilder-tauri/src-tauri/crates/docbuilder-pdf/fonts/`, ognuno con la sua licenza.

## Test con il PDF di esempio

I PDF usati come esempio non sono nel repository (`*.pdf` è in `.gitignore`). Per eseguire i test che li usano, copia il modulo in
`docbuilder-tauri/src-tauri/crates/docbuilder-pdf/tests/Modulo iscrizione concorso PNRR3 2025 - secondaria.pdf`.
Senza il file quei test risultano ignorati e gli altri passano.
