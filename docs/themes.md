# Temi e mod

Fase 6. Due livelli di personalizzazione: i **temi** di Firefox per i colori,
le **mod** per tutto il resto dell'aspetto della finestra. Verificato sul
sorgente di Firefox 161.0.1.

## Temi

I temi sono quelli di Firefox (WebExtension di tipo `theme`): quelli inclusi
(Alpenglow, chiaro, scuro), quelli di addons.mozilla.org, o un proprio
`manifest.json`. Funzionano con l'interfaccia di Nebbia: la cornice
(barra degli strumenti e barra laterale) prende il colore del tema, la pagina
continua a galleggiare dentro di essa (verificato con Alpenglow).

Nebbia non aggiunge un proprio formato di tema: i temi di Firefox sono già
diffusi, firmati da AMO e funzionano senza codice nostro.

## Mod

Una mod è un file CSS applicato alla finestra di Nebbia. È quello che in
Firefox si fa con `userChrome.css`, ma gestito: ogni mod si attiva e si
spegne da Impostazioni → Appearance → **Mods**, senza riavvio.

| Mod inclusa | Cosa fa |
|---|---|
| Roomy | margine di 14 px e angoli più arrotondati attorno alla pagina |
| Sharp | angoli squadrati e margine sottile |
| No window buttons | nasconde riduci/ingrandisci/chiudi (utile con i window manager a tiling) |

Le proprie mod sono i file `.css` nella cartella `chrome/mods` del profilo
(il pulsante "Open mods folder" la crea e la apre). Compaiono nella lista con
il nome del file alla prossima apertura delle impostazioni.

### Come funzionano

- `browser/components/nebbia/NebbiaMods.sys.mjs`
  (`patches/0203-ui-mods.patch`) è chiamato per ogni finestra del browser
  dalla categoria `browser-window-delayed-startup`. Carica le mod attive come
  *user sheet* di quella finestra con `windowUtils.loadSheetUsingURIString`,
  e le toglie o aggiunge quando cambia `nebbia.mods.enabled` (un array JSON
  di id, `builtin:<nome>` o `user:<file>.css`).
- Le mod valgono **solo per la finestra del browser**, mai per le pagine web:
  una mod non può cambiare ciò che i siti vedono (quindi neanche
  l'impronta digitale del browser). Verificato: la stessa regola `body` di
  una mod di prova si applica alla finestra e non a una pagina web.
- Solo CSS: nessuno script, nessun permesso.
- Essendo user sheet, le regole con `!important` vincono su quelle di
  Firefox, come in `userChrome.css`: gli snippet esistenti funzionano così
  come sono.
- Le variabili dell'interfaccia (`--nebbia-gap`, `--nebbia-radius`,
  `--nebbia-compact-strip`, `--nebbia-compact-duration`, vedi
  [ui.md](ui.md)) sono il modo più semplice di scrivere una mod robusta agli
  aggiornamenti di Firefox.

Esempio, `chrome/mods/barra-rossa.css`:

```css
#nav-bar {
  background-color: darkred !important;
}
```

Per ricaricare una mod modificata: spegnerla e riaccenderla.

### Limiti

- Gli elementi dentro uno shadow DOM (per esempio la barra laterale
  `sidebar-main`) non si raggiungono con selettori normali, come in
  `userChrome.css`.
- La lista delle proprie mod si legge all'apertura delle impostazioni: un
  file aggiunto mentre la pagina è aperta compare dopo averla riaperta.

## Verifica (9 dicembre 2026)

Profilo nuovo, Marionette: la lista mostra Roomy, Sharp, No window buttons e
la mod di prova `test-mod`; attivando Sharp il raggio della pagina passa da
10 px a 0, attivando `test-mod` la barra degli strumenti diventa rossa e
`nebbia.mods.enabled` vale `["builtin:sharp","user:test-mod.css"]`;
spegnendole tutto torna com'era. La regola `body` della mod non tocca una
pagina http. Il tema Alpenglow colora la cornice con la pagina che galleggia.

Non verificato: il pulsante "Open mods folder" con il file manager (dipende
dal desktop); mod con regole `-moz-pref()`.
