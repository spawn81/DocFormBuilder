# Analisi del documento di esempio

File: `src-tauri/crates/docbuilder-pdf/tests/Modulo iscrizione concorso PNRR3 2025 - secondaria.pdf`
Strumenti: `cargo run -p docbuilder-pdf --example inspect | inspect2 | runs | coverage -- <file> [pagina]`

## Struttura

| Voce | Valore |
|---|---|
| Versione PDF, pagine | 1.7, 32 |
| Cifrato | no |
| XFA | **no**: AcroForm puro, nessuna rimozione necessaria |
| `/NeedAppearances` | assente |
| `/DA` predefinito | `/Helv 0 Tf 0 g` (corpo automatico) |
| Widget | **1250** (per pagina: 23, 55, 26, 104, 180, 70, 19, …, 45 ×11, …, 9) |
| Altre annotazioni | 1 Highlight, 5 Link, 1 Popup (da preservare) |
| Tipi di campo | checkbox, radio, combo (134), testo, testo multilinea (208), 1 campo a caselle (comb) |
| Nomi duplicati | sì: i gruppi radio condividono il nome tra più widget. Il nome gerarchico usa il punto (`P15.Esami.Groupname3.universitá3`) |
| Operatori `Tr` | 0 (riempimento) e 2 (riempimento + contorno, falso grassetto) |

Il conteggio atteso per A2 è **1250 widget**.

## Testo

- Font: ArialNarrow (e Bold, Italic, BoldItalic), TimesNewRoman, MinionPro, LiberationSansNarrow. Tutti subset.
- Due famiglie di font: TrueType semplici (`TT0`…`TT4`, fino a 82 glifi) e Type0 Identity-H (`C2_0`…`C2_21`, da 1 a 28 glifi ciascuno). I `C2_n` sono piccoli subset creati da una modifica precedente del PDF.
- Ogni parola è un operatore `Tj` a sé, posizionato con `Td`. Il testo giustificato ha spazi tra parole di oltre 1,5 corpi.
- Tutti i font hanno `ToUnicode`.
- Una riga visiva mescola spesso più font (esempio: `TT1` + `C2_3` + `C2_4` in "Provinci|a autonoma").

## Copertura dei glifi (su 83 caratteri italiani comuni)

| Font | Glifi | Mancano |
|---|---|---|
| TT0, TT3, TT4 (normale) | 82 | `W X Y j é À È €` |
| TT1 (grassetto) | 65 | `H J K Q W X Y j k w x y é ì ò ù À È ; ' €` |
| C2_n | 1-28 | quasi tutto |

Conseguenza: il font sostitutivo non è un caso raro, serve quasi per ogni modifica che usa lettere o accenti assenti, specialmente nel grassetto.
