# Primo avvio

Al primo avvio di un profilo nuovo Nebbia apre `about:setup`: una pagina sua,
nebbia animata e una scheda di vetro, otto passi più quello finale. Ogni passo
si può saltare, e "Skip setup" porta subito alla fine; tutto quello che chiede
si cambia anche dopo, dalle impostazioni. Il setup si riapre in qualsiasi
momento scrivendo `about:setup`.

## Come funziona

- **Quando appare:** `startup.homepage_welcome_url` = `about:setup` in
  `prefs/nebbia.js`, come fa il branding ufficiale di Firefox con
  `about:welcome`. Firefox apre l'URL di benvenuto solo su un profilo nuovo,
  non al riavvio. Su un profilo già esistente (anche dopo aver reinstallato
  Nebbia) non appare: si apre a mano con `about:setup`.
- **Onboarding di Firefox spento:** `browser.aboutwelcome.enabled` false.
- **Dove sta:** `patches/0301-setup.patch`.
  - `browser/components/nebbia/AboutSetup.sys.mjs` registra `about:setup`
    da JS, come devtools registra `about:debugging` (`components.conf`).
  - La pagina è `browser/components/nebbia/content/setup.html`, `.css`,
    `.mjs` (`chrome://browser/content/nebbia/`).
  - I testi sono in `browser/locales/en-US/browser/nebbia-setup.ftl`.
- **Perché una pagina sua:** prima Nebbia riusava le schermate di
  `about:welcome`. Il loro layout non si adattava, la scelta del colore
  scaricava un tema da addons.mozilla.org senza dirlo, e le azioni passavano
  da SpecialMessageActions, la cui lista di pref permesse andava allargata
  per tutti i chiamanti. Le patch `0301-welcome-actions` e
  `0302-welcome-screens` non ci sono più.
- **Sicurezza:** `about:setup` è una pagina di chrome nel processo
  principale, come `about:preferences`. I siti non possono aprirla (manca
  `URI_SAFE_FOR_UNTRUSTED_CONTENT`), e non compare in `about:about`. Ogni
  scelta è controllata contro un elenco fisso: motori solo integrati,
  colori solo gli otto della lista, estensioni solo per ID noto.
- **Rete:** la pagina non carica niente dalla rete. La CSP permette solo
  `chrome:`; i gestori di password hanno un'iniziale colorata al posto
  dell'icona da addons.mozilla.org. Un'estensione si scarica solo dopo un
  clic su "Add".
- Nimbus e i rollout restano spenti: nessun server può cambiare il setup.

## I passi

| # | Passo | Scelte | Cosa cambia |
|---|---|---|---|
| 1 | Benvenuto | Importa da un altro browser / Start fresh | Apre la procedura di importazione di Firefox come finestra sopra la pagina; chiusa quella, il setup prosegue. È tutta locale |
| 2 | Aspetto | Modalità di sistema, chiara o scura; colore d'accento (Fog, Lagoon, Pine, Dusk, Rose, Ember, Sand, Graphite); pagina fluttuante | `ui.systemUsesDarkTheme` (0 chiaro, 1 scuro, tolta = sistema); `nebbia.ui.accent`; `nebbia.ui.floating` |
| 3 | Schede | Verticali (predefinito) / Orizzontali; con le verticali: barra laterale sottile, barra degli strumenti nascosta | `sidebar.revamp`, `sidebar.verticalTabs`; `sidebar.visibility` "expand-on-hover" o "always-show"; `nebbia.ui.compact` |
| 4 | Privacy | Standard / Strict (predefinito) / Maximum | Standard: `privacy.resistFingerprinting` false (resta la protezione di base, FPP). Strict: RFP. Maximum: RFP, più `privacy.resistFingerprinting.letterboxing` e `webgl.disabled`. Vedi [fingerprinting.md](fingerprinting.md) |
| 5 | Ricerca | DuckDuckGo (predefinito), Startpage, Brave Search, Qwant, Ecosia, Mojeek; suggerimenti di ricerca | il motore predefinito (`SearchService.setDefault`, motivo "user"); `browser.search.suggest.enabled` |
| 6 | Impostazioni comuni | Riapri le schede dell'ultima volta; barra dei segnalibri sempre visibile; HTTPS-Only (acceso); DNS cifrato con Quad9; browser predefinito | `browser.startup.page` 3 o 1; `browser.toolbars.bookmarks.visibility` "always" o "never" (predefinito "never": niente barra nelle nuove schede); `dom.security.https_only_mode`; `network.trr.mode` 2 o 0; `ShellService.setAsDefault()` |
| 7 | Pubblicità | "No, block them" (predefinito) / "Yes, show ads" | uBlock Origin, incluso in Nebbia, resta acceso o viene disattivato (`addon.enable()` / `addon.disable()`), non rimosso. Se era stato rimosso, "No" lo reinstalla da addons.mozilla.org |
| 8 | Password | Nebbia (predefinito), Bitwarden, Proton Pass, KeePassXC-Browser, 1Password, nessuno | `signon.rememberSignons` true solo se si sceglie Nebbia; `nebbia.setup.passwords` ricorda la scelta. Per un'estensione c'è il suo pulsante "Add" |

