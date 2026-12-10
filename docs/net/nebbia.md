# net-audit: Nebbia 162.0-3

Il pacchetto 162.0-3 estratto (`nebbia-162.0-3-linux-x86_64.tar.xz`, `nb-tool net-audit --binary`), Linux x86_64, patch 0001–0703, 10 dicembre 2026. Modalità rigorosa: fallisce su host fuori da `net/allowlist.txt`. Esito: 14 host, tutti ammessi, nessuno di Google, nessuna connessione fuori dal proxy; gli stessi del 162.0-2. Al primo avvio si apre il setup ([onboarding.md](../onboarding.md)): non aggiunge host. Il mirror della lista anti-malware di uBlock (`malware-filter.gitlab.io` o `curbengh.github.io`) cambia da un avvio all'altro; entrambi sono ammessi.

| Host | Via | Scenarios | Ports | Count | Allowed by |
|---|---|---|---|---|---|
| aus5.mozilla.org | proxy | first-run | 443 | 1 | `aus5.mozilla.org`: Updates for OpenH264 (WebRTC video calls) and Gecko's system add-ons |
| cdn.jsdelivr.net | proxy | first-run | 443 | 1 | `cdn.jsdelivr.net`: uBlock Origin: filter lists (mirror) |
| ciscobinary.openh264.org | proxy | first-run | 443 | 1 | `ciscobinary.openh264.org`: OpenH264 download: Cisco's binary, needed for H.264 in WebRTC video calls |
| content-signature-2.cdn.mozilla.net | proxy | first-run | 443 | 1 | `content-signature-2.cdn.mozilla.net`: Certificate chain that verifies Remote Settings signatures |
| curbengh.github.io | proxy | first-run | 443 | 1 | `curbengh.github.io`: uBlock Origin: malicious URL blocklist (mirror, same author; assets.json lists both) |
| firefox-settings-attachments.cdn.mozilla.net | proxy | first-run | 443 | 5 | `firefox-settings-attachments.cdn.mozilla.net`: Remote Settings attachments (CRLite filters, intermediate certificates) |
| firefox.settings.services.mozilla.com | proxy | first-run | 443 | 1 | `firefox.settings.services.mozilla.com`: Remote Settings: certificate revocation, add-on blocklist, tracking protection lists |
| pgl.yoyo.org | proxy | first-run | 443 | 1 | `pgl.yoyo.org`: uBlock Origin: Peter Lowe's ad and tracking server list |
| publicsuffix.org | proxy | first-run | 443 | 1 | `publicsuffix.org`: uBlock Origin: Public Suffix List, to tell sites apart |
| push.services.mozilla.com | proxy | first-run, restart | 443 | 4 | `push.services.mozilla.com`: Web Push connection (dom.push.serverURL), for site notifications |
| services.addons.mozilla.org | proxy | first-run | 443 | 1 | `services.addons.mozilla.org`: AMO API: metadata of installed extensions (extensions.getAddons.*) |
| ublockorigin.github.io | proxy | first-run | 443 | 1 | `ublockorigin.github.io`: uBlock Origin: filter lists |
| ublockorigin.pages.dev | proxy | first-run, restart | 443 | 2 | `ublockorigin.pages.dev`: uBlock Origin: filter lists (mirror) |
| versioncheck-bg.addons.mozilla.org | proxy | first-run | 443 | 1 | `versioncheck-bg.addons.mozilla.org`: Update checks for installed extensions (security fixes included) |

## Fuori da net-audit: nebbia-updater

Nei pacchetti di release il browser esegue `nebbia-updater check` all'avvio e
ogni 12 ore ([updates.md](../updates.md)). È un processo separato, assente
da `dist/bin`, che non passa dal proxy di net-audit:

| Host | Quando | Perché |
|---|---|---|
| api.github.com | all'avvio e ogni 12 ore | ultima release (`releases/latest`) |
| github.com | solo aggiornando | download del pacchetto e della firma |
| release-assets.githubusercontent.com, objects.githubusercontent.com | solo aggiornando | dove GitHub reindirizza i download |

Si spegne con `nebbia.updates.enabled = false`.
