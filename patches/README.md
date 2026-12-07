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
- i numeri sono raggruppati per tema: `00xx` branding, `01xx` debloat e
  privacy, `02xx` impostazioni, `03xx` anti-fingerprinting, `05xx` UI,
  `06xx` temi, `07xx` updater.

Per creare una patch, modifica `engine/` e lancia
`git -C engine diff > patches/NNNN-nome.patch`. Il comando `nb-tool export`
arriverà nelle fasi successive.
