# Passare a una nuova versione di Firefox

Nebbia segue le release stabili di Firefox entro pochi giorni. Ogni giorno
`.github/workflows/upstream.yml` esegue `nb-tool rebase --check` e, se c'è una
release più recente di `upstream.json`, apre una issue ("Firefox X is out").
Il passaggio lo fa un maintainer:

```sh
nb-tool rebase                       # o --version 162.0
nb-tool fetch --force                # cancella engine/, objdir compresa
nb-tool apply                        # se una patch non si applica: vedi sotto
nb-tool check-prefs
nb-tool build && nb-tool audit-branding && nb-tool net-audit
```

`nb-tool rebase --apply` fa i primi tre passi e i controlli di preferenze e
immagini in una volta.

## Cosa fa `rebase`

1. sceglie la versione: `--version`, oppure `LATEST_FIREFOX_VERSION` di
   `https://product-details.mozilla.org/1.0/firefox_versions.json`; rifiuta
   beta, ESR e versioni più vecchie;
2. scarica `SHA256SUMS`, `SHA256SUMS.asc` e `KEY` da
   `archive.mozilla.org/pub/firefox/releases/<versione>/`;
3. verifica la firma con `gpg` in una home temporanea (nessun portachiavi
   dell'utente coinvolto): una sola firma buona, nessuna scaduta o revocata, e
   la chiave primaria deve essere quella fissata in `upstream.json`
   (`release_key_fingerprint`, Mozilla Software Releases). Il `KEY` arriva
   dallo stesso server: a renderlo fidato è il fingerprint fissato, non il
   download;
4. prende da `SHA256SUMS` lo SHA-256 di `source/firefox-<versione>.source.tar.xz`
   e riscrive `upstream.json`;
5. aggiunge una riga al registro in [building.md](building.md).

Con la versione attuale (per esempio `--version 162.0`) non cambia nulla: riverifica
che l'hash fissato coincida con quello firmato.

Se Mozilla cambia la chiave di firma delle release, `rebase` si ferma: il
nuovo fingerprint va controllato a mano (keys.openpgp.org, l'annuncio di
Mozilla) e scritto in `upstream.json` con un commit a parte.

## Quando una patch non si applica

`nb-tool apply` si ferma alla prima patch che non si applica e lascia
`engine/` con quelle prima. Allora:

```sh
nb-tool reset --discard-changes
nb-tool apply --reject               # applica i pezzi che vanno, *.rej per gli altri
# portare a mano il contenuto dei .rej in engine/, poi cancellarli
nb-tool refresh 0201-ui-layout-stylesheet.patch
nb-tool reset --discard-changes && nb-tool apply
```

`refresh` riscrive la patch dalle modifiche non salvate di `engine/`,
tenendone l'intestazione; vuole `engine/` esattamente alla patch precedente
e nessun file `.rej` o `.orig` in giro. Se la modifica non serve più
(Firefox ora fa la stessa cosa) la patch si cancella, e si aggiorna la doc
che la cita.

## Controlli dopo il passaggio

- `check-prefs`: ogni preferenza di `prefs/nebbia.js` esiste ancora;
- `audit-branding`: stringhe con "Firefox"/"Mozilla" nella build e immagini
  nuove o cambiate (`branding/assets.txt`, `reviewed-images.txt`);
- `net-audit`: nessun host nuovo fuori da `net/allowlist.txt`;
- le prove a mano elencate nelle doc delle singole fasi (impostazioni,
  livelli anti-fingerprinting, interfaccia, mod);
- i commenti "Checked against Firefox X" in `mozconfigs/` e il numero di
  versione nelle doc.

Poi si fa il tag `v<versione>-1` e parte la release
([updates.md](updates.md)).