Ogni scelta si applica subito: dietro la pagina si vedono tema, colore e
schede cambiare. Non c'è un "Salva" finale.

Con "Yes, show ads" si fermano anche le liste anti-malware di uBlock
Origin, e Nebbia non ha Safe Browsing ([privacy.md](privacy.md)): il passo
lo dice sotto la scelta. Resta il blocco dei tracker di Firefox. uBlock si
riaccende da Componenti aggiuntivi o rifacendo il setup.

Le estensioni si installano solo con un clic, con
`AddonManager.installAddonFromAOM`: passano dalla richiesta dei permessi di
Firefox e dal controllo della firma, come da about:addons. Il setup
riconosce le estensioni già installate dall'ID e mostra "Added"; si aggiorna
da solo quando un'installazione finisce.

La barra degli strumenti nascosta funziona solo con le schede verticali:
scorre la sola barra di navigazione, quindi con le schede orizzontali la
barra delle schede resterebbe irraggiungibile e `ui.css` la ignora
([ui.md](ui.md)). Per questo il setup la mostra solo con le verticali.

Tastiera: Tab e Invio su ogni controllo; Invio fuori da un pulsante va
avanti, Alt+← torna indietro. Con `prefers-reduced-motion` la nebbia e le
transizioni sono ferme.

## Motori di ricerca

`patches/0108-search-privacy-engines.patch` mette Startpage, Qwant ed Ecosia
in tutte le regioni: la configurazione di Mozilla li limita ad alcuni paesi.
Aggiunge inoltre due motori che quella configurazione non ha:

| Motore | Ricerca | Suggerimenti |
|---|---|---|
| Brave Search (`nebbia-brave`) | `https://search.brave.com/search?q=` | `https://search.brave.com/api/suggest?q=` |
| Mojeek (`nebbia-mojeek`) | `https://www.mojeek.com/search?q=` | nessuno |

Il setup mostra solo i motori integrati che esistono davvero nella
configurazione (`SearchService.getAppProvidedEngines()`): se uno manca, non compare.

Limiti noti:

- **Startpage** mostra risultati di Google, ottenuti da Startpage senza i
  dati dell'utente. Con l'obiettivo de-Google è un compromesso: Nebbia non
  contatta Google, ma i risultati vengono da lì. Il setup lo dice nella
  descrizione. Anche **Ecosia** usa in parte indici di terzi.
- Startpage, Qwant ed Ecosia mantengono i codici partner della
  configurazione di Mozilla: nell'URL c'è un parametro che dice "da
  Firefox". Non identifica l'utente.
