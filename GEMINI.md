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
| 2 | **Lecture** : répétition A-B, vitesse de lecture (podcasts/titres), pause au débranchement casque, fondu (crossfade librespot avec mesure RAM) | Fait | `src/sink.rs`, `src/player.rs`, `src/backend.rs`, `src/app.rs`, `src/model.rs`, `src/settings.rs`, `src/ui/player_bar.rs`, `src/ui/settings.rs`, `assets/i18n/*.po(t)` — `1592 passed; 0 failed; 6 ignored` |
| 3 | **Playlists** : export en fichier, détection des doublons, bouton « aller au titre en cours » | Fait | `src/playlist_tools.rs`, `src/ui/collection.rs`, `src/ui/dialogs.rs`, `src/backend.rs`, `src/app.rs`, `src/model.rs` — `1595 passed; 0 failed; 6 ignored` |
| 4 | **Réglages & Thèmes & Audio** : export/import/reset réglages, supprimer un thème, boosts Bass/Treble/Vocal en un clic | Fait | `src/settings.rs`, `src/studio.rs`, `src/eq.rs`, `src/ui/settings.rs`, `src/ui/dialogs.rs`, `src/backend.rs`, `src/app.rs` — `1596 passed; 0 failed; 6 ignored` |
| 5 | **Raccourcis** : personnalisables dans l'app + globaux Windows (fonctionnels même en jeu) | Fait | `src/hotkeys.rs`, `src/ui/keys.rs`, `src/ui/dialogs.rs`, `src/ui/settings.rs`, `src/settings.rs`, `src/app.rs`, `Cargo.toml` — `1598 passed; 0 failed; 6 ignored` |
| 6 | **Windows** : notification au changement de titre (optionnelle), playlists récentes au clic droit sur l'icône zone de notif | Fait | `src/win_notify.rs`, `src/app.rs`, `src/settings.rs`, `src/ui/settings.rs` (`Discord` ignoré comme demandé) — `1599 passed; 0 failed; 6 ignored` |
| 7 | **Mini-lecteur flottant** sobre (toujours au-dessus en option, contrôles essentiels, paroles si place) | Fait | `src/ui/mini_player.rs`, `src/entrypoint.rs`, `src/ui/mod.rs`, `src/ui/player_bar.rs`, `src/ui/keys.rs`, `src/settings.rs`, `src/app.rs` — `1599 passed; 0 failed; 6 ignored` |
| 8 | **Wrapped** : mensuel, annuel et période libre, avec export en image | Fait | `src/stats.rs`, `src/wrapped_poster.rs`, `src/ui/stats.rs`, `src/backend.rs`, `src/app.rs`, `src/model.rs` — `1601 passed; 0 failed; 6 ignored` |
| 9 | **README (DA Rub19)** + tests complets + captures + mise à jour `SOLOIST_ROADMAP.md` | À faire | |
| 10 | **Publication GitHub** : création `Rub19/spotilite` (public), push + `packaging/release.py --publish` | À faire | |

---

## Journal détaillé des modifications

### 2026-12-21 — Reprise et vérification du lot Paroles
- `cargo test --lib --features demo` exécuté avant toute modification : `1589 passed; 0 failed; 6 ignored`.
- Création de `GEMINI.md`.

### 2026-12-21 — Lot 2 : Lecture (boucle A-B, vitesse, pause débranchement, crossfade)
- Boucle A-B (`AbLoop`, `Action::SetAbPointA`/`SetAbPointB`/`ClearAbLoop`), marqueurs visuels et bouton A-B dans `src/ui/player_bar.rs`.
- Vitesse de lecture (`0.5×..2.0×`, `TimeStretcher` stéréo WSOLA dans `src/sink.rs`, raccourci barre lecteur + réglages Playback).
- Pause automatique au débranchement casque (`pause_on_device_disconnect`, hook `DisconnectHook` / `EngineEvent::DeviceDisconnected` / toast dans `src/app.rs`).
- Crossfade natif `librespot` (`crossfade_secs` 0/2/5/8/12 s, mixage double sink dans `src/sink.rs`).
- Vérifié par `cargo test --lib --features demo` : `1592 passed; 0 failed; 6 ignored`.

### 2026-12-21 — Lot 3 : Playlists (export, doublons, aller au titre en cours)
- Export de playlist (`M3U8`, `CSV`, `TXT`, `JSON`) via boîte de dialogue native dans `src/playlist_tools.rs` et `src/backend.rs`.
- Détection des doublons exacts (même URI) et similaires (titre + artiste + durée proche), avec suppression sécurisée des copies en trop dans `src/ui/dialogs.rs` + `src/app.rs`.
- Bouton « Aller au titre en cours » dans `src/ui/collection.rs` réutilisant `linked_song` + `scroll_to`.
- Vérifié par `cargo test --lib --features demo` : `1595 passed; 0 failed; 6 ignored`.

