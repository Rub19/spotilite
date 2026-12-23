# Changelog

Toutes les nouveautés de Spotilite, de la plus récente à la plus ancienne.

## 0.19.6 — 23 décembre 2026

### Ajouté
- **Mes 7 jours et Mes 30 jours** : tes 50 titres les plus écoutés sur ce PC, dans des listes qui se mettent à jour toutes seules. Elles sont dans « Vos titres préférés » et dans la barre `Ctrl+K`. Un bouton enregistre une copie comme nouvelle playlist Spotify ; cette copie, elle, ne bouge plus.

### Amélioré
- **Paroles plus légères** : une ligne déjà finie, ou que tu as fait défiler hors de vue, ne fait plus redessiner la fenêtre pour rien.

### Corrigé
- **Musique qui s'arrête** : à la fin d'une liste, Soloist revenait au premier titre et restait en pause. Si « Lecture automatique » est activée, la liste repart maintenant toute seule.
- **Plantage** : passer d'un classement à « Titres oubliés », ou l'inverse, pouvait fermer l'app ou lancer le mauvais titre.
- **Titres oubliés** : la page se remplit quand la connexion revient, et l'accueil rouvre bien ton classement.
- **Barre `Ctrl+K`** : elle ne parcourt plus toute ta bibliothèque à chaque image, « Afficher les paroles » ne les cache plus, et un raccourci que tu as choisi garde sa touche.
- **Raccourcis** : la liste n'affiche plus ceux de MilkDrop, qui n'existe pas dans Spotilite.

## 0.19.5 — 22 décembre 2026

### Ajouté
- **Titres oubliés** : tes favoris de l'année absents de tes 4 dernières semaines d'écoute. Ils sont dans « Vos titres préférés », ou en tapant « oubliés » dans la barre `Ctrl+K`.
- **Barre des tâches** : un clic droit sur l'icône montre tes playlists récentes. Un clic en lance une, ou ouvre sa page si l'app était fermée.

### Amélioré
- **OBS** : quand OBS ou Streamlabs est ouvert, les animations restent fluides même si une autre fenêtre cache Spotilite.
- **Taille** : l'app pèse environ 12 % de moins.

## 0.19.4 — 22 décembre 2026

### Amélioré
- **Processeur** : quand une autre fenêtre cache entièrement Spotilite (un jeu, un navigateur en grand), ses animations s'arrêtent. Elles reprennent dès que la fenêtre se voit à nouveau, et la musique continue.
- **Paroles** : leur animation passe à 15 images par seconde quand une autre app est utilisée ou en économie d'énergie.

## 0.19.3 — 22 décembre 2026

### Ajouté
- **Barre de commandes** (`Ctrl+K`) : tape le nom d'une playlist, d'un artiste, d'un album ou d'un titre et appuie sur Entrée pour le lancer. Elle comprend aussi « minuteur 30 », « volume 40 » et les noms des pages. Elle cherche dans ce que l'app connaît déjà, donc sans attendre Spotify.
- **Carte de paroles** : jusqu'à 8 lignes deviennent une image avec la pochette et sa couleur, à copier ou à enregistrer. Elle se trouve dans le menu « … » des paroles.

### Amélioré
- **Grand lecteur** : un clic sur la pochette en cours l'ouvre. L'album reste accessible en cliquant sur le titre.
- **Recherche** : les résultats déjà connus sont trouvés même sans les accents.

## 0.19.2 — 22 décembre 2026

### Amélioré
- **Barre de lecture** : le minuteur, la vitesse et la boucle A-B sont rangés dans un menu « … », qui devient vert quand l'un d'eux est actif.
- **Bibliothèque** : un en-tête plus compact, avec les filtres sur une seule ligne, comme dans Spotify.
- **Vitesse** : après une pause imposée par Spotify, l'app essaie une seule demande avant d'envoyer les autres.

### Corrigé
- **Barre de lecture** : le mini-lecteur a sa propre icône. Elle ressemblait trop à celle du plein écran (pochette et paroles).

## 0.19.1 — 21 décembre 2026

### Amélioré
- **Recherche** : les playlists, artistes, albums et titres que l'app connaît déjà s'affichent tout de suite, sans attendre Spotify.
- **Recherche** : une recherche refaite dans les 10 minutes revient sans nouvelle demande à Spotify.

### Corrigé
- **README** : il indique le bon dossier des données et la clé Spotify (Client ID) à créer au premier lancement.

## 0.19.0 — 21 décembre 2026

Première version publiée sur ce dépôt.

### Ajouté
- **Activité d'écoute** : ce que tes amis écoutent, comme sur mobile.
- **Mini-lecteur** : petite fenêtre toujours au premier plan, avec la pochette et la ligne chantée (`Ctrl+M`).
- **Raccourcis** : tous personnalisables, plus des raccourcis globaux qui marchent en jeu.
- **Lecture** : boucle A-B, et avec le lecteur intégré, fondu enchaîné, vitesse de 0,5× à 2× et pause quand le casque se débranche.
- **Paroles** : décalage réglable par titre, copie et lecture libre.
- **Playlists** : export en M3U8, CSV, TXT ou JSON, et recherche des doublons.
- **Wrapped** : par mois, par année ou sur une période libre, avec export en image.
- **Notification Windows** au changement de titre, désactivée par défaut.
- **Réglages** : export, import et réinitialisation, sans perdre la connexion.
- **Mises à jour automatiques** signées, depuis ce dépôt.
