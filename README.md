# rsync-gui

Petite application graphique écrite en Rust pour piloter la commande Linux `rsync`.

Interface en français construite avec [egui/eframe](https://github.com/emilk/egui).

## Fonctionnalités

- Champs **source** et **destination** avec sélecteurs de dossiers (boutons « Parcourir… »)
- Options sous forme de cases à cocher : `-a`, `-v`, `-h`, `--progress`, `-z`, `--delete`, `--dry-run`, `--stats`, `-e ssh`
- Liste de motifs `--exclude` (un par ligne)
- **Prévisualisation en direct** de la commande `rsync` générée (avec échappement shell), copiable dans le presse-papiers
- Bouton **Exécuter** : lance `rsync` et affiche sa sortie (stdout + stderr) en direct dans un journal
- Bouton **Arrêter** pour tuer le processus en cours
- Indicateur du code de sortie du dernier transfert (OK / ERREUR)

La destination peut être distante : saisissez par exemple `user@hote:/chemin` et cochez « Destination distante via SSH ».

## Prérequis

- Rust (toolchain stable) : https://rustup.rs
- `rsync` installé sur la machine (`sudo apt install rsync` sur Debian/Ubuntu)
- Sur Linux, les bibliothèques système de winit/glutin (ex. `libxcb-render0 libxcb-shape0 libxcb-xfixes0 libxkbcommon-dev libssl-dev`)

## Compilation et lancement

```bash
cargo build --release
./target/release/rsync-gui
```

Ou directement :

```bash
cargo run --release
```
