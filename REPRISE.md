# Spotilite : reprise du travail

Ce fichier est pour le Claude qui prend la suite. Il liste tout ce qui reste à faire et ce qu'il faut savoir pour travailler sur le projet.

- [SOLOIST_ROADMAP.md](SOLOIST_ROADMAP.md) : l'état complet, point par point. À mettre à jour après chaque étape.
- [docs/PROMPT_ORIGINAL.md](docs/PROMPT_ORIGINAL.md) : la demande complète de l'utilisateur, en 19 phases.

## Le projet en bref

Spotilite est un client Spotify pour Windows, en Rust (egui/eframe, librespot). C'est un fork personnel de [crmne/spotifast](https://github.com/crmne/spotifast), licence MIT. La mention « © Carmine Paolino » de Paramètres > À propos doit rester : la licence l'exige.

Déjà livré : nettoyage du dépôt, nom et logo, paroles karaoké par syllabes (estimées), minuteur de sommeil, page Statistiques, Studio de thèmes. L'historique est dans `git log`.

## Ce que veut l'utilisateur

- Il écrit en français : lui répondre en français, simplement.
- L'app doit consommer **le moins de mémoire possible**, car il fait de longues sessions.
- Il veut une interface élégante et vivante, pas monotone, sans éléments inutiles.
- Il garde le nom **Spotilite** et accepte un journal d'écoute local de longue durée.
- Il autorise à arrêter, remplacer et relancer l'app pour la mettre à jour.
- Rien de faux : pas de bouton sans action, pas de donnée inventée, pas de fausse analyse audio.
- Uniquement les API autorisées de Spotify, aucune restriction contournée.
- Ne jamais supprimer une playlist ou une donnée importante automatiquement.

## Reste à faire, dans l'ordre conseillé

1. **Paramètres** : exporter, importer, réinitialiser. Point de départ : `Settings::load` et `save` dans `src/settings.rs`. Ne pas exporter de secret (mot de passe de proxy, jetons). Réutiliser les dialogues de fichiers de `import_theme` et `export_theme` dans `src/backend.rs`.
2. **Notification Windows** au changement de titre, optionnelle et désactivée par défaut.
3. **Mini-player** flottant et sobre, avec les paroles si la place le permet.
4. **Wrapped** mensuel, annuel et par période libre, avec export en image. Point de départ : `summarize` dans `src/stats.rs`. À faire plus tard, quand le journal contiendra assez d'écoutes.
5. **Raccourcis clavier personnalisables**. Ils sont écrits en dur dans `src/ui/keys.rs`.
6. **Crossfade**. librespot n'en a pas : il faut mixer deux flux dans `src/sink.rs`. Mesurer la mémoire et le processeur avant de le garder.

### Plus petit

