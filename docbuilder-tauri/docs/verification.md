# Verifica dei criteri di accettazione

Documento: `Modulo iscrizione concorso PNRR3 2025 - secondaria.pdf` (32 pagine).
Test automatici: `pnpm test` (frontend) e `pnpm test:rust` (motore PDF, 22 test).

| # | Criterio | Esito | Come è stato verificato |
|---|---|---|---|
| A1 | Apertura: 32 pagine, aspetto uguale all'originale | Verificato | pdf.js nell'app (screenshot in Chrome) e QuickLook di macOS sul PDF modificato. Non confrontato pixel per pixel con Acrobat. |
| A2 | 1250 widget e 7 annotazioni non-widget preservate | Verificato | `tests/acroform.rs`, `tests/export.rs::senza_modifiche_il_documento_resta_equivalente` |
| A3 | Riga modificata, resto invariato, testo vecchio assente | Verificato | `tests/textedit.rs::sostituisce_testo_rimuove_il_vecchio_e_non_tocca_il_resto` (estrae di nuovo il testo dal PDF salvato e confronta posizione e testo di tutte le altre righe) |
| A4 | Carattere assente dal font (`€`, `w`, `k`, `y`) | Verificato | `glifi_mancanti_usano_il_font_di_ripiego`; verifica visiva con QuickLook |
| A5 | Campo aggiunto in pagina 5, compilabile | Verificato | `export.rs::aggiunge_campi_di_ogni_tipo`; compilabilità in un lettore PDF confermata dall'utente |
| A6 | Codice fiscale: un carattere per casella | Verificato | `campo_a_caselle_scrive_un_carattere_per_casella` (16 operatori `Tj`) e QuickLook |
| A7 | Esporta e riapri: nessuna perdita di campi o valori | Verificato | Tutti i test di esportazione salvano, ricaricano e rileggono i campi; l'utente ha riaperto e ri-salvato il PDF mantenendo i campi modificabili |
| A8 | Il PDF esportato si riapre senza errori | Verificato | `lopdf` ricarica il file; pdf.js lo apre nell'app. `qpdf --check` non è stato eseguito (non installato). |
| A9 | Tag `v0.1.0`: release con `.exe`/`.msi` e `.dmg` | In corso | Workflow `release` avviato; vedi la pagina Releases del repository |

## Accessibilità (task 9.1)

Controllo automatico con axe-core (regole WCAG 2.0/2.1 A e AA e best practice) su tema chiaro e scuro,
con e senza campo selezionato e sulla scheda "Campi": nessuna violazione nell'applicazione.
Restano solo avvisi del badge di Nuxt DevTools, presente solo in sviluppo.
Lo scorrimento da tastiera ai campi passa dalla scheda "Campi" e dalle frecce (sposta il campo selezionato).

## Non verificato

- Aspetto e comportamento in Acrobat Reader, Anteprima, Chrome ed Edge su ogni pagina (confermato solo l'uso dei campi).
- Installer su un Windows pulito.
- Confronto dell'aspetto con Acrobat pixel per pixel.
