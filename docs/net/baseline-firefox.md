# net-audit: Firefox 161.0.1 ufficiale (riferimento)

Binario: `firefox-161.0.1.tar.xz` da archive.mozilla.org (SHA-512 verificato con `SHA512SUMS`), Linux x86_64, 9 dicembre 2026. Generato con `nb-tool net-audit --report-only`. "dns" = nome risolto dal browser stesso, cioè connessione fuori dal proxy (DoH, test di rete).

| Host | Via | Scenarios | Ports | Count |
|---|---|---|---|---|
| aus5.mozilla.org | proxy | first-run, restart | 443 | 2 |
| ciscobinary.openh264.org | proxy | first-run | 443 | 1 |
| cloudflare-dns.com | dns | first-run, restart |  | 4 |
| content-signature-2.cdn.mozilla.net | proxy | first-run | 443 | 1 |
| download-installer.cdn.mozilla.net | proxy | first-run | 443 | 1 |
| download.mozilla.org | proxy | first-run | 443 | 1 |
| edgedl.me.gvt1.com | proxy | first-run | 443 | 1 |
| example.org | dns | first-run, restart |  | 8 |
| firefox-portal-detection.com | proxy | first-run, restart | 80 | 12 |
| firefox-settings-attachments.cdn.mozilla.net | proxy | first-run | 443 | 3 |
| firefox.settings.services.mozilla.com | proxy | first-run, restart | 443 | 6 |
| ipv4only.arpa | dns | first-run, restart |  | 3 |
| location.services.mozilla.com | proxy | first-run | 443 | 1 |
| push.services.mozilla.com | proxy | first-run, restart | 443 | 4 |
| safebrowsing.googleapis.com | proxy | first-run | 443 | 1 |
| services.addons.mozilla.org | proxy | first-run | 443 | 1 |
| update.googleapis.com | proxy | first-run, restart | 443 | 2 |
| www.google.com | proxy | restart | 443 | 1 |