- Paroles : désactiver la synchronisation (lecture libre).
- Égaliseur : boutons rapides Bass, Treble et Vocal boost (`src/eq.rs` a déjà des presets).
- Visualiseur : plein écran, circulaire, basses, particules. Toujours branché sur le vrai signal (`src/vis.rs`).
- Apparence : fond personnalisable, transparence, mode minimaliste, réglage des animations, choix des boutons de la barre du lecteur.
- Transitions animées entre les pages et entre les morceaux (seulement quelques fondus aujourd'hui).
- Studio de thèmes : bouton pour supprimer un thème (aujourd'hui, on efface son fichier).
- Statistiques : genres musicaux et évolution des habitudes. Vérifier d'abord que Spotify fournit encore les genres.
- Code mort : `WINAMP_SHORTCUT` et `MILKDROP_SHORTCUT` dans `src/ui/keys.rs`, à retirer si rien ne les utilise.

### À vérifier : existe peut-être déjà en partie

- File d'attente : glisser-déposer. Il existe quand la file est gérée en local (`queue_locally_reorderable`), pas sur un autre appareil Connect.
- Recherche : filtres avancés et suggestions pendant la frappe.
- Découverte : par genre et selon l'historique. Des recommandations et des artistes similaires existent déjà.
- Page artiste : biographie (aucune trace dans le code) et crédits des morceaux.
- Bibliothèque : recherche des doublons déjà présents (l'app prévient seulement à l'ajout) ; import et export de playlists.
- Périphériques audio : comportement quand la sortie est débranchée en pleine lecture.
- Accessibilité : navigation complète au clavier et contrastes.
- Mode aléatoire intelligent : à étudier, sans imiter celui de Spotify s'il n'est pas accessible.

### Gros chantiers à étudier

- **Extensions** (phase 14) : architecture avec permissions et isolation. À ne lancer que si l'utilisateur le redemande, car cela pèse sur la mémoire et la stabilité.
- **Performances** (phase 16) : mesurer le démarrage, la mémoire et le processeur sur une longue session. Seul repère actuel : 193 Mo de mémoire privée juste après le lancement.
- **Tests Windows** (phase 18) : les fenêtres d'import et d'export de thème n'ont pas été essayées à la main.

### Impossible aujourd'hui

- Vrai minutage mot par mot des paroles : ni Spotify (pour les clients tiers) ni LRCLIB ne le donnent.
- Clic sur un titre coupé avant la fin : le journal compte la durée entière du morceau, donc le temps d'écoute est un peu surestimé.

## Travailler sur le code

Compiler avec un chemin court, sinon l'édition de liens échoue sous Windows (LNK1104) :

```powershell
$env:CARGO_TARGET_DIR = 'C:\sfbuild'
```

```powershell
cargo test --lib --features demo
```

```powershell
cargo build --release
```

- Le build final prend de 3 à 8 minutes. Pour une capture, le build de développement suffit.
- Capture d'écran sans compte Spotify, avec la bibliothèque de démo :

```powershell
cargo build --features demo
```

```powershell
C:\sfbuild\debug\spotilite.exe --demo-page stats --demo-shot shot.png --demo-size 1280x800 --demo-shot-delay 4000
```

- L'app installée est dans `%LOCALAPPDATA%\Programs\Spotilite\spotilite.exe`. Pour la mettre à jour : la fermer, y copier `C:\sfbuild\release\spotilite.exe`, la relancer. Installer un build **sans** `--features demo`.
- Les données restent dans `%APPDATA%\spotifast`, et la clé du coffre Windows garde son ancien nom. Ne pas les renommer : l'utilisateur perdrait sa connexion et ses réglages.
- Les textes affichés passent par `gettext` ; leur traduction va dans `assets/i18n/fr.po`.
- Les fichiers mélangent CRLF et LF : garder les fins de ligne de chaque fichier.
- Le dépôt distant `origin` est celui du projet d'origine : ne rien y pousser.

## Publier une version (auto-update)

L'app se met à jour depuis les versions publiées sur `Rub19/spotilite`, jamais depuis Spotifast (`CONFIG` dans `src/updates.rs`). Chaque version est signée : une copie installée refuse tout ce que la clé privée n'a pas signé.

- La clé privée est dans `~/.spotilite-release/private-key.hex`, hors du dépôt. Ne jamais la commiter. Si elle est perdue, les copies installées ne pourront plus se mettre à jour.
- Augmenter `version` dans `Cargo.toml`, commiter, pousser, puis lancer :

```powershell
python packaging/release.py --publish
```

- Sans `--publish`, le script prépare les fichiers dans `dist/` et ne publie rien.
- Une copie ne se met à jour que si `spotilite-portable.txt` est à côté de l'exécutable (il est dans le zip).

| Sujet | Fichiers |
| --- | --- |
| État et actions | `src/app.rs`, `src/model.rs` |
| Réseau et tâches de fond | `src/backend.rs`, `src/api/` |
| Statistiques | `src/stats.rs`, `src/ui/stats.rs` |
| Studio de thèmes | `src/studio.rs`, `src/ui/studio.rs`, `src/theme.rs` |
| Paroles | `src/lyrics.rs`, `src/ui/lyrics.rs` |
| Barre du lecteur | `src/ui/player_bar.rs` |
| Données de démo | `src/demo.rs` |
