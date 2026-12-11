# Pacchetti

## CachyOS e Arch Linux

Ogni release porta `nebbia-bin-<versione>-<n>-x86_64.pkg.tar.zst`, fatto con
`packaging/arch/PKGBUILD` dal tarball della stessa release:

```sh
curl -fLo ~/Downloads/nebbia-bin-162.0-5-x86_64.pkg.tar.zst --create-dirs https://github.com/troppofranco/nebbia/releases/download/v162.0-5/nebbia-bin-162.0-5-x86_64.pkg.tar.zst && sudo pacman -U ~/Downloads/nebbia-bin-162.0-5-x86_64.pkg.tar.zst
```

Prima si scarica, poi si installa il file locale. `sudo pacman -U <URL>` non
basta: con la configurazione di Arch e CachyOS (`SigLevel = Required`,
`RemoteFileSigLevel` non impostato) pacman vuole una firma GPG
(`<pacchetto>.sig`) per i pacchetti presi dalla rete, e le release non ce
l'hanno; per i file locali vale `LocalFileSigLevel = Optional`. Anche il
comando della release deve quindi scaricare prima: un `pacman -U` con il solo
nome del file funziona solo dalla cartella in cui il file si trova.

- installa in `/opt/nebbia`, con `/usr/bin/nebbia`, la voce di menu
  (`nebbia.desktop`, con "New Window" e "New Private Window") e le icone in
  `hicolor`;
- la cartella è di root: gli aggiornamenti passano da pacman. Dalla
  162.0-5 "Install" nel popup di aggiornamento scarica il pacchetto nuovo
  dalla release, ne verifica la firma minisign e lo installa con
  `pkexec pacman -U`: il sistema chiede la password, poi Nebbia riparte
  ([updates.md](updates.md)). Il PKGBUILD mette `/opt/nebbia/nebbia-package`
  (`arch`) perché l'updater sappia che deve passare da pacman;
- per la finestra della password serve un agente polkit nella sessione.
  KDE, GNOME, Xfce e Cinnamon lo avviano da soli; su Hyprland (e altri
  window manager) va installato e avviato una volta:

  ```sh
  sudo pacman -S hyprpolkitagent
  systemctl --user enable --now hyprpolkitagent.service
  ```

  Senza agente "Install" non installa nulla e il popup lo spiega al
  riavvio: si aggiorna allora con il comando `curl … && sudo pacman -U …`
  della release;
- i binari di Mozilla non vengono strippati (`!strip`, `!debug`);
- dipendenze: `gtk3`, `libxt`, `dbus-glib`, `alsa-lib`, `libpulse` (l'audio,
  anche con PipeWire), `hicolor-icon-theme`.

Il PKGBUILD è uno script bash: è l'unica eccezione alla regola "niente
tooling shell nel repository", perché è il formato che pacman richiede.

Per rifarlo da un tarball locale (fuori dal repository):

```sh
mkdir /tmp/nebbia-pkg && cp packaging/arch/* dist/nebbia-162.0-5-linux-x86_64.tar.xz /tmp/nebbia-pkg/
cd /tmp/nebbia-pkg && makepkg -f
```

`makepkg` usa il file locale se ha lo stesso nome dell'URL di `source`, e ne
verifica lo SHA-256 scritto nel PKGBUILD.

## Le release dalla 162.0-1 alla 162.0-5

**162.0-1 non va usata.** Il pacchetto non conteneva `prefs/nebbia.js`:
`mach package` copia solo i file elencati in
`browser/installer/package-manifest.in`, e le preferenze di Nebbia non c'erano.
La build di sviluppo le aveva (sono in `dist/bin`), quindi i controlli
fatti lì passavano; il pacchetto invece partiva con i valori di Firefox:
Safe Browsing e geolocalizzazione di rete (servizi Google), scorciatoie
sponsorizzate, meteo, schede orizzontali. `net-audit --report-only` sul
pacchetto 162.0-1 conta 12 host fuori dall'elenco ammesso, tra cui
`update.googleapis.com` e `edgedl.me.gvt1.com` (download del modulo Widevine
da Google), `ads.mozilla.org`, `cloudflare-dns.com` (DoH attivato da Firefox)
e `location.services.mozilla.com`. La 162.0-2 corregge con
`patches/0703-package-prefs.patch`, e da allora `net-audit` e le prove
nell'interfaccia si fanno sul pacchetto estratto (`--binary`), non su
`dist/bin`.

Tutte sono state fatte a mano, non dal workflow:

- build con `mozconfigs/linux-dev` (ottimizzata, `--enable-optimize`, senza
  simboli di debug) invece di `linux-release`: il link con LTO di libxul
  chiede più memoria dei 15 GB della macchina che l'ha compilata, e il
  runner standard di GitHub non basta (vedi `NEBBIA_RELEASE_RUNNER` in
  `.github/workflows/release.yml`). Niente LTO né PGO: un po' più lenta di
  Firefox ufficiale, stesse funzioni;
- **firma:** 162.0-1 e 162.0-2 non sono firmate. La chiave della release
  (`keys/nebbia-release.pub`, Ed25519) è stata generata dopo la 162.0-3, e la
  firma della 162.0-3 (`.minisig`) è stata aggiunta alla release in un
  secondo momento. Da allora il controllo degli aggiornamenti delle versioni
  installate trova la release e mostra la notifica. Gli updater della
  162.0-1, 162.0-2 e 162.0-3 hanno però dentro il segnaposto al posto della
  chiave, quindi rifiutano l'installazione automatica: chi usa il tarball
  aggiorna a mano un'ultima volta. La 162.0-4 è la prima con la chiave vera
  nell'updater (controllato sul binario del pacchetto), e il suo tarball è
  firmato prima della pubblicazione da `.github/workflows/sign.yml`
  ([updates.md](updates.md));
- integrità: `SHA256SUMS` nella release, e lo SHA-256 del tarball scritto
  nel PKGBUILD.

## Tarball

`nebbia-<versione>-linux-x86_64.tar.xz`: si estrae dove si vuole (per esempio
`~/.local/opt`) e si avvia `nebbia/nebbia`. In una cartella dell'utente
`nebbia-updater` può aggiornarla da solo, se la release è firmata
([updates.md](updates.md)).
