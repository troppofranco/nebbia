# Compilare

## Requisiti (Linux)

| Cosa | Note |
|---|---|
| Rust stable (rustup) | `rust-toolchain.toml` seleziona stable + clippy + rustfmt, anche dentro `engine/` |
| git, Python 3, curl/wget | `mach` porta il proprio virtualenv |
| `unzip` | richiesto da configure |
| Librerie di sistema GTK3 & co. | `gtk3 dbus-glib libpulse alsa-lib libxt` |
| clang, sysroot WASI, cbindgen, nasm, node, sccache | **scaricati da mach** in `~/.mozbuild` grazie a `--enable-bootstrap` nel mozconfig: sono le stesse versioni della CI di Mozilla |

La sysroot WASI serve alla sandbox RLBox delle librerie (`wasm-sandboxed-libraries`):
**non va disattivata**.

Spazio: circa 40 GB tra `.cache/` (tarball), `engine/` (sorgente + objdir) e
`~/.mozbuild`. RAM: 16 GB bastano per il profilo `linux-dev` (niente LTO né PGO;
le build release ottimizzate le fa la CI).

## Comandi

```sh
cargo build --release -p nb-tool
./target/release/nb-tool fetch
./target/release/nb-tool apply
./target/release/nb-tool build
./target/release/nb-tool run
```

## Build di release e pacchetto

```sh
cargo build --release -p nb-tool -p nebbia-updater
./target/release/nb-tool build --mozconfig linux-release
./target/release/nb-tool package --release 1
```

`linux-release` aggiunge `--enable-release` e LTO: più RAM e molto più tempo
di `linux-dev`. Il pacchetto finisce in `dist/` e va firmato a parte:
[updates.md](updates.md).

## Verifica del sorgente upstream

`upstream.json` fissa lo SHA-256 del tarball. `nb-tool fetch` rifiuta qualsiasi
file con hash diverso. A ogni cambio di versione `nb-tool rebase` ricava l'hash
e aggiunge una riga al registro qui sotto ([rebase.md](rebase.md)); fa
automaticamente quello che per la 161.0.1 è stato fatto a mano:

1. scaricare `SHA256SUMS`, `SHA256SUMS.asc` e `KEY` da
   `https://archive.mozilla.org/pub/firefox/releases/<versione>/`;
2. controllare che il fingerprint della chiave primaria sia
   `14F2 6682 D091 6CDD 81E3 7B6D 61B7 B526 D98F 0353` (Mozilla Software
   Releases), confrontandolo anche con una fonte indipendente
   (keys.openpgp.org);
3. verificare la firma in un keyring isolato:
   `GNUPGHOME=$(mktemp -d) gpg --import KEY && gpg --verify SHA256SUMS.asc SHA256SUMS`;
4. copiare in `upstream.json` la riga di `source/firefox-<versione>.source.tar.xz`.

Registro:

| Versione | Data | Firma | Sottochiave |
|---|---|---|---|
| 161.0.1 | 2026-12-07 | GOODSIG, primaria `14F2…0353` | `827E 6586 0867 9618 CD34 9F93 678E 455D 7676 7AA3` (2026-08-06 → 2028-08-05) |
| 162.0 | 2026-12-02 | GOODSIG, primaria `14F2…0353` | `827E 6586 0867 9618 CD34 9F93 678E 455D 7676 7AA3` |
