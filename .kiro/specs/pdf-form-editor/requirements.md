# Requisiti: DocBuilder, editor di moduli PDF

## Obiettivo

App desktop (Tauri, Windows e macOS) che apre un PDF con campi compilabili, ne conserva
impaginazione, font, stili e intestazioni, permette di modificare il testo esistente, di aggiungere
e modificare campi compilabili e di esportare un nuovo PDF con i campi ancora editabili.

Documento di riferimento: `mod. ISTANZA_CONCORSO_PNNR3` (32 pagine, 1250 widget AcroForm:
testo, checkbox, radio, menu a tendina, campo a caselle per il codice fiscale, nomi gerarchici
come `P15.Esami.Groupname3.universitá3`).

## Fuori ambito (versione 1)

- Firma digitale e validazione di firme.
- PDF scansionati (solo immagine): nessun OCR.
- PDF protetti da password o con permessi che vietano la modifica.
- Modifica di immagini e grafica vettoriale.
- Android, iOS, Linux (la struttura Tauri non li esclude, ma non sono testati).
- Moduli XFA dinamici: vengono convertiti ad AcroForm statico (vedi R-8).

## Requisiti

### R-1 Apertura e visualizzazione
1. L'utente apre un PDF da dialogo file o trascinandolo nella finestra.
2. Ogni pagina è mostrata con fedeltà visiva al PDF originale (font, interlinea, tabelle, bordi, colori).
3. Zoom (25%-400%, adatta a larghezza, adatta a pagina), scorrimento continuo, miniature delle pagine.
4. 32 pagine si aprono mostrando la prima pagina in meno di 2 s su un portatile di fascia media. Le altre pagine si renderizzano su richiesta.
5. Un file non valido, cifrato o danneggiato produce un messaggio che dice cosa non va. L'app non si chiude.

### R-2 Campi esistenti
1. Tutti i campi AcroForm presenti sono riconosciuti e mostrati: testo (anche multilinea), casella di controllo, pulsanti radio, menu a tendina, campo a caselle (comb).
2. Un pannello elenca i campi con nome, tipo, pagina, valore. Ricerca per nome.
3. Selezionando un campo nel pannello la vista scorre alla pagina e lo evidenzia, e viceversa.
4. Modalità "Compila": si inseriscono i valori direttamente sulla pagina.

### R-3 Modifica del testo esistente
1. Modalità "Testo": cliccando su una riga di testo si modifica quella riga sul posto.
2. La riga modificata conserva font, corpo, colore, posizione e allineamento.
3. Se il font incorporato non contiene i nuovi caratteri, l'app usa un font sostitutivo metricamente simile e avvisa con un'icona sulla riga. L'utente può confermare o annullare.
4. Il testo originale sostituito viene rimosso dal contenuto del PDF. Non resta nascosto sotto un rettangolo bianco.
5. Se il testo allargato esce dal margine o sovrappone altro contenuto, la riga viene segnalata. Nessun reflow automatico della pagina.
6. Non sono previste modifiche a più righe contemporaneamente in v1 (un paragrafo si modifica riga per riga).

### R-4 Aggiunta e modifica di campi
1. Strumenti per creare: testo, testo multilinea, casella di controllo, radio (con gruppo), menu a tendina, campo a caselle. Si disegnano trascinando un rettangolo sulla pagina.
2. Un campo selezionato si sposta e ridimensiona con maniglie e frecce da tastiera. Esiste lo scatto a griglia e la guida di allineamento con gli altri campi.
3. Pannello proprietà: nome (univoco, con validazione), valore predefinito, obbligatorio, sola lettura, font e corpo, allineamento, numero massimo di caratteri, elenco opzioni, bordo e sfondo, tooltip.
4. Duplica, elimina, copia/incolla anche tra pagine. Duplicare un blocco ripetuto (per esempio una riga "esame") rinomina i campi con un suffisso progressivo.
5. Rinominare un campo esistente mantiene il valore.

### R-5 Annulla e ripristina
Tutte le azioni dei requisiti R-2, R-3 e R-4 si annullano e ripristinano (Cmd/Ctrl+Z, Cmd/Ctrl+Shift+Z) senza limite fino alla chiusura del documento.

### R-6 Salvataggio ed esportazione
1. "Esporta PDF" scrive un nuovo file. Il file originale non viene mai modificato.
2. Nel PDF esportato i campi sono compilabili in Adobe Acrobat Reader, Anteprima di macOS, Chrome ed Edge, con aspetto corretto.
3. I valori inseriti dall'utente nell'app sono inclusi.
4. Le pagine non modificate sono identiche all'originale nel contenuto (nessuna rasterizzazione).
5. Il lavoro si può salvare come progetto (`.dbproj`: percorso o copia del PDF, elenco delle operazioni) e riaprire per continuare.
6. All'uscita con modifiche non salvate l'app chiede conferma.

### R-7 Qualità dell'interfaccia
1. Interfaccia sobria da strumento professionale: barra degli strumenti, miniature a sinistra, pagina al centro, pannello proprietà a destra.
2. Tema chiaro e scuro, segue il sistema.
3. Tutte le azioni principali hanno una scorciatoia da tastiera e sono raggiungibili da tastiera.
4. Contrasto conforme a WCAG AA. Stati di focus visibili.
5. Testi dell'interfaccia in italiano, con le stringhe separate dal codice per una futura traduzione.

### R-8 Moduli XFA
Se il PDF contiene `/XFA` (comune nei moduli creati con Adobe LiveCycle, come i nomi `Dropdown4000…` suggeriscono), l'app avvisa che il modulo è ibrido, rimuove `/XFA` all'esportazione e mantiene l'AcroForm statico. Senza la rimozione, Acrobat ignora le modifiche fatte ai campi.

### R-9 Build e distribuzione
1. Build locale macOS e Windows con `pnpm tauri build`.
2. GitHub Actions compila Windows (installer NSIS e MSI) e macOS (arm64 e x64) a ogni tag `v*` e pubblica una release in bozza.
3. Una CI su ogni push esegue lint, typecheck, test Rust e test frontend.
4. Nessuna rete richiesta per il funzionamento: i file non lasciano il computer.

## Criteri di accettazione con il documento di esempio

| # | Verifica | Atteso |
|---|---|---|
| A1 | Apri il PDF di esempio | 32 pagine, aspetto uguale all'originale in Acrobat |
| A2 | Elenco campi | 1250 widget, più 1 Highlight, 5 Link e 1 Popup preservati |
| A3 | Modifica "Istanza di partecipazione al concorso" in pagina 1 | Riga cambiata, resto invariato, testo vecchio assente da `pdftotext` |
| A4 | Modifica con carattere assente dal font (es. `€`) | Avviso e font sostitutivo |
| A5 | Aggiungi un campo testo in pagina 5 | Campo presente e compilabile in Acrobat |
| A6 | Compila il codice fiscale | Campo a 16 caselle, un carattere per casella |
| A7 | Esporta e riapri nell'app | Nessuna perdita di campi o valori |
| A8 | Il PDF esportato si ricarica senza errori con `lopdf` e con pdf.js | Nessun errore |
| A9 | Tag `v0.1.0` su GitHub | Release con `.exe`/`.msi` e `.dmg` |
