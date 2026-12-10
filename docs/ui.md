# Interfaccia

Fase 5. L'aspetto "alla Zen" di Nebbia: schede verticali, pagina che
galleggia in una cornice unica, barra degli strumenti compatta. Tutto con
funzioni che Firefox 161 ha già, preferenze e un solo foglio di stile; nessun
codice C++ o JS nuovo nella finestra. Verificato sul sorgente di Firefox
161.0.1.

## Cosa c'è

| Cosa | Come | Dove si cambia |
|---|---|---|
| Schede verticali nella barra laterale | `sidebar.verticalTabs` a true (le schede verticali di Firefox) | Impostazioni → Tabs and browsing |
| Niente scheda promozionale "trascina qui per fissare" in cima alle schede | `sidebar.verticalTabs.dragToPinPromo.dismissed` | — |
| Pagina che galleggia: margine attorno, angoli arrotondati, ombra; barra degli strumenti e barra laterale sono un'unica cornice | `nebbia.ui.floating` (acceso) | Impostazioni → Appearance → Layout → Float the page |
| Barra degli strumenti compatta: nascosta finché il puntatore non tocca il bordo superiore, o Ctrl+L, o un menu della barra è aperto; quando appare scorre sopra la pagina senza spostarla. Solo con le schede verticali: con quelle orizzontali la barra delle schede resterebbe irraggiungibile | `nebbia.ui.compact` (spento) | Impostazioni → Appearance → Layout → Compact toolbar |
| Vista divisa (due schede affiancate) | nativa in Firefox 161, `browser.tabs.splitView.enabled` | menu contestuale della scheda |

Il foglio di stile è `browser/themes/shared/nebbia/ui.css`
(`patches/0201-ui-layout-stylesheet.patch`), caricato per ultimo da
`browser.xhtml`. Ogni parte sta dentro una media query `-moz-pref()`, quindi
le caselle delle impostazioni (`patches/0202-settings-layout.patch`) agiscono
subito, senza riavvio (verificato). Le regole di Firefox non vengono toccate:
`ui.css` le sovrascrive.

## Variabili per i temi

| Variabile | Predefinito | Cosa regola |
|---|---|---|
| `--nebbia-gap` | 8px | margine tra la pagina e la cornice |
| `--nebbia-radius` | 10px | raggio degli angoli della pagina e della barra compatta |
| `--nebbia-compact-strip` | 6px | altezza della striscia che fa apparire la barra compatta |
| `--nebbia-compact-duration` | 150ms | durata dell'animazione (nessuna con "riduci movimento") |

La Fase 6 (temi e mod) le usa.

## Cosa non c'è, e perché

- **Spazi di lavoro (workspaces)**: Firefox 161 non li ha; i gruppi di
  schede nativi coprono buona parte dell'uso. Rifarli vorrebbe dire molto JS
  di finestra da mantenere a ogni aggiornamento.
- **Barra laterale che sparisce in modalità compatta**: Firefox ha già
  "Expand sidebar on hover" (`sidebar.visibility`), che si combina con la
  barra compatta.
- **Anteprima dei link (Glance)**: l'anteprima di Firefox usa l'IA ed è
  spenta (Fase 2).

## Verifica (9 dicembre 2026)

Su un profilo nuovo con le sole impostazioni di Nebbia: schede verticali
attive, pagina con margine e angoli arrotondati, cornice di un solo colore
(`rgb(46, 46, 50)` misurato su barra e barra laterale). Spuntando "Compact
toolbar" dalle impostazioni la barra si riduce subito alla striscia di 6 px;
con Ctrl+L riappare sopra la pagina. Pilotato con Marionette, schermate con
`grim`.

Non verificato: temi chiari e temi di terze parti con la pagina che
galleggia; finestre a schermo intero del sistema (non DOM) su Wayland;
interazione con la barra laterale a destra (`sidebar.position_start`).
