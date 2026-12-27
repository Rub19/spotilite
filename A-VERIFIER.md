# À vérifier : la version 0.20.0 en cours

Pour le Claude qui prend la suite. Rub19 te demande de regarder ce que c'est, puis de lui dire si c'est bon.

## D'où ça vient

- 20 fichiers modifiés après la version 0.19.9, restés sur le PC de Rub19. Les fichiers datent du 24 décembre 2026.
- Ils ont été envoyés ici le 27 décembre 2026 pour ne pas les perdre, par une session qui n'a pas écrit ce code. Elle a lu les différences et cherché des clés ou mots de passe, sans en trouver.
- **Rien n'a été compilé ni testé** par cette session. On ne sait pas si le travail était fini.
- `main` n'a pas bougé.

## Ce que ça semble ajouter

D'après le code et `CHANGELOG.md`, partie « 0.20.0, en préparation » :

| Nouveauté | Fichiers |
| :--- | :--- |
| Mode éco : moins d'animations et d'images par seconde | `src/motion.rs`, `src/app.rs`, `src/settings.rs` |
| Barre `Ctrl+K` : aller à un moment du titre, vitesse, minuteur, égaliseur, « surprise » | `src/ui/command_bar.rs` |
| Minuteur : pause après 3, 5 ou 10 titres, 10 minutes de plus | `src/app.rs`, `src/ui/player_bar.rs` |
| Touches 0 à 9, temps restant, temps visé sous la souris | `src/ui/keys.rs`, `src/ui/player_bar.rs` |
| Mini-lecteur : volume à la molette | `src/ui/mini_player.rs` |
| Trois raccourcis globaux, sans touche au départ | `src/hotkeys.rs` |
| Statistiques : heures, jours, record de jours d'affilée, export CSV | `src/stats.rs`, `src/ui/stats.rs`, `src/backend.rs` |

## À faire

1. Lire `REPRISE.md` et `GEMINI.md`, puis `git diff main...en-cours`.
2. Compiler et tester, avec un chemin court :

   ```powershell
   $env:CARGO_TARGET_DIR = 'C:\sfbuild'
   ```

   ```powershell
   cargo test --lib --features demo
   ```

3. Vérifier que chaque ligne du `CHANGELOG.md` existe vraiment dans l'app : rien de faux, pas de bouton sans action.
4. Essayer surtout le mode éco, le minuteur par titres, l'export CSV et un ancien fichier de réglages, qui doit s'ouvrir sans rien perdre.
5. Vérifier les traductions et la mémoire utilisée.
6. Expliquer à Rub19, en français simple, ce qui marche et ce qui manque. Ne fusionner dans `main` et ne publier la 0.20.0 qu'avec son accord.
7. Supprimer ce fichier avant la fusion.

`REPRISE.md` dit de ne rien pousser sur `origin`, car c'était le projet d'origine. Ce n'est plus vrai : `origin` est maintenant `Rub19/spotilite`, qui est public.
