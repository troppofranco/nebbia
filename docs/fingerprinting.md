# Anti-fingerprinting

Fase 4. Nebbia usa le protezioni che Gecko ha già (FPP e RFP) e le rende
sceglibili dalle impostazioni: nessun codice C++ nuovo, nessuna
randomizzazione inventata. Verificato sul sorgente di Firefox 161.0.1.

## I tre livelli

Impostazioni → Privacy e sicurezza → **Fingerprinting protection**
(`patches/0107-settings-fingerprinting-levels.patch`).

| Livello | Preferenze | Cosa fa | Costo |
|---|---|---|---|
| **Standard** | `privacy.fingerprintingProtection` e `.pbmode` a true, accese dalla protezione antitracciamento Strict (`fpp,fppPrivate` in `browser.contentblocking.features.strict`) | Fingerprinting Protection (FPP): randomizza la lettura del canvas, limita i font visibili, nasconde alcune proprietà di schermo e hardware. Le eccezioni di compatibilità arrivano da Remote Settings (`privacy.fingerprintingProtection.remoteOverrides.enabled`) | quasi nessuno |
| **Strict** (predefinito) | in più `privacy.resistFingerprinting` | Resist Fingerprinting (RFP), quello del Tor Browser: fuso orario UTC (`Atlantic/Reykjavik`), schema colori chiaro, schermo uguale alla finestra, dimensioni delle nuove finestre arrotondate, timer meno precisi | ore sbagliate sui siti, niente tema scuro dei siti, qualche sito diverso |
| **Maximum** | in più `privacy.resistFingerprinting.letterboxing` e `webgl.disabled` | margini grigi attorno alla pagina, così la dimensione della finestra non identifica; niente WebGL | mappe, grafica 3D, alcuni giochi non funzionano |

Il livello non è salvato da nessuna parte: le impostazioni lo ricavano dalle
tre preferenze, quindi una modifica da about:config si vede anche lì. Una
combinazione diversa (per esempio RFP con WebGL acceso) appare come Strict.

Strict, il livello di mezzo, è il predefinito da Nebbia 162.0-2 (scelta del
progetto): RFP protegge molto più di FPP, e Maximum costa troppo (mappe,
grafica 3D). Il prezzo è quello scritto in tabella: i siti vedono l'ora UTC,
non vedono il tema scuro e qualcuno si comporta diversamente. Chi lo trova
scomodo torna a Standard con un clic. Da 162.0-3 il livello si sceglie
anche al primo avvio, nella quarta schermata del setup
([onboarding.md](onboarding.md)).

## WebRTC

Sempre attivi, a ogni livello (`prefs/nebbia.js`):

| Preferenza | Effetto |
|---|---|
| `media.peerconnection.ice.default_address_only` | i candidati ICE vengono solo dall'interfaccia della rotta predefinita: una pagina non vede gli indirizzi di altre interfacce (per esempio la rete fisica sotto una VPN) |
| `media.peerconnection.ice.proxy_only_if_behind_proxy` | con un proxy configurato, WebRTC passa solo dal proxy |

Gli indirizzi locali sono già nascosti dietro nomi mDNS
(`media.peerconnection.ice.obfuscate_host_addresses`, attivo in Firefox).
Le videochiamate funzionano; WebRTC non viene spento.

## Cosa non facciamo, e perché

- **User agent**: resta quello di Firefox (vedi [branding.md](branding.md)).
  Uno UA diverso renderebbe gli utenti Nebbia più riconoscibili, non meno.
- **Randomizzazioni proprie o estensioni anti-fingerprinting**: aggiungono
  segnali unici. FPP e RFP hanno il vantaggio di farci somigliare a tutti gli
  altri Firefox con la stessa impostazione.
- **RFP nelle sole finestre anonime** (`privacy.resistFingerprinting.pbmode`):
  Gecko lo supporta, ma tre livelli sono già abbastanza da capire. Resta
  disponibile da about:config.
- **Lingua inglese per i siti**: con RFP, Gecko chiede la prima volta se
  richiedere le pagine in inglese (`privacy.spoof_english`); la scelta resta
  all'utente.

## Verifica (9 dicembre 2026)

Su un profilo nuovo, con Marionette, scegliendo i livelli dalle impostazioni
e leggendo una pagina http locale:

| Livello | fuso orario (script della pagina) | tema scuro | schermo riportato | WebGL |
|---|---|---|---|---|
| Standard | Europe/Rome | sì | 2560×1440 (reale) | sì |
| Strict | Atlantic/Reykjavik (UTC) | no | 1266×1285 (= finestra) | sì |
| Maximum | Atlantic/Reykjavik (UTC) | no | 1200×1200 (letterbox) | no |

Tornando a Standard tutto torna come prima. FPP è attivo in finestre normali
e anonime con la protezione Strict.

Nota per chi verifica: gli script eseguiti da Marionette girano in una
sandbox che non eredita il fuso orario falsato della pagina; per leggerlo
serve uno script dentro la pagina (o un worker).

Non verificato: il comportamento WebRTC in una chiamata vera (le preferenze
sono lette da `PeerConnectionImpl`, non c'è una chiamata nel test).
