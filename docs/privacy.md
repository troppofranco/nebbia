# Privacy: debloat, preferenze, connessioni

Fase 2. Tutto è stato verificato sul sorgente di Firefox 161.0.1; i file e le
funzioni citati sono quelli del sorgente.

## Principi

- **Niente Google**: nessun servizio, chiave, endpoint o predefinito di
  Google. Quando togliere un servizio di Google costa sicurezza o
  compatibilità, il costo è scritto qui (Safe Browsing, Widevine). Restano
  le librerie open source scritte da Google che fanno parte di Gecko
  (libwebrtc, Skia, ANGLE…): sono codice del motore, non servizi, e non si
  collegano a Google.
- **Niente privacy theater**: si spegne ciò che manda dati senza che l'utente
  l'abbia chiesto; si tiene ciò che protegge l'utente (aggiornamenti di
  sicurezza, revoca dei certificati, blocklist delle estensioni), spiegando
  dove si collega.
- **Valori predefiniti, non blocchi**: le preferenze sono default, ognuna si
  può cambiare da about:config. Nessuna policy aziendale, quindi nessun
  banner "gestito dalla tua organizzazione".
- **Ogni connessione ha un motivo scritto** in `net/allowlist.txt`, e
  `nb-tool net-audit` fallisce se ne compare una nuova.

## Cosa è spento e come

| Cosa | Come | Dove |
|---|---|---|
| Telemetria Glean | non inviata già in compilazione: le build non `MOZILLA_OFFICIAL` hanno `glean_disable_upload` | `toolkit/library/rust/gkrust-features.mozbuild` |
| Telemetria e data reporting (interfaccia compresa) | preferenze `datareporting.*`, `toolkit.telemetry.*` | `prefs/nebbia.js` |
| `toolkit.telemetry.enabled` (registrazione "estesa") | non è una pref normale: libpref la fissa in C++ a true per le build non `MOZILLA_OFFICIAL` del canale "default", come Nebbia, e la blocca; lo stesso canale contava come "prerelease". Ora resta false: si registra solo il minimo, che comunque non parte | `patches/0109-telemetry-no-extended-recording.patch` |
| pingsender (programma che invia i ping alla chiusura) | non compilato né incluso nel pacchetto | `patches/0110-no-pingsender.patch` |
| Telemetria della nuova scheda, delle pagine dei risultati di ricerca, del tracciamento via email; ping "user characteristics"; invio dei rapporti delle schede andate in crash | preferenze (`…feeds.telemetry`, `…telemetry.privatePing.enabled`, `browser.search.serpEventTelemetryCategorization.enabled`, `privacy.trackingprotection.emailtracking.data_collection.enabled`, `toolkit.telemetry.user_characteristics_ping.opt-out`, `browser.tabs.crashReporting.sendReport`) | `prefs/nebbia.js` |
| Studi, Normandy, Nimbus | `app.normandy.enabled`, `app.shield.optoutstudies.enabled`, `nimbus.rollouts.enabled` | `prefs/nebbia.js` |
| Crash reporter | `--disable-crashreporter`: invierebbe a `crash-reports.mozilla.com` | `mozconfigs/common` |
| Updater di Mozilla | `--disable-updater`: interroga `aus5.mozilla.org`, che non conosce Nebbia. Sostituito da `nebbia-updater` ([updates.md](updates.md)) | `mozconfigs/common` |
| Onboarding di Firefox, CFR, UITour, promo (VPN, Relay, pin), "Altro da Mozilla" | preferenze (`browser.aboutwelcome.enabled` false); il primo avvio apre il setup di Nebbia, `about:setup`, che non carica niente dalla rete ([onboarding.md](onboarding.md)) | `prefs/nebbia.js`, `patches/0301-setup.patch` |
| Contenuti sponsorizzati, storie e meteo in nuova scheda | preferenze di ActivityStream; il meteo della nuova scheda di Firefox 162 ("Nova") ha un interruttore suo, `widgets.weather.enabled` | `prefs/nebbia.js` |
| Consigli di estensioni in about:addons | `browser.discovery.enabled`, `extensions.getAddons.showPane`, … | `prefs/nebbia.js` |
| Suggerimenti di ricerca, ricerche di tendenza | preferenze | `prefs/nebbia.js` |
| Google tra i motori di ricerca integrati; predefinito DuckDuckGo | filtro sulla configurazione della ricerca (JS di chrome); l'utente può aggiungere Google a mano | `patches/0103-search-no-google.patch` |
| Motori di ricerca per la privacy in ogni regione: Startpage, Qwant, Ecosia, più Brave Search e Mojeek | stessa configurazione, JS di chrome. Startpage mostra risultati di Google senza i dati dell'utente ([onboarding.md](onboarding.md#motori-di-ricerca)) | `patches/0108-search-privacy-engines.patch` |
| Rilevamento del paese via rete | `browser.region.network.url` vuoto (`Region.sys.mjs` salta la richiesta) | `prefs/nebbia.js` |
| Prefetch e connessioni speculative | preferenze | `prefs/nebbia.js` |
| Captive portal e test di connettività | preferenze; interruttore in Privacy e sicurezza → Automatic connections | `prefs/nebbia.js`, `patches/0104-…` |
| Rollout automatico di DoH | `doh-rollout.disable-heuristics`; resta il DNS di sistema. Se l'utente attiva DoH, i provider proposti sono Quad9, Mullvad e DNS4EU (`docs/settings.md`) | `prefs/nebbia.js` |
| Account Mozilla / Sync | `identity.fxaccounts.enabled`; interruttore in Privacy e sicurezza → Automatic connections | `prefs/nebbia.js`, `patches/0104-…` |
| Funzioni AI (chatbot, anteprime, gruppi intelligenti) | `browser.ml.*`; le traduzioni locali non usano quel motore e restano | `prefs/nebbia.js` |
| Safe Browsing (servizio di Google) | `browser.safebrowsing.{malware,phishing,downloads,downloads.remote}.enabled` | `prefs/nebbia.js` |
| Ricerca di immagini con Google Lens | `browser.search.visualSearch.featureGate` | `prefs/nebbia.js` |
| Geolocalizzazione via Google | `geo.provider.network.url` vuoto; su Linux risponde GeoClue | `prefs/nebbia.js` |
| Scorciatoie della nuova scheda | la riga è spenta (`browser.newtabpage.activity-stream.feeds.topsites` false, si riaccende dalla matita della nuova scheda); in più nessuna scorciatoia predefinita (YouTube e altre): `browser.topsites.useRemoteSetting` false e `default.sites` vuoto | `prefs/nebbia.js` |
| Segnalibri predefiniti di Mozilla | elenco vuoto | `patches/0101-no-default-bookmarks.patch` |

