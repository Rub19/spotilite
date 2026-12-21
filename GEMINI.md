# Spotilite — Feuille de route Gemini (`GEMINI.md`)

Journal de suivi de tout ce qui est fait après la reprise de la session Claude (branche `activite-ecoute-mobile`, commit de départ `b47b70b`).
Chaque étape terminée est ajoutée ici avec les fichiers touchés, les choix techniques et les vérifications réellement exécutées.

## État de reprise (21/12/2026)

- **Dossier de travail unique** : `spotifast` (dans l'espace de travail Claude, aucune copie).
- **Branche** : `activite-ecoute-mobile` (base `b47b70b`).
- **Ce que Claude venait de coder (non commité)** :
  - Options des paroles (décalage ±0,25 s, copie des paroles, lecture libre) dans `src/ui/lyrics.rs`, `src/settings.rs`, `assets/i18n/fr.po`, `assets/i18n/spotifast.pot`.
- **Décisions confirmées avec l'utilisateur** :
  - Discord Rich Presence : **abandonné / ignoré** à la demande de l'utilisateur.
  - Dépôt GitHub : créer le dépôt **public** `Rub19/spotilite` (pour l'auto-update), mettre à jour `README.md` selon la DA des autres dépôts de `Rub19`, et publier la version après tests complets.
  - Garder cette feuille de route (`GEMINI.md`) à jour à chaque étape.

---

## Plan d'avancement (19 nouveautés restantes + publication)

| # | Lot / Fonctionnalité | Statut | Détails / Commits |
|---|---|---|---|
| 1 | **Paroles** : décalage (±0,25 s / reset), copie, lecture libre | Fait | `src/ui/lyrics.rs`, `src/settings.rs`, `assets/i18n/*.po(t)` — vérifié par tests + capture `shot-lyrics.png` |
| 2 | **Lecture** : répétition A-B, vitesse de lecture (podcasts/titres), pause au débranchement casque, fondu (crossfade librespot avec mesure RAM) | À faire | |
| 3 | **Playlists** : export en fichier, détection des doublons, bouton « aller au titre en cours » | À faire | |
| 4 | **Réglages & Thèmes & Audio** : export/import/reset réglages, supprimer un thème, boosts Bass/Treble/Vocal en un clic | À faire | |
| 5 | **Raccourcis** : personnalisables dans l'app + globaux Windows (fonctionnels même en jeu) | À faire | |
| 6 | **Windows** : notification au changement de titre (optionnelle), playlists récentes au clic droit sur l'icône zone de notif | À faire | *(Discord ignoré)* |
| 7 | **Mini-lecteur flottant** sobre (toujours au-dessus en option, contrôles essentiels, paroles si place) | À faire | |
| 8 | **Wrapped** : mensuel, annuel et période libre, avec export en image | À faire | |
| 9 | **README (DA Rub19)** + tests complets + captures + mise à jour `SOLOIST_ROADMAP.md` | À faire | |
| 10 | **Publication GitHub** : création `Rub19/spotilite` (public), push + `packaging/release.py --publish` | À faire | |

---

## Journal détaillé des modifications

### 2026-12-21 — Reprise et vérification du lot Paroles
- `cargo test --lib --features demo` exécuté avant toute modification : `1589 passed; 0 failed; 6 ignored`.
- Création de `GEMINI.md`.
