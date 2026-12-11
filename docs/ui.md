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
| Colore d'accento (Fog, Lagoon, Pine, Dusk, Rose, Ember, Sand, Graphite) per anelli di focus, pulsanti, link | `nebbia.ui.accent` (predefinito "fog", dai colori del logo); `ui.css` imposta `--color-accent-primary` e simili | `about:setup` → Appearance, o about:config |
| Cornice "di nebbia": senza un tema, barra e barra laterale sono un velo pallido dell'accento invece del colore della barra del titolo GTK | `ui.css`, `:root:not([lwtheme])` | si spegne installando un tema |
| Schede verticali come in Zen: angoli morbidi, la scheda attiva sollevata come una carta, nessun bordo; le schede fissate sono tessere colorate (le "Essentials" di Zen) | `ui.css`, solo variabili di `tabs.css` dentro `#tabbrowser-tabs[orient="vertical"]` | — |
| Nuova scheda e pagina iniziale: quella di Firefox, con la barra di ricerca e la matita per personalizzarla, sulla nebbia di Nebbia. Storie, pubblicità, meteo e scorciatoie sono spenti; le scorciatoie si riaccendono dalla matita | `activity-stream.scss` (`patches/0205-new-tab-page.patch`); `browser.newtab.preload` false | Impostazioni → Home, o la matita |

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

Alto contrasto e colori forzati (`forced-colors`, `prefers-contrast`)
restano quelli di sistema: le regole dell'accento e della cornice stanno
dentro `@media not ((forced-colors) or (prefers-contrast))`. I token di
Firefox sono in `@layer`, quindi una regola normale di `ui.css` li batte senza
`!important`.

### La nuova scheda

Nebbia usa la nuova scheda di Firefox (Activity Stream), anche come pagina
iniziale, per la barra di ricerca e la matita (sfondi,
scorciatoie, widget). La barra cerca con il motore predefinito; quando si
scrive, il testo passa alla barra degli indirizzi, come in Firefox.

Lo sfondo è la nebbia del setup: tre gradienti morbidi, chiari o scuri,
sulla pagina stessa, quindi uno sfondo scelto dalla matita la copre. Un tema
che colora la nuova scheda tiene i suoi colori; con il contrasto elevato
resta il colore di sistema.

La pagina gira in un processo suo ("privilegedabout"). Firefox ne tiene
anche una copia nascosta già caricata per la scheda successiva
(`browser.newtab.preload`): in Nebbia è spenta, per la memoria.

Il pannello della matita non mostra la categoria di sfondi "Firefox"
(disegni della volpe di Firefox, che il branding avrebbe chiamato "Nebbia"):
`patches/0206-newtab-no-firefox-wallpapers.patch`. Gli sfondi vengono
dall'elenco incluso nel browser; l'immagine scelta si scarica da
`firefox-settings-attachments.cdn.mozilla.net`, già nell'elenco degli host
ammessi. Non c'è l'interruttore dei widget: nella 162 Firefox li offre solo
nei suoi mercati di prova, altrove apriva una lista vuota
(`widgets.system.enabled` false).

`blanktab.html`, la scelta "Blank page" in Impostazioni → Home, ha la stessa
nebbia con il logo, senza script.

## Cosa non c'è, e perché

- **Spazi di lavoro (workspaces)**: Firefox 162 non li ha; i gruppi di
  schede nativi coprono buona parte dell'uso. Rifarli vorrebbe dire molto JS
  di finestra (il codice di tabbrowser cambia a ogni versione) da mantenere a
  ogni aggiornamento, contro la regola delle patch minime.
- **Barra degli indirizzi dentro la barra laterale** (come Zen): sposterebbe
  `#nav-bar` dentro `#sidebar-main`, cioè riscrivere il layout della
  finestra. Stesso motivo.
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
