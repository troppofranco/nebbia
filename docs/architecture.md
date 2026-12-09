# Architettura

> Il browser si chiama **Nebbia** (nome scelto per ora, può cambiare). Crate,
> CLI, objdir e variabili CSS usano l'abbreviazione `nb`.

## Patch set sopra il sorgente upstream

Il repository **non** è un fork di mozilla-central. Contiene solo ciò che
cambia rispetto a una release stabile di Firefox:

```
upstream.json   release Firefox tracciata, URL e SHA-256 del tarball sorgente
branding/       logo, wordmark e file di branding (vedi branding.md)
prefs/          preferenze predefinite di Nebbia (vedi privacy.md)
addons.json     estensioni incluse: versione, URL e SHA-256 pinnati
net/            allowlist delle connessioni per net-audit
patches/        modifiche al sorgente, numerate e applicate in ordine
mozconfigs/     opzioni di build: common + una per piattaforma e profilo
keys/           chiave pubblica minisign delle release (vedi updates.md)
crates/         codice Rust (workspace Cargo unico)
.github/        CI: lint e test Rust, pipeline di release
docs/           questa documentazione
```

`engine/` (ignorato da git) è il sorgente di Firefox estratto. È esso stesso un
repository git:

```
upstream-161.0.1  ← tag: tarball Mozilla così com'è, verificato via SHA-256
  └ nb: branding  ← generato da branding/, prefs/ e addons.json
    └ 0001-….patch  ← un commit per patch, autore "nb-tool"
      └ 0002-….patch
```

Così `nb-tool apply` riparte sempre dal tag e riapplica tutto, e una patch che
non si applica viene indicata per nome con i file in conflitto. Lo stesso
schema regge il passaggio a una nuova versione ([rebase.md](rebase.md)).

## nb-tool

CLI in Rust (`crates/tool`). Comandi disponibili dalla Fase 0:

| Comando | Cosa fa |
|---|---|
| `fetch [--force]` | Scarica il tarball pinnato, verifica lo SHA-256, lo estrae in `engine/`, crea commit e tag di base. Riusa la copia in `.cache/` se l'hash coincide. |
| `apply [--reject]` | Scarica (o riusa dalla cache) le estensioni di `addons.json` verificandone lo SHA-256, riporta `engine/` al tag di base, installa branding, preferenze ed estensioni (un commit) e applica `patches/`. Si rifiuta se ci sono modifiche non salvate o commit non fatti da nb-tool. |
| `refresh <patch>` | Riscrive una patch dalle modifiche di `engine/` dopo un conflitto risolto a mano ([rebase.md](rebase.md)). |
| `rebase [--version V] [--check] [--apply]` | Passa a una nuova release di Firefox verificando `SHA256SUMS` firmato con la chiave fissata ([rebase.md](rebase.md)). |
| `reset [--discard-changes]` | Riporta `engine/` al sorgente originale (l'objdir resta). |
| `status` | Versione tracciata e patch applicate. |
| `build`, `run` | `mach build` / `mach run` con `MOZCONFIG=mozconfigs/<nome>`. |
| `mach -- <args>` | Qualsiasi comando mach con il nostro mozconfig. |
| `audit-branding` | Cerca "Firefox"/"Mozilla" nelle stringhe della build, con allowlist motivata ([branding.md](branding.md)). |
| `branding outline`, `branding preview` | Wordmark in tracciati; anteprima dei PNG. |
| `check-prefs` | Verifica che ogni preferenza di `prefs/nebbia.js` esista ancora nel sorgente ([privacy.md](privacy.md)). |
| `net-audit` | Avvia il browser headless dietro un proxy che registra gli host contattati e li confronta con `net/allowlist.txt` ([privacy.md](privacy.md)). |
| `package --release N` / `--tag vX-N` | `mach package` con `linux-release`, più `nebbia-release` e `nebbia-updater`, nel nome che l'updater cerca ([updates.md](updates.md)). Non firma. |

Scelte di sicurezza:

- download solo HTTPS, solo da `archive.mozilla.org` (sorgente e
  `SHA256SUMS` firmati), `addons.mozilla.org` (estensioni firmate) e
  `product-details.mozilla.org` (numero dell'ultima release, per `rebase`); i redirect sono seguiti
  a mano e ogni hop è ricontrollato contro l'allowlist;
- l'hash è calcolato durante il download e il file viene scartato se non
  coincide; un download troncato è un errore;
- estrazione con `tar::Entry::unpack_in` (rifiuta percorsi assoluti, `..` e
  scritture attraverso symlink) in una cartella di staging, poi rename atomico;
- git viene invocato con hook disattivati, nessuna firma, identità fissa e
  `GIT_CEILING_DIRECTORIES`, così non può mai agire sul repository padre.

TLS: `ureq` + `rustls` con il provider `aws-lc-rs` (scambio di chiavi
post-quantistico) e le root CA di `webpki-roots`. Niente OpenSSL.

## Politica Rust

Crate: `crates/tool` (nb-tool), `crates/net-audit` (proxy e analisi delle
connessioni, usato da nb-tool; per ora solo Unix) e `crates/updater`
(`nebbia-updater`, distribuito nel pacchetto: [updates.md](updates.md)).

Vedi il prompt di progetto: tutto il codice nuovo non-UI in Rust, workspace
unico, `unsafe` vietato (`unsafe_code = "deny"` nel workspace; i crate FFI con
Gecko lo abiliteranno localmente e clippy impone il commento `// SAFETY:`),
`cargo deny` per licenze e advisory.
