<p align="center"><img src="branding/logo.svg" width="128" alt="Logo di Nebbia"></p>

# Nebbia

Nebbia è un browser desktop open source basato su Firefox: estetica ispirata a Zen,
privacy ispirata a LibreWolf, niente telemetria né bloat.

> **Stato: Fase 9.** Fatti: branding ([docs/branding.md](docs/branding.md)),
> debloat, privacy e de-Google ([docs/privacy.md](docs/privacy.md)),
> impostazioni ([docs/settings.md](docs/settings.md)), anti-fingerprinting a
> tre livelli ([docs/fingerprinting.md](docs/fingerprinting.md)), interfaccia
> con schede verticali e pagina che galleggia ([docs/ui.md](docs/ui.md)),
> temi e mod ([docs/themes.md](docs/themes.md)), setup al primo avvio
> ([docs/onboarding.md](docs/onboarding.md)), aggiornamenti firmati e
> pipeline di release ([docs/updates.md](docs/updates.md)). Windows e macOS:
> icone pronte, build ancora da fare ([docs/platforms.md](docs/platforms.md)).
> Passaggio alle nuove versioni di Firefox: [docs/rebase.md](docs/rebase.md).
> Basato su Firefox 162.0. Release per Linux x86_64 (162.0-2), con un
> pacchetto per CachyOS e Arch: [docs/packaging.md](docs/packaging.md).

## Avvio rapido (Linux)

```sh
cargo build --release -p nb-tool
./target/release/nb-tool fetch   # Firefox sorgente in engine/, SHA-256 verificato
./target/release/nb-tool apply   # applica patches/
./target/release/nb-tool build   # mach build con mozconfigs/linux-dev
./target/release/nb-tool run
```

Requisiti e tempi: [docs/building.md](docs/building.md).

## Licenza

[MPL 2.0](LICENSE), come Firefox. "Firefox" è un marchio di Mozilla: questo
progetto non lo usa per il proprio nome né per le proprie icone. Il logo di
Nebbia ([branding/logo.svg](branding/logo.svg)) è un disegno originale.
