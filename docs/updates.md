# Aggiornamenti

L'updater di Mozilla è spento (`--disable-updater` in `mozconfigs/common`):
chiede a `aus5.mozilla.org`, che non conosce Nebbia. Lo sostituiscono:

- **`nebbia-updater`** (`crates/updater`, Rust): scarica l'ultima release da
  GitHub, verifica la firma minisign con la chiave compilata dentro, installa;
- **la notifica nel browser** (`patches/0701-updates-notification.patch`):
  chiede a `nebbia-updater` se c'è una release nuova e offre
  "Update and restart";
- **la pipeline di release** (`nb-tool package`,
  `.github/workflows/release.yml`): compila, impacchetta, firma, verifica e
  crea una release in bozza.

Gli aggiornamenti di sicurezza che non passano da qui restano attivi come in
Firefox: Remote Settings (revoca dei certificati, blocklist delle estensioni),
estensioni da AMO, OpenH264 (vedi [privacy.md](privacy.md)).

## Versioni e pacchetti

Una versione è `<versione di Firefox>-<n>`, per esempio `161.0.1-2`: la
seconda release di Nebbia su Firefox 161.0.1. Il tag è la versione con una
`v` davanti (`v161.0.1-2`). Il confronto è numerico, parte per parte.

Il pacchetto Linux è `nebbia-<versione>-linux-x86_64.tar.xz`, con accanto la
firma `nebbia-<versione>-linux-x86_64.tar.xz.minisig`. Dentro c'è una sola
cartella `nebbia/`: quella di `mach package`, più

- `nebbia-release`: la versione, una riga;
- `nebbia-updater`: l'updater.

Solo file regolari e cartelle: link simbolici, hard link e dispositivi fanno
fallire sia `nb-tool package` sia l'updater.

## Firma

