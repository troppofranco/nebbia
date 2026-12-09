# Piattaforme

| | Linux x86_64 | Windows x86_64 | macOS (Apple Silicon, Intel) |
|---|---|---|---|
| Build | `linux-dev`, `linux-release`: compilate e provate | non ancora | non ancora |
| Patch, preferenze, mod | sì | stesse (solo JS, CSS e pref di chrome, niente codice di piattaforma) | stesse |
| Icone | PNG `default*` | `firefox.ico`, `firefox64.ico`, `pbmode.ico`, `document.ico`, tile `VisualElements_*`: generate da `nb-tool apply` | `firefox.icns`, `document.icns`, `disk.icns`: generate |
| Pacchetto | `.tar.xz` + firma ([updates.md](updates.md)) | da fare | da fare |
| nebbia-updater | sì | compila, ma rifiuta di installare | compila, ma rifiuta di installare |
| `nb-tool net-audit` | sì | no (proxy solo Unix) | sì in teoria, non provato |

Questa macchina è Linux: nulla di Windows o macOS è stato compilato o
avviato. Quello che segue è il piano, con i fatti già verificati nel
sorgente di Firefox 161.0.1.

## Vista divisa

Nativa in Firefox 161 (`browser.tabs.splitView.enabled`, vero di default):
due schede affiancate dal menu contestuale della scheda, verificata con
l'interfaccia di Nebbia nella Fase 5 ([ui.md](ui.md)). Nessuna patch: è
codice di Mozilla mantenuto da Mozilla, e funziona con la pagina che
galleggia e con le schede verticali. Vale per tutte le piattaforme.

## Windows

Build:

- mozconfig `windows-release` da scrivere: `--target=x86_64-pc-windows-msvc`
  più le opzioni di `linux-release`; Mozilla compila Windows anche da Linux
  con clang-cl (`build/mozconfig.clang-cl`);
- serve un "winsysroot" con MSVC e Windows SDK: variabile `WINSYSROOT`
  oppure il toolchain `vs` scaricato da `--enable-bootstrap`
  (`build/moz.configure/windows-toolchain.configure`). Da verificare se il
  bootstrap funziona fuori dalla CI di Mozilla e quale licenza Microsoft
  accetta per noi;
- `mach package` produce uno ZIP (`moz_pkg_format` in
  `toolkit/moz.configure`).

Da fare:

- immagini dell'installer NSIS (`wizHeader.bmp`, `wizHeaderRTL.bmp`,
  `wizWatermark.bmp`) e di MSIX (`msix/Assets/*.png`): oggi sono quelle del
  branding `unofficial` di Firefox, un globo generico, senza marchi ma non di
  Nebbia. nb-tool le genererà come le icone (BMP a 24 bit);
- `nebbia-updater`: su Windows un eseguibile in uso non si sostituisce;
  serve trovare i processi (API Toolhelp, quindi FFI e `unsafe` con
  `// SAFETY:`, o un crate che la incapsuli) e scambiare le cartelle dopo
  la chiusura, come su Linux con `--wait-pid`;
- firma Authenticode: senza, SmartScreen avvisa a ogni download. Richiede un
  certificato a pagamento: **decisione del maintainer**;
- net-audit: il proxy usa API Unix.

## macOS

Build:

- `--target=aarch64-apple-darwin` (e `x86_64-apple-darwin` per Intel);
  Mozilla compila anche macOS da Linux (`build/macosx/cross-mozconfig.common`);
- serve l'SDK di macOS 26.5 o più recente: `--with-macos-sdk` o
  `MacOSX26.5.sdk` scaricato dal bootstrap
  (`build/moz.configure/toolchain.configure`); l'SDK è di Apple e la sua
  licenza ne limita l'uso a macchine Apple;
- `mach package` produce un DMG con `MOZ_AUTOMATION`, altrimenti un TAR.

Da fare:

- `Assets.car` (icona dell'app nei macOS recenti) è un catalogo compilato
  con `actool` di Xcode: si rigenera solo su un Mac. Oggi è quello di
  `unofficial` (globo generico); gli `.icns` sono già di Nebbia;
- firma e notarizzazione: senza, Gatekeeper blocca l'apertura e l'utente
  deve forzarla a mano. Richiede un account Apple Developer a pagamento:
  **decisione del maintainer**;
- `nebbia-updater`: sostituire il bundle `.app`, trovare i processi
  (`proc_pidpath`, FFI) e riavviare.

## Ordine proposto

1. Windows prima di macOS: si compila da Linux con strumenti scaricabili, e
   i passi dell'updater sono gli stessi di Linux;
2. un job per piattaforma in `release.yml`, ognuno col suo pacchetto e la
   sua firma minisign; `github.rs` sceglierà il pacchetto della piattaforma
   (oggi cerca solo `linux-x86_64`);
3. macOS quando c'è una decisione su firma e notarizzazione.
