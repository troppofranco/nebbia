# Branding

Nebbia rinomina il browser senza toccare ciò che serve alla compatibilità.
Tutto è stato verificato sul sorgente di Firefox 161.0.1.

## Cosa cambia

| Cosa | Valore | Dove |
|---|---|---|
| Nome mostrato | Nebbia | `branding/nebbia/configure.sh`, `brand.ftl`, `brand.properties` |
| Nome del programma, binario, WM_CLASS | `Nebbia` / `nebbia` (`nebbia-default` nelle build di sviluppo: Gecko aggiunge il canale se non è `release`) | `--with-app-basename`, `--with-app-name` in `mozconfigs/common`; `moz_app_remotingname` in `toolkit/moz.configure` |
| Vendor | Nebbia | `MOZ_APP_VENDOR` in `patches/0003-branding-app-vendor-ua.patch` |
| Profilo (Linux) | `$XDG_CONFIG_HOME/nebbia/nebbia` (di solito `~/.config/nebbia/nebbia`) | vendor e nome dell'app; `MOZ_APP_PROFILE` resta vuoto, vedi sotto. Logica in `toolkit/xre/nsXREDirProvider.cpp` |
| Icone, logo, wordmark | disegni originali | `branding/*.svg` |
| Mascotte e loghi di Firefox e Mozilla nell'interfaccia | illustrazione neutra, glifo Nebbia, icone generiche | `branding/assets.txt`, `branding/assets/` (vedi sotto) |
| URL "aggiornamenti manuali" | pagina Releases su GitHub | `branding/nebbia/pref/firefox-branding.js` |
| Nomi delle funzioni locali | Screenshots, Translations, Suggestions, Home, Tab Overview, Labs | `patches/0001-branding-product-names.patch` |
| "Firefox" scritto a mano | Nebbia (errori di rete) o Mozilla (programma "consigliati" di AMO) | `patches/0002-branding-hardcoded-strings.patch` |

`MOZ_APP_VENDOR` e `MOZ_APP_UA_NAME` sono `project_flag`
(`toolkit/moz.configure`): accettano solo valori impliciti dal
`moz.configure` del progetto, quindi si impostano con una patch a
`browser/moz.configure` e non dal mozconfig.

`MOZ_APP_PROFILE` non va impostato: con un valore,
`GetLegacyOrXDGHomePath` salta di proposito la cartella XDG, mette il
profilo in `~/.nebbia` e a ogni avvio crea una cartella vuota `~/nebbia`
(verificato sulla build del 9 dicembre 2026).

## Cosa resta di proposito

- **User agent**: `MOZ_APP_UA_NAME=Firefox` (`patches/0003-…`). Senza, lo UA diventerebbe
  `Nebbia/161`: siti che fanno sniffing si romperebbero e gli utenti
  sarebbero più riconoscibili (fingerprinting).
- **`MOZ_APP_ID`** resta quello di Firefox: AMO e i manifest delle estensioni
  lo usano per la compatibilità.
- **Licenze e attribuzione**: `about:license`, gli header MPL e i riferimenti
  a Mozilla come autore del codice restano, come richiede la MPL 2.0.
- **Fatti su Mozilla**: le policy di addons.mozilla.org, l'archivio di
  certificati radice di Mozilla, OpenH264. Vedi `branding/audit-allowlist.txt`.

## Come è fatto

Nel repository ci sono solo sorgenti vettoriali e testo:

```
branding/
├── logo.svg               logo (sole pallido dietro la nebbia)
├── logo-private.svg       variante per la navigazione anonima (luna)
├── wordmark-source.svg    scritta "Nebbia" come testo (Inter Display SemiBold, OFL)
├── wordmark.svg           la stessa, convertita in tracciati (generata)
├── audit-allowlist.txt    eccezioni motivate per audit-branding
├── assets.txt             immagini di Firefox da sostituire, e con cosa
├── assets/                illustrazione, glifo e immagine vuota sostitutivi
├── reviewed-images.txt    immagini grandi di Firefox già guardate (hash)
└── nebbia/                file di testo della cartella di branding Gecko
```

`nb-tool apply` costruisce `engine/browser/branding/nebbia`:

1. copia `browser/branding/unofficial` di Firefox come base, così esistono
   tutti i file che la build si aspetta;
2. sovrappone `branding/nebbia/`;
3. copia logo e wordmark e genera tutti i PNG (16–384 px) con `resvg`, e
   le icone Windows (`firefox.ico`, `firefox64.ico`, `pbmode.ico`,
   `document.ico`) e macOS (`firefox.icns`, `document.icns`, `disk.icns`)
   fatte di PNG (`crates/tool/src/icons.rs`). `pbmode.ico` di `unofficial`
   ha la maschera con le orecchie da volpe della navigazione anonima di
   Firefox. Restano di `unofficial` (globo generico, nessun marchio) le
   immagini dell'installer Windows e `Assets.car` di macOS:
   [platforms.md](platforms.md);