[minisign](https://jedisct1.github.io/minisign/): Ed25519 sull'hash BLAKE2b
del file (le firme "legacy" senza hash sono rifiutate). La chiave pubblica è
`keys/nebbia-release.pub` ed è compilata nell'updater (`include_str!`): non si
scarica mai.

Oltre al file, la firma copre il *trusted comment*, che deve essere
esattamente `nebbia <versione> <nome del file>`. L'updater controlla anche che
la versione sia più recente di quella installata e che `nebbia-release` nel
pacchetto dica la stessa versione. Così chi controlla il download non può
servire un pacchetto vecchio, firmato e vulnerabile, al posto di uno nuovo
(rollback).

### Generare la chiave (da fare una volta, a mano)

La chiave è stata generata il 10 dicembre 2026 (Ed25519, ID
`4EBCFC79EA406F30`). Prima `keys/nebbia-release.pub` era un segnaposto: un
updater compilato così rifiuta ogni aggiornamento con un messaggio chiaro, ed
è il caso delle release fino alla 162.0-3. La chiave la genera il maintainer,
su una macchina sua, e la parte segreta non entra mai nel repository:

```sh
rm keys/nebbia-release.pub
minisign -G -E -p keys/nebbia-release.pub -s ~/.minisign/nebbia-release.key
```

Il segnaposto va tolto prima: `minisign -G` non sovrascrive un file che
esiste. `-E` serve con minisign 2.0, che altrimenti crea una chiave
post-quantistica (SLH-DSA) che `nebbia-updater` (crate `minisign-verify`,
solo Ed25519) non sa leggere. Le versioni 0.x creano già chiavi Ed25519 e non
hanno `-E`.

1. scegliere una password robusta e conservare la chiave segreta e la
   password in due posti diversi (un password manager e un backup offline);
2. fare il commit di `keys/nebbia-release.pub`;
3. nei *secrets* del repository GitHub: `MINISIGN_SECRET_KEY` con il
   contenuto del file della chiave segreta, `MINISIGN_PASSWORD` con la
   password.

Cambio di chiave: una release firmata con la chiave vecchia porta un updater
con la chiave nuova; le release successive usano la nuova. Se la chiave
segreta si perde senza essere compromessa, vale lo stesso, ma serve una
release firmata con la vecchia: altrimenti gli utenti devono reinstallare a
mano. Se è compromessa: rimuovere i secrets, avvisare nel README e nelle
release, e far reinstallare a mano un pacchetto con la chiave nuova.

## L'updater

Sta nella cartella di installazione accanto a `nebbia` e aggiorna la cartella
in cui si trova (`--install-dir` per un'altra).

```sh
nebbia-updater check     # c'è una release nuova? stampa la versione, codice 10
nebbia-updater update    # scarica, verifica, installa (Nebbia deve essere chiuso)
nebbia-updater verify nebbia-161.0.1-2-linux-x86_64.tar.xz   # solo la firma
nebbia-updater install nebbia-161.0.1-2-linux-x86_64.tar.xz  # da file, stessi controlli
```

`update`, nell'ordine:

1. legge la versione installata da `nebbia-release`;
2. chiede a `api.github.com` l'ultima release del repository
   (`troppofranco/nebbia`, `--repo` per un altro); bozze e pre-release sono
   ignorate; si ferma se non è più recente;
3. scarica la firma (al massimo 16 KiB) e il pacchetto (al massimo 512 MiB),
   solo in HTTPS e solo da host di GitHub, anche dopo i redirect; questo non
   rende fidato il download, serve solo a non parlare con nessun altro;
4. verifica la firma e il trusted comment: **niente viene scritto su disco
   prima**;
5. rifiuta se un processo dell'utente gira da quella cartella;
6. estrae in una cartella sorella nascosta, controlla `nebbia/nebbia` e
   `nebbia-release`, poi scambia le cartelle con due `rename` sullo stesso
   file system (se il secondo fallisce, il primo viene annullato) e cancella
   la vecchia.

Con `--wait-pid <pid> --restart-profile <profilo>` (usati dal browser) i
passi 1–4 avvengono mentre Nebbia si chiude; poi l'updater aspetta fino a 10
minuti che quel processo e tutti i processi della cartella siano spariti,
installa, e riavvia Nebbia con quel profilo **in ogni caso**, anche se il
download o l'installazione sono falliti: un aggiornamento non lascia mai
l'utente senza browser. Se Nebbia non si chiude in tempo (chiusura
annullata dall'utente) non installa nulla e non riavvia. Con `--log` i
messaggi vanno anche in un file.

## La notifica nel browser

`browser/components/nebbia/NebbiaUpdates.sys.mjs`, avviato una volta per
sessione da `browser-idle-startup` e poi ogni 12 ore, esegue
`nebbia-updater check` con `Subprocess.sys.mjs` se il file esiste accanto al
binario. Nelle build di sviluppo e nei pacchetti delle distribuzioni (che si
aggiornano con il loro gestore) non c'è, e non succede nulla.

Se c'è una release nuova compare una barra in cima alla finestra:

- **cartella scrivibile dall'utente, e anche la cartella che la contiene**
  (installazione nella home; l'updater sostituisce la cartella intera
  rinominandola): "Update and
  restart" avvia `nebbia-updater update --wait-pid <pid di Nebbia>
  --restart-profile <profilo> --log <profilo>/nebbia-updater.log` e chiude
  Nebbia;
- **altrimenti** (installazione di sistema, per esempio il pacchetto Arch in
  `/opt/nebbia`): solo il testo, che dice di aggiornare con lo strumento usato
  per installare, come il gestore di pacchetti. Non suggerisce di eseguire
  `nebbia-updater` da root: sostituirebbe file che appartengono a pacman.

Il browser non fa traffico di rete per gli aggiornamenti: lo fa l'updater,
fuori da Gecko. Si spegne con `nebbia.updates.enabled = false` in
`about:config`.

### Rete e privacy

Il controllo contatta `api.github.com` (all'avvio e ogni 12 ore); un
aggiornamento anche `github.com` e `release-assets.githubusercontent.com` (o
`objects.githubusercontent.com`). GitHub vede l'indirizzo IP e lo user agent
`nebbia-updater/<versione>`: nessun cookie, nessun identificativo, niente di
Google. `nb-tool net-audit` non vede questo traffico: l'updater non è in
`dist/bin` ed è un processo a parte che non usa il proxy del browser. È
elencato in [net/nebbia.md](net/nebbia.md).

### Sulla regola "niente codice di rete custom"

Gecko non ha un'API per questo: il suo updater parla solo con un server
Balrog e installa file MAR firmati con chiavi di Mozilla, e Nebbia non ha
un server di aggiornamenti. L'updater è quindi un programma separato in Rust,
come chiesto, e il browser non contiene codice di rete nuovo.

## Pipeline di release

```sh
cargo build --release -p nb-tool -p nebbia-updater
./target/release/nb-tool build --mozconfig linux-release
./target/release/nb-tool package --release 2     # o --tag v161.0.1-2
# stampa il comando minisign con il trusted comment giusto
./target/release/nebbia-updater verify dist/nebbia-161.0.1-2-linux-x86_64.tar.xz
```

`mozconfigs/linux-release`: `--enable-release`, LTO "cross" (Rust e C++
insieme, thin), niente test né simboli di debug. Niente PGO: richiede una
build strumentata fatta girare con un display, che la CI non ha ancora.

`.github/workflows/release.yml` si avvia a mano su un tag
(`gh workflow run release.yml --ref v161.0.1-2`), non a ogni push di tag: il
runner standard non riesce a compilare Firefox, e senza
`NEBBIA_RELEASE_RUNNER` partirebbe una build di ore destinata a fallire.
Passi:

1. compila `nb-tool` e `nebbia-updater` (`--locked`);
2. `nb-tool fetch` (SHA-256 verificato), `apply`, `mach bootstrap`, `build`
   con `linux-release`;
3. `check-prefs`, `audit-branding` sulla build, `net-audit` (il rapporto
   diventa il testo della release);
4. `nb-tool package --tag`: controlla che il tag sia per la versione di
   `upstream.json`;
5. firma con minisign dai secrets (la chiave segreta sta su disco solo per
   quel passo, con `umask 077`);
6. `nebbia-updater verify`: l'updater di quel commit, con la sua chiave, deve
   accettare il pacchetto così come lo scaricheranno gli utenti;
7. crea la release **in bozza** con pacchetto e firma.

L'updater ignora le bozze: si pubblica a mano dopo aver guardato il rapporto
di net-audit. Una build completa con LTO richiede circa 40 GB di disco e ore
su un runner standard: la variabile di repository `NEBBIA_RELEASE_RUNNER`
sceglie un runner più grande.

### Release compilate in locale, firmate in CI

Finché non c'è un runner abbastanza grande, le release si compilano sulla
macchina del maintainer e `.github/workflows/sign.yml` le firma, così la
password della chiave non va scritta a ogni release:

1. in locale: `nb-tool package --tag <tag>`, il pacchetto Arch
   ([packaging.md](packaging.md)), `SHA256SUMS`, il tag su GitHub e una
   release **in bozza** con tarball, pacchetto e `SHA256SUMS`;
2. `gh workflow run sign.yml -f tag=<tag>`. Il workflow:
   - accetta solo una release in bozza senza `.minisig`;
   - compila `nebbia-updater` dal commit del tag (`--locked`);
   - scarica il tarball dalla bozza, controlla `SHA256SUMS` e che
     `nebbia-release` dentro il tarball sia la versione del tag;
   - firma con minisign dai secrets `MINISIGN_SECRET_KEY` e
     `MINISIGN_PASSWORD`, con il trusted comment
     `nebbia <versione> <file>` (la chiave sta su disco solo per quel passo,
     con `umask 077`);
   - verifica con `nebbia-updater verify` e carica la firma nella bozza;
3. si controlla la bozza e la si pubblica a mano.

I secrets si impostano una volta, dalla macchina che ha la chiave (il
secondo comando chiede la password senza mostrarla e senza lasciarla nella
cronologia):

```sh
gh secret set MINISIGN_SECRET_KEY < ~/.minisign/nebbia-release.key
gh secret set MINISIGN_PASSWORD
```

Il workflow firma quello che trova nella bozza: il controllo di
`SHA256SUMS` prende un file corrotto, non uno sostituito, perché vengono
dallo stesso posto. La garanzia è che solo chi può scrivere nel repository
può caricare file nelle release e avviare il workflow.

## Cosa non copre

- con la chiave nei secrets, **chi controlla l'account GitHub del
  maintainer** (o un token con permesso di scrittura sul repository) può
  firmare e pubblicare un aggiornamento che gli updater installano da soli.
  Servono quindi l'autenticazione a due fattori sull'account e nessun
  collaboratore con permesso di scrittura che non sia fidato. I secrets non
  si possono rileggere da GitHub, ma un workflow modificato potrebbe usarli:
  `sign.yml` gira solo su `workflow_dispatch`, che richiede lo stesso
  permesso di scrittura;
- un attacco di "congelamento" (far credere all'updater che l'ultima release
  sia una vecchia) fa solo dire "aggiornato": niente viene installato, ma
  l'utente non riceve la nuova. Lo limita solo HTTPS verso GitHub; non c'è
  un registro tipo TUF;
- Windows e macOS: niente pacchetti né updater per ora (vedi
  [architecture.md](architecture.md)).
