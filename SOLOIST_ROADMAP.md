# Spotilite — roadmap et checklist

Checklist permanente du projet. On la met à jour après chaque grosse étape.

Légende :
- `[x]` fonctionne ;
- `[~]` partiel, avec ce qui manque ;
- `[ ]` pas fait ;
- `[!]` impossible ou interdit, avec la raison.

Base technique :
- Rust, egui/eframe (couche desktop fastframe) ;
- lecteur intégré librespot, ou Spotify Soloist en option ;
- API Web Spotify ;
- paroles via Spotify et LRCLIB.

Le nom affiché est **Spotilite** (choix confirmé). « Soloist » désigne le lecteur officiel de Spotify que l'app peut piloter.

## Règles du projet

- **Pas de faux** : pas de bouton sans action, pas de donnée fictive, pas d'animation présentée comme une analyse audio.
- **Spotify** : uniquement les API autorisées. On ne contourne aucune restriction et on ne simule rien de Premium.
- **Mémoire** : la consommation reste basse. On ne fait aucun rendu quand rien ne bouge.
- **Données** : les préférences de l'utilisateur sont toujours préservées (dossier `AppData\Roaming\spotifast`).

## 1. Audit — état actuel

### Interface et navigation
- [x] **Thème** : thème sombre et clair ; thèmes personnalisés en fichiers (dossier themes) ; paire de thèmes clair/sombre.
- [x] **Couleur de pochette** : couleurs dynamiques tirées de la pochette, muted et élégantes (les jaunes deviennent ambre).
- [x] **Sidebar** :
  - [x] réductible et redimensionnable ;
  - [x] mode compact et grille ;
  - [x] ordre réorganisable ;
  - [x] épinglage ;
  - [x] dossiers repliables.
- [x] **Pages** : Accueil, Recherche, Titres likés, Albums, Artistes, Podcasts, Épisodes, Playlist, Album, Artiste, Émission, Radio, File d'attente, Paramètres, Nouveautés, Top titres.
- [x] **Recherche** : historique des recherches ; recherche dans les paramètres.
- [x] **Affichage** : zoom de l'interface ; liste de titres compacte ; barre de titre personnalisée.
- [x] **Accessibilité** : arbre AccessKit, avec les libellés lus par les lecteurs d'écran.
- [x] **Langues** : traductions (gettext), dont le français.
- [~] **Transitions animées entre pages** : seulement des fondus ponctuels.
- [x] **Theme Studio** : six couleurs à régler (les nuances suivent), aperçu en direct sur toute l'app, alerte de contraste, import/export JSON. Un thème fourni n'est jamais écrasé.

- [x] **Paramètres** : catégories avec icônes (une affichée à la fois), recherche dans toutes les catégories, réglages séparés par de fines lignes.