4. sostituisce le immagini elencate in `branding/assets.txt`;
5. registra il risultato come commit "nb: branding", prima delle patch.

### Immagini di Firefox

Firefox 161 mostra la sua mascotte (la volpe) e i loghi di Firefox e
Mozilla in molte pagine: impostazioni (scheda "browser predefinito",
icona dell'account, voce "About"), about:addons, navigazione anonima,
gestore password, nuova scheda, onboarding, barra laterale.
`branding/assets.txt` elenca ogni file con il suo sostituto:

| Cosa c'era | Cosa c'è | File |
|---|---|---|
| Illustrazioni con la mascotte | sole pallido sopra la nebbia | `branding/assets/illustration.svg` |
| Glifo di Firefox in menu, barra laterale, impostazioni | glifo Nebbia (bande di nebbia in un cerchio, `context-fill`) | `branding/assets/glyph.svg` |
| Logo di Firefox a colori | logo Nebbia | `branding/logo.svg` |
| Logo "m" di Mozilla sull'account, avatar con la volpe | avatar generico di Gecko | `engine:browser/themes/shared/fxa/avatar.svg` |
| Logo di MDN | icona "info" di Gecko | `engine:toolkit/themes/shared/icons/info.svg` |
| Mascotte usata come decorazione che sporge dal riquadro (controlli IA, promozioni), coda di volpe della navigazione anonima, logo Mozilla dei modelli IA | niente | `branding/assets/blank.svg` |

I file sostituiti restano allo stesso percorso, quindi nessuna patch deve
cambiare i riferimenti. I PNG, WebP e GIF sono rigenerati come PNG della
stessa dimensione: Gecko riconosce il formato dal contenuto. Alcune immagini
restano (`keep` con il motivo): icone generiche con "firefox" solo nel nome,
un paesaggio senza mascotte, il QR del pannello "More from Mozilla" che è
nascosto, i file Flatpak di Firefox che non usiamo.

Il selettore "Browser icon" delle impostazioni offre come icona del
programma i loghi di Firefox: è spento (`browser.shell.customIcon.enabled`).

Se un aggiornamento di Firefox sposta o rimuove un file elencato,
`nb-tool apply` si ferma e chiede di aggiornare `assets.txt`.

Per rigenerare il wordmark dopo aver modificato la sorgente:

```sh
nb-tool branding outline branding/wordmark-source.svg branding/wordmark.svg \
  --font /usr/share/fonts/inter/Inter.ttc
```

Per vedere i PNG senza toccare `engine/`: `nb-tool branding preview <cartella>`.

## Audit

`nb-tool audit-branding` legge le risorse localizzate della build
(`dist/bin`: `.ftl`, `.properties`, `.dtd`) e fallisce se trova "Firefox" o
"Mozilla" in un testo visibile che non è nell'allowlist. Ignora i commenti e
i nomi di host (`mozilla.org`). Spegnere una funzione con una preferenza
non cancella le sue stringhe dai file: quelle voci restano, con il motivo
per cui non si vedono. Le voci marcate `[Phase N]` vanno riviste in quella
fase; l'audit segnala le voci che non corrispondono più a niente.

Lo stesso comando controlla le immagini di `engine/browser` e
`engine/toolkit` (esclusi test, documentazione e le cartelle di branding di
Firefox) che `branding/assets.txt` non elenca:

- fallisce se il nome del file contiene `kit-`, `-kit`, `kit.`, `fox`,
  `firefox`, `mozilla` o `mdn`;
- fallisce se un'immagine "da illustrazione" (SVG oltre 3 KB, raster oltre
  4 KB) non è in `branding/reviewed-images.txt` con lo stesso hash del
  contenuto. Quel file elenca le immagini guardate una per una e trovate
  senza mascotte né loghi di Firefox o Mozilla.

Il controllo sui nomi da solo non basta: la volpe delle pagine di errore sta
in `no-connection.svg`, quella del pannello di sicurezza del sito in
`trustpanel-graphic-*.svg`. Per questo ogni immagine grande nuova o
modificata da un aggiornamento di Firefox va guardata: la si aggiunge ad
`assets.txt` se è marchiata, poi `nb-tool audit-branding --accept-images`
riscrive `reviewed-images.txt` (rifiuta se resta un nome marchiato). Le icone
piccole sono quasi tutte glifi monocromatici e restano controllate solo per
nome.

Restano di proposito i loghi di terzi: browser da cui importare i dati,
icone dei siti per le scorciatoie, motori di ricerca, carte di pagamento.