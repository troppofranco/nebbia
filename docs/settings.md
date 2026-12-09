# Impostazioni

Fase 3. Le scelte delle Fasi 2 e de-Google si possono cambiare dalle
impostazioni, e le impostazioni non mostrano funzioni che in Nebbia non ci
sono. Verificato sul sorgente di Firefox 161.0.1.

## Come sono fatte le impostazioni di Firefox 161

Il nuovo sistema delle impostazioni è attivo e bloccato
(`browser.settings-redesign.enabled`, `locked` in `firefox.js`). I pannelli
sono dichiarati in `CONFIG_PANES` (`browser/components/preferences/preferences.js`),
i gruppi con `SettingGroupManager.registerGroups` e le singole voci con
`Preferences.addSetting` nei moduli di `browser/components/preferences/config/`.
Le patch di Nebbia aggiungono gruppi e voci con lo stesso sistema: solo JS di
chrome e Fluent, nessun C++.

I testi di Nebbia stanno in `browser/locales/en-US/browser/preferences/nebbia.ftl`
(creato dalla patch 0104). La build è en-US; la traduzione italiana arriverà
con la localizzazione.

## Cosa cambia

| Dove | Cosa | Come |
|---|---|---|
| Privacy e sicurezza → **Automatic connections** | Interruttori per il rilevamento delle reti con login (captive portal), le notifiche push dei siti, l'account Mozilla e Sync. Ogni voce dice dove si collega | `patches/0104-settings-automatic-connections.patch` |
| Account e sync | Con l'account spento, il testo rimanda all'interruttore invece di dire solo "unavailable" | patch 0104 |
| Privacy e sicurezza → Connessione e sicurezza | Al posto delle caselle di Safe Browsing (che in Nebbia non farebbero nulla) un messaggio dice cosa protegge (le liste anti-malware di uBlock Origin) e cosa no (i download). La scheda di stato non conta più Safe Browsing spento come un problema | `patches/0105-settings-no-safe-browsing.patch` |
| about:support | Tolte le righe delle chiavi dei servizi di localizzazione e di Safe Browsing | `patches/0106-about-support-no-service-keys.patch` |
| DNS over HTTPS | Provider proposti: Quad9 (Svizzera), Mullvad (Svezia), DNS4EU senza filtri (UE), al posto di Cloudflare e NextDNS. Predefinito Quad9. Il DoH resta spento finché l'utente non lo attiva | `doh-rollout.provider-list`, `network.trr.default_provider_uri` in `prefs/nebbia.js` |
| Avvio | Nessuna richiesta "rendi Nebbia il browser predefinito"; la casella resta nelle impostazioni | `browser.shell.checkDefaultBrowser` in `prefs/nebbia.js` |

### Automatic connections

| Interruttore | Preferenze | Predefinito | Quando ha effetto |
|---|---|---|---|
| Detect Wi-Fi networks that need a login page | `network.captive-portal-service.enabled` e `network.connectivity-service.enabled` | spento | subito (`nsIOService` e il servizio di connettività osservano le preferenze) |
| Receive notifications from websites when they are closed | `dom.push.connection.enabled` | acceso | subito (`PushService` apre o chiude la connessione) |
| Enable Mozilla account and Sync | `identity.fxaccounts.enabled` | spento | al riavvio: chiede di riavviare, e se l'utente annulla torna com'era |

Con il servizio push spento la connessione a `push.services.mozilla.com`
non si apre più (verificabile con `nb-tool net-audit` su un profilo con
`dom.push.connection.enabled` a false).

### Provider DoH

Gli indirizzi sono stati provati con una vera query DNS (RFC 8484, risposta
`application/dns-message` senza errori) il 9 dicembre 2026:

| Provider | Indirizzo |
|---|---|
| Quad9 | `https://dns.quad9.net/dns-query` |
| Mullvad | `https://dns.mullvad.net/dns-query` |
| DNS4EU | `https://unfiltered.joindns4.eu/dns-query` |

La preferenza `doh-rollout.provider-list` ha la precedenza sull'elenco
scaricato da Remote Settings (`getProviderListFromPref` in
`toolkit/components/doh/DoHConfig.sys.mjs`).

## Verifica (9 dicembre 2026)

Su un profilo nuovo, pilotando Nebbia con Marionette:

- il gruppo "Automatic connections" compare con le tre voci; cliccando gli
  interruttori cambiano `network.captive-portal-service.enabled` insieme a
  `network.connectivity-service.enabled`, e `dom.push.connection.enabled`;
- in "Connessione e sicurezza" c'è il messaggio su Safe Browsing e nessuna
  casella; la scheda di stato non segnala problemi (con Marionette segnala
  password e popup perché Marionette cambia quelle preferenze per
  l'automazione: rimettendo i valori predefiniti gli avvisi spariscono);
- l'elenco DoH propone Quad9 (predefinito), Mullvad, DNS4EU e Custom;
- about:support non ha più le righe delle chiavi;
- la pagina Account mostra il nuovo testo.

Non verificato: l'interruttore dell'account con il riavvio vero e proprio
(il prompt di riavvio è il codice di Firefox, già usato da altre voci).

Durante la verifica sono emersi la mascotte e i loghi di Firefox e Mozilla
in molte pagine; ora li sostituisce `branding/assets.txt` (vedi
[branding.md](branding.md#immagini-di-firefox)).