### Lecteur
- [x] **Transport** : lecture/pause, précédent/suivant, barre de progression, volume, aléatoire, répétition.
- [x] **Lecture** : gapless, normalisation, autoplay.
- [x] **File d'attente** : ajout et suppression ; panneau dédié.
- [x] **Reprise de session** : dernier titre, position, page et file d'attente.
- [x] **Spotify Connect** : enceintes, TV, Sonos restreints.
- [x] **Plein écran.**
- [x] **Raccourcis clavier** (fenêtre d'aide). Ils ne sont pas personnalisables.
- [x] **Titres indisponibles** : signalés, avec une bannière.
- [x] **Minuteur de sommeil** : lune dans la barre du lecteur (15, 30, 45, 60 ou 90 min, ou fin du titre).
- [~] **Réorganisation de la file par glisser-déposer** : à vérifier ; limitée par l'API Spotify, qui n'offre pas de réordonnancement de la file.
- [!] **Crossfade** : librespot n'en a pas. Il faudrait un mixage maison dans le sink, avec deux flux décodés en même temps. C'est faisable plus tard ; le coût est une mémoire et un CPU plus élevés.
- [ ] **Mini-player flottant** : celui de Winamp a été retiré ; à refaire en version sobre.
- [ ] **Raccourcis personnalisables.**

### Paroles
- [x] **Synchronisation** : paroles synchronisées (Spotify, LRCLIB, fichiers .lrc locaux).
- [x] **Défilement** : défilement automatique avec bouton « Suivre » ; clic sur une ligne pour s'y rendre.
- [x] **Panneau latéral** :
  - [x] style Apple Music ;
  - [x] karaoké syllabe par syllabe (estimé) ;
  - [x] fond couleur de pochette.
- [x] **Mode plein écran.**
- [x] **Paroles indisponibles** : gérées, y compris les morceaux instrumentaux.
- [!] **Minutage mot par mot réel** : ni Spotify (pour les clients tiers) ni LRCLIB ne le fournissent. Le découpage par syllabes est donc estimé.
- [x] **Karaoké en plein écran** (même rendu que le panneau).
- [x] **Taille du texte des paroles** réglable (boutons + et − du panneau, appliqués aussi au plein écran).
- [ ] **Désactiver la synchronisation** (lecture libre).

### Audio
- [x] **Égaliseur** : 10 bandes, préampli, presets intégrés et presets utilisateur.
- [x] **Sortie** : balance, mono.
- [x] **Visualiseur** de la barre du lecteur, en spectre ou en onde, branché sur le vrai signal.
- [x] **Périphériques** : choix de la sortie audio ; taille du tampon ; cache audio.
- [ ] **Raccourcis d'égaliseur** : Bass, Treble ou Vocal boost en un clic. Les presets intégrés couvrent déjà une partie.
- [ ] **Visualiseur plein écran / circulaire.**

### Windows
- [x] **Contrôles multimédias Windows (SMTC)** : touches média, overlay de volume, écran de verrouillage.
- [x] **Barre des tâches** : boutons de transport sous l'aperçu.
- [x] **Zone de notification** : icône, menu, fermeture vers la zone.
- [x] **Démarrage** : démarrage avec Windows ; instance unique.
- [x] **Lecture continue** quand la fenêtre est fermée ou réduite.
- [ ] **Notification Windows** au changement de titre (optionnelle).

### Bibliothèque et données
- [x] **Activité d'écoute** : bulles rondes comme sur mobile (pochette, anneau vert si l'ami écoute, clic pour lancer le titre), avec la liste détaillée en dessous.
- [x] **Bibliothèque** : playlists, albums, artistes et podcasts ; tri par rayon.
- [x] **Historique local** des écoutes, fusionné avec l'historique Spotify.
- [x] **Caches** : cache des pochettes et des réponses ; écran Stockage.
- [x] **Fichiers locaux** : dossier de musique, avec les tags et les paroles intégrées.
- [x] **Statistiques** : pochettes et photos d'artistes, clic pour ouvrir l'artiste ou l'album, lecture au survol, graphique avec le détail au survol. Page dans la sidebar avec temps d'écoute, écoutes, artistes, graphique par jour ou par mois et tops artistes, titres et albums, sur 4 semaines, 12 mois ou depuis le début. Les données viennent d'un journal compact local (`plays.tsv`), lu seulement à l'ouverture de la page et effacé avec l'historique. Il est rempli au départ avec les 500 dernières écoutes de l'historique.
- [ ] **Wrapped** : mensuel, annuel, période libre ; export en image.
- [ ] **Paramètres** : export, import et réinitialisation.

### Sécurité et Spotify
- [x] **Connexion** : PKCE avec le Client ID personnel ; jetons dans le coffre Windows ; proxy.
- [x] **Limites d'API** : quotas respectés et nouvelles tentatives espacées.
- [~] **Mises à jour** : l'app se met à jour depuis `Rub19/spotilite` (jamais depuis Spotifast), avec une signature propre à Spotilite. Il reste à créer le dépôt et à publier la première version.

## 2. Fait récemment

- [x] **Nettoyage** : Winamp, skins, MilkDrop, Cast, notch, auto-update et liens d'origine retirés.
- [x] **Identité** : renommage en Spotilite, nouveau logo.
- [x] **Paroles** : karaoké syllabe par syllabe, fond couleur pochette, ombre.
- [x] **Thème** : la couleur de pochette est adoucie.
- [x] **Minuteur de sommeil**, taille des paroles, karaoké en plein écran.
- [x] **Page Statistiques.**
- [x] **Theme Studio.**
- [x] **Barre du lecteur** : badge de qualité audio retiré ; le clic dans le vide ne change plus le visualiseur (le choix est dans Paramètres > Apparence).

## 3. Prochaines étapes (dans l'ordre)

1. Wrapped mensuel et annuel.
2. Export, import et réinitialisation des paramètres.
3. Mini-player sobre.
4. Notification Windows au changement de titre.
5. Raccourcis personnalisables.
6. Crossfade dans le sink (après une mesure mémoire et CPU).
