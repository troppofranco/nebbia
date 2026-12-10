# Patch set

Ogni file `NNNN-descrizione.patch` è una modifica al sorgente di Firefox,
applicata in ordine numerico da `nb-tool apply` sopra il tag
`upstream-<versione>` di `engine/`. Ogni patch diventa un commit.

Regole:

- **una patch fa una cosa sola** e ha un nome descrittivo, in minuscolo con trattini;
- in testa c'è un commento che spiega **perché** esiste (git ignora il testo
  prima del primo `diff --git`);
- ogni modifica C++ va giustificata nel commento: se basta una pref, un CSS o
  un modulo JS di chrome, usa quelli;
- i numeri sono raggruppati per tema: `00xx` branding, `01xx` debloat,
  privacy e anti-fingerprinting (con le loro impostazioni), `02xx`
  interfaccia, temi e mod, `03xx` primo avvio, `07xx` aggiornamenti e
  pacchetti.

Per creare una patch, modifica `engine/` e lancia
`git -C engine diff > patches/NNNN-nome.patch` (con `git add -N` per i file
nuovi), poi scrivi l'intestazione. Per aggiornarne una dopo un conflitto:
`nb-tool apply --reject` e `nb-tool refresh` ([docs/rebase.md](../docs/rebase.md)).