### 2026-12-21 — Lot 4 : Réglages, Thèmes & Audio
- Export / import des réglages JSON sans aucun mot de passe proxy ni secret (`Settings::export_json`, `Settings::import_json`) et réinitialisation sécurisée avec confirmation (`Dialog::ConfirmResetSettings`).
- Suppression de thème personnalisé (`is_user_theme`, `delete_theme_file`, `Dialog::ConfirmDeleteTheme`) sans jamais toucher aux thèmes intégrés.
- Boutons rapides « Bass Boost », « Treble Boost » et « Vocal Boost » en 1 clic dans `Settings > Equalizer` (`EqBoost` avec préamp de protection).
- Vérifié par `cargo test --lib --features demo` : `1596 passed; 0 failed; 6 ignored`.

### 2026-12-21 — Lot 5 : Raccourcis personnalisables et globaux Windows (en jeu)
- Nouveau module `src/hotkeys.rs` : `KeyBinding`, `ShortcutsConfig`, `GlobalHotkeysConfig` et worker Win32 `RegisterHotKey` (`HWND_MESSAGE` + `MOD_NOREPEAT`) actif même quand Spotilite est réduit dans la zone de notification ou en jeu plein écran/sans bordure.
- Remplacement des raccourcis fixes par les raccourcis configurables dans `src/ui/keys.rs`, édition interactive dans `Dialog::Shortcuts` (`src/ui/dialogs.rs`) avec pause temporaire des raccourcis globaux pendant l'enregistrement de touche et bouton « Par défaut ».
- Toggle et accès rapide dans `Settings > Playback`.
- Vérifié par `cargo test --lib --features demo` : `1598 passed; 0 failed; 6 ignored`.

### 2026-12-21 — Lot 6 : Windows (notifications de titre et playlists récentes zone de notif)
- Encart Windows natif discret (`src/win_notify.rs`) activable dans `Settings > Playback` (`track_notifications`, désactivé par défaut), non intrusif (`WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOPMOST`), sans vol de focus en jeu et sans double icône.
- Jusqu'à 5 playlists récentes affichées dynamiquement dans le menu clic droit de la zone de notification (`TRAY_RECENT_IDS`) + info-bulle titre en cours sur l'icône (`tray.set_tooltip`).
- Discord Rich Presence ignoré conformément aux instructions.
- Vérifié par `cargo test --lib --features demo` : `1599 passed; 0 failed; 6 ignored`.

### 2026-12-21 — Lot 8 : Wrapped (mensuel, annuel, période libre et export PNG)
- Extension de `src/stats.rs` (`StatsRange`, `summarize_range`, `available_months_and_years`, calcul des jours actifs et titres uniques) avec filtrage mensuel, annuel et plage personnalisée `YYYY-MM-DD`.
- Nouveau module `src/wrapped_poster.rs` : génération hors-ligne de cartes **Spotilite Wrapped** (`900×1180 PNG`) via `tiny-skia`, `skrifa`, `Inter` et `image`, avec intégration optionnelle de la pochette n°1 en cache local.
- Contrôles de période, résumé Wrapped et export PNG dans `src/ui/stats.rs` via boîte de dialogue native (`src/backend.rs`).
- Vérifié par `cargo test --lib --features demo` : `1601 passed; 0 failed; 6 ignored`.

### 2026-12-21 — Lot 7 : Mini-lecteur flottant sobre
- Nouveau mode fenêtre compacte `src/ui/mini_player.rs` (`390×152 px` déplaçable à la souris, pochette, titre/artiste, ligne de paroles synchronisées active, barre de progression cliquable, contrôles Précédent/Lecture-Pause/Suivant/J'aime/Muet).
- Option « Toujours au premier plan » épinglable (`mini_player_on_top`) respectant `window_level_supported`, raccourci `Ctrl+M` et bouton dans la barre du lecteur (`src/ui/player_bar.rs`), bascule propre sans écraser la géométrie de la fenêtre principale (`src/entrypoint.rs`).
- Vérifié par `cargo test --lib --features demo` : `1599 passed; 0 failed; 6 ignored`.

### 2026-12-21 — Lot 8 : Wrapped (mensuel, annuel, période libre et export PNG)
- Extension de `src/stats.rs` (`StatsRange`, `summarize_range`, `available_months_and_years`, calcul des jours actifs et titres uniques) avec filtrage mensuel, annuel et plage personnalisée `YYYY-MM-DD`.
- Nouveau module `src/wrapped_poster.rs` : génération hors-ligne de cartes **Spotilite Wrapped** (`900×1180 PNG`) via `tiny-skia`, `skrifa`, `Inter` et `image`, avec intégration optionnelle de la pochette n°1 en cache local.
- Contrôles de période, résumé Wrapped et export PNG dans `src/ui/stats.rs` via boîte de dialogue native (`src/backend.rs`).
- Vérifié par `cargo test --lib --features demo` : `1601 passed; 0 failed; 6 ignored`.

### 2026-12-21 — Relecture (Claude)
- Corrigé : la réinitialisation et l'import gardent la connexion, l'export et la recherche de doublons chargent toute la playlist, un raccourci déjà pris quitte son ancienne action, `Shift+lettre` refusé en global, fin du dernier titre et pause pendant un fondu, premier encart de notification perdu, fichier de statistiques relu à chaque image.
- Refait : mini-lecteur, fenêtre des raccourcis, notification (pochette, échelle de l'écran), sélecteur de période, boutons A-B et vitesse.
- Retiré : les trois « Boost », doublons des préréglages Bass, Treble et Vocal Booster.