Cosa è acceso in più rispetto a Firefox:

- **HTTPS-Only** (`dom.security.https_only_mode`);
- **protezione antitracciamento "Rigorosa"**: Firefox ignora un valore
  predefinito per `browser.contentblocking.category`, quindi
  `patches/0102-etp-default-category.patch` (solo JS di chrome) lo applica al
  primo avvio, come farebbe la pagina delle impostazioni. L'utente può
  tornare a Standard. La preferenza è `sticky_pref`: libpref scarta un valore
  utente uguale al predefinito (`Pref::SetUserValue` in
  `modules/libpref/Preferences.cpp`), e il codice della categoria agisce solo
  su un valore utente; senza `sticky`, scegliere "Rigorosa" non farebbe
  nulla.

Cosa resta come in Firefox, di proposito: OpenH264 (serve alle
videochiamate; scaricato al primo avvio da `ciscobinary.openh264.org`),
Widevine (installato solo se l'utente attiva i contenuti DRM, spenti di
default su Linux), il servizio push (serve alle notifiche dei siti; la
connessione si apre all'avvio anche senza iscrizioni).

Da sapere, verificato con `nb-tool net-audit`:

- **Widevine**: in Firefox, anche con il DRM spento, il controllo dei
  plugin multimediali chiede a Google la versione corrente
  (`update.googleapis.com`, poi una richiesta di 1 byte a
  `edgedl.me.gvt1.com`), perché
  `GMPInstallManager.adjustForChromiumUpdateService` gira prima del filtro
  che scarta i plugin nascosti. Nebbia imposta
  `media.gmp-widevinecdm.allow-chromium-update` a false: nessuna richiesta a
  Google finché l'utente non attiva il DRM, e allora la versione viene
  dall'elenco di Mozilla (`aus5.mozilla.org`).
- **Safe Browsing è spento, e Nebbia è meno protetta di Firefox su questo
  punto.** È un servizio di Google: le liste vengono da
  `safebrowsing.googleapis.com` e serve una chiave API di Google (senza,
  `SafeBrowsing.sys.mjs` svuota gli URL di aggiornamento). Al suo posto
  restano le liste anti-malware di uBlock Origin (per esempio
  `malware-filter.gitlab.io`), che bloccano gli indirizzi noti; mancano la
  pagina rossa di avviso e il controllo dei file scaricati. Chi nel setup
  sceglie di vedere le pubblicità disattiva uBlock Origin, e con lui queste
  liste: il setup lo dice ([onboarding.md](onboarding.md)). Le liste di
  tracciamento di Mozilla non dipendono da Safe Browsing e restano attive.

## Il file delle preferenze

`prefs/nebbia.js` è un file di preferenze predefinite: non esegue codice.
`nb-tool apply` lo installa come `defaults/preferences/000-nebbia.js`.
Il nome conta: libpref legge i file in ordine alfabetico inverso e vince
l'ultimo letto (`pref_LoadPrefsInDir` in `modules/libpref/Preferences.cpp`),
quindi deve venire prima di `firefox.js`.

`nb-tool check-prefs` controlla che ogni nome esista ancora nel sorgente
(`firefox.js`, `all.js`, `StaticPrefList.yaml`, oppure il file indicato dal
commento `defined-in:`): una preferenza rinominata da Mozilla verrebbe
ignorata in silenzio, e un aggiornamento di versione potrebbe riaccendere
qualcosa senza che nessuno se ne accorga.

## Estensioni incluse

`addons.json` fissa versione, URL e SHA-256 di ogni estensione inclusa. Per
ora solo **uBlock Origin**. `nb-tool apply` scarica l'XPI firmato da
addons.mozilla.org (solo da lì), ne verifica l'hash e lo mette in
`dist/bin/distribution/extensions/`. Gecko lo installa nei profili nuovi
(`XPIProvider.installDistributionAddons`):

- la firma di Mozilla viene verificata comunque: un XPI non firmato è
  rifiutato (`XPIInstall.installDistributionAddon`);
- l'utente può disinstallarla, e non viene reinstallata nemmeno dopo un
  aggiornamento;
- si aggiorna da AMO come qualsiasi estensione.

uBlock Origin è GPL-3.0: è un programma separato distribuito insieme a
Nebbia, e il suo sorgente corrispondente è al link `source` di
`addons.json`, che va citato nelle note di rilascio.

Il manifest di pacchettizzazione include `distribution/*` solo nelle build
di Mozilla (`BUILT_BY_MOZILLA` in `browser/installer/package-manifest.in`):
`patches/0702-package-distribution.patch` aggiunge
`distribution/extensions/`, altrimenti i pacchetti di release non avrebbero
uBlock Origin.

## net-audit

```sh
nb-tool net-audit                      # nebbia, 2 × 120 s, fallisce su host non ammessi
nb-tool net-audit --report-only --out docs/net/baseline-firefox.md \
  --binary engine/obj-nb-linux-dev/dist/bin/firefox
nb-tool net-audit --offline            # niente esce dalla macchina
```

Come funziona (`crates/net-audit`):

1. avvia un proxy HTTP su `127.0.0.1` che registra l'host di ogni `CONNECT`
   e di ogni URL `http://`, e inoltra la connessione (o la rifiuta con
   `--offline`). Il TLS non viene aperto: si vedono solo i nomi;
2. crea un profilo temporaneo con un `user.js` che manda tutto al proxy e
   vieta il ripiego sulla connessione diretta
   (`network.proxy.failover_direct = false`); nient'altro cambia, quindi si
   misurano i default della build;
3. avvia il browser `--headless` con `MOZ_LOG=nsHostResolver:5`: con un
   proxy HTTP Gecko non risolve da sé i nomi delle richieste proxate, quindi
   un nome nel log del resolver indica una connessione che ha aggirato il
   proxy;
4. due scenari: primo avvio su profilo nuovo, poi riavvio; ciascuno resta
   inattivo per il tempo indicato, poi riceve SIGTERM;
5. confronta gli host con `net/allowlist.txt` e stampa una tabella.

### Confronto con Firefox 161.0.1 (9 dicembre 2026, 2 × 120 s)

Rapporti completi in `docs/net/baseline-firefox.md` e `docs/net/nebbia.md`.

| | Host |
|---|---|
| Solo Firefox | `update.googleapis.com` ed `edgedl.me.gvt1.com` (Widevine, vedi sopra), `firefox-portal-detection.com` (captive portal), `location.services.mozilla.com` (paese), `cloudflare-dns.com`, `example.org`, `ipv4only.arpa` (DoH e test di rete, risolti fuori dal proxy), `download.mozilla.org`, `download-installer.cdn.mozilla.net`, `www.google.com`, `safebrowsing.googleapis.com` (Safe Browsing) |
| Entrambi | Remote Settings (3 host), `aus5.mozilla.org`, `ciscobinary.openh264.org`, `push.services.mozilla.com`, `services.addons.mozilla.org` |
| Solo Nebbia | i 6 host delle liste di uBlock Origin, `versioncheck-bg.addons.mozilla.org` (aggiornamenti di uBlock) |

Nebbia non ha connessioni fuori dal proxy e nessuna verso Google.

Limiti: vede solo ciò che succede in quei minuti (i timer giornalieri no);
il traffico UDP diverso dal DNS (WebRTC, HTTP/3) non passa dal proxy, ma
richiede una risoluzione del nome che il log mostra. Gira sul pacchetto
estratto prima di ogni pubblicazione: in locale, finché le release si
compilano sulla macchina del maintainer, o in `.github/workflows/release.yml`.
Non vede `nebbia-updater`, che è un processo a parte: i suoi host sono in
[net/nebbia.md](net/nebbia.md).
