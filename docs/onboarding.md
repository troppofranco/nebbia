# Primo avvio

Al primo avvio di un profilo nuovo Nebbia apre `about:welcome` con un setup
in otto schermate. Ogni schermata si può saltare; tutto quello che chiede si
cambia anche dopo, dalle impostazioni. Verificato su Firefox 162.0 (pacchetto
162.0-3).

## Come funziona

- **Quando appare:** `startup.homepage_welcome_url` = `about:welcome` e
  `browser.aboutwelcome.enabled` = true in `prefs/nebbia.js`, come fa il
  branding ufficiale di Firefox. Firefox apre l'URL di benvenuto solo su un
  profilo nuovo. Al riavvio non riappare (verificato). Su un profilo che
  aggiorna da 162.0-2 non dovrebbe apparire, perché lì Firefox usa l'URL
  "novità" e non quello di benvenuto: letto nel sorgente, non provato.
- **Contenuto:** le schermate sono in
  `browser/components/nebbia/NebbiaWelcome.sys.mjs`;
  `AboutWelcomeDefaults.getDefaults()` restituisce quelle invece delle
  schermate di Firefox (`patches/0302-welcome-screens.patch`). I testi sono in
  `browser/locales/en-US/browser/nebbia-welcome.ftl`.
- **Azioni:** i pulsanti eseguono SpecialMessageActions. La patch
  `0301-welcome-actions.patch` aggiunge l'azione che cambia il motore di
  ricerca predefinito (`SearchService.setDefault`, motivo "user") e mette in
  lista le pref che il setup può scrivere. Le pref fuori lista, Firefox le
  rinomina in `messaging-system-action.*`.
- Nimbus e i rollout restano spenti: nessun server può cambiare le schermate.

## Le schermate

| # | Schermata | Scelte | Cosa cambia |
|---|---|---|---|
| 1 | Importa | Importa da un altro browser / Salta | Apre la procedura di importazione di Firefox come finestra sopra il setup. Chiusa quella, il setup prosegue. È tutta locale |
| 2 | Aspetto | Tema (chiaro, scuro, di sistema e i temi integrati); pagina fluttuante; modalità compatta | il tema scelto; `nebbia.ui.floating`, `nebbia.ui.compact` |
| 3 | Schede | Verticali (predefinito) / Orizzontali | `sidebar.revamp` e `sidebar.verticalTabs` |
| 4 | Privacy | Standard / Strict (predefinito) / Maximum | Standard: `privacy.resistFingerprinting` false (resta la protezione di base, FPP). Strict: RFP. Maximum: RFP, più `privacy.resistFingerprinting.letterboxing` e `webgl.disabled`. Vedi [fingerprinting.md](fingerprinting.md) |
| 5 | Ricerca | DuckDuckGo (predefinito), Startpage, Brave Search, Qwant, Ecosia, Mojeek | il motore predefinito, dopo Continua |
| 6 | Impostazioni comuni | Riapri le schede dell'ultima volta; suggerimenti di ricerca; barra dei segnalibri sempre visibile; HTTPS-Only (acceso); DNS over HTTPS con Quad9; browser predefinito | `browser.startup.page` 3; `browser.search.suggest.enabled`; `browser.toolbars.bookmarks.visibility` "always"; `dom.security.https_only_mode`; `network.trr.mode` 2; azione `SET_DEFAULT_BROWSER` |
| 7 | Estensioni consigliate | uBlock Origin (già inclusa), Dark Reader, Consent-O-Matic, SponsorBlock, LocalCDN, Multi-Account Containers | installazione da addons.mozilla.org |
| 8 | Password | Bitwarden, Proton Pass, KeePassXC-Browser, 1Password; poi "Usa il gestore di Nebbia" o "Uso un altro gestore" | installazione da addons.mozilla.org; `signon.rememberSignons` true o false |

Le estensioni si installano solo con un clic. Passano dalla richiesta dei
permessi di Firefox e dal controllo della firma, come da about:addons. Il
setup riconosce le estensioni già installate dall'ID e mostra "Added".

La modalità compatta funziona solo con le schede verticali. Scorre la sola
barra di navigazione: con le schede orizzontali la barra delle schede
resterebbe irraggiungibile, quindi `ui.css` la ignora ([ui.md](ui.md)).

## Motori di ricerca

`patches/0108-search-privacy-engines.patch` mette Startpage, Qwant ed Ecosia
in tutte le regioni: la configurazione di Mozilla li limita ad alcuni paesi.
Aggiunge inoltre due motori che quella configurazione non ha:

| Motore | Ricerca | Suggerimenti |
|---|---|---|
| Brave Search (`nebbia-brave`) | `https://search.brave.com/search?q=` | `https://search.brave.com/api/suggest?q=` |
| Mojeek (`nebbia-mojeek`) | `https://www.mojeek.com/search?q=` | nessuno |

Limiti noti:

- **Startpage** mostra risultati di Google, ottenuti da Startpage senza i
  dati dell'utente. Con l'obiettivo de-Google è un compromesso: Nebbia non
  contatta Google, ma i risultati vengono da lì. Anche **Ecosia** usa in
  parte indici di terzi.
- Startpage, Qwant ed Ecosia mantengono i codici partner della
  configurazione di Mozilla: nell'URL c'è un parametro che dice "da
  Firefox". Non identifica l'utente.
- Brave Search e Mojeek non hanno ancora un'icona.

## Rete

Il setup non aggiunge connessioni all'avvio: net-audit del pacchetto 162.0-3
dà gli stessi 14 host del 162.0-2 ([net/nebbia.md](net/nebbia.md)). Solo
aprendo le schermate 7 e 8 le icone delle estensioni arrivano da
`addons.mozilla.org` (`user-media/addon_icons`). Le installazioni passano
dallo stesso host, e solo dopo un clic.
