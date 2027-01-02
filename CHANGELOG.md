# Changelog

Toutes les nouveautés de Spotilite, de la plus récente à la plus ancienne.

## 0.24.0 — 2 janvier 2027

Cette version contient aussi tout ce que décrivent les 0.21.0, 0.22.0 et 0.23.0, qui n'avaient pas été publiées.

### Ajouté
- **La pochette s'envole** : un clic sur une playlist, un album ou un artiste fait grandir sa pochette jusqu'en haut de la page qui s'ouvre.
- **Le titre glisse dans le bon sens** : vers la gauche pour la chanson suivante, vers la droite pour la précédente.
- **Visualiseur plein écran** : des barres ou une onde bougent avec le vrai son, derrière les paroles, aux couleurs de la pochette. Bouton à côté de « … » en plein écran, ou touche `V`. Il marche avec la musique jouée sur ce PC et s'arrête en pause et en mode éco.
- **Fond des pages** : uni, pochette floutée du titre en cours, ou une image à vous (Paramètres → Apparence). L'image choisie est copiée en plus petit ; l'original n'est jamais modifié.
- **Minuteur en douceur** : la musique baisse pendant les 30 dernières secondes avant la pause, puis retrouve son volume à la lecture suivante (lecteur intégré).
- **Mini-lecteur** : il prend la couleur de la pochette, la phrase chantée se remplit au fil du chant, et une phrase trop longue défile au lieu d'être coupée.
- Les transitions durent environ un quart de seconde et se coupent en mode éco, ou si Windows demande moins d'animations.

### Corrigé
- **Couleur de la pochette** : en mini-lecteur et en plein écran, l'app ne la redemandait pas quand la première lecture échouait.

## 0.23.0 — 2 janvier 2027

### Ajouté
- **Clic droit sur une phrase des paroles** : la répéter en boucle, la copier, ou dire « cette phrase commence maintenant » pour recaler toute la chanson d'un coup.
- **Au clavier, en plein écran** : `↑` et `↓` passent d'une phrase à l'autre, `C` recale les paroles sur la phrase la plus proche.
- **Paroles centrées** : dans le menu « … » des paroles, pour le panneau et le plein écran.

### Amélioré
- **Paroles du titre suivant déjà prêtes** : l'app les cherche pendant les 20 dernières secondes de la chanson en cours.
- **Plus de chansons synchronisées** : quand la source n'a que le texte, l'app prend les temps d'une autre transcription de LRCLIB, si les paroles et la durée correspondent.
- **Moins de travail pour le PC** : la phrase chantée se dessine en une seule fois, les lignes hors de l'écran ne sont plus dessinées, et l'app attend sans rien redessiner pendant une syllabe tenue. En plein écran, le fond et les paroles partagent leurs images au lieu d'en demander chacun de leur côté.
- **Remplissage plus doux** : la lumière glisse d'une lettre à l'autre au lieu d'avancer par petits crans.
- **Boucle A-B** : elle revient au point A pile au point B, au lieu d'un quart de seconde trop tard.
- **Interface plus soignée** : titres mieux espacés dans la file d'attente, nombres d'écoutes alignés sur la page d'un artiste, accueil sans case vide, filtres de la bibliothèque qui s'effacent en douceur sous la flèche.
- **Textes en français** : vouvoiement et apostrophes partout pareils dans le studio son et les paroles.

### Corrigé
- **Trait d'union** : il était trop large et faisait lire « après - midi » au lieu de « après-midi », dans toute l'app.
- **Pastille de l'appareil en cours** : son texte touchait le bord droit.
- **Mini-lecteur** : il pouvait montrer les paroles de la chanson précédente, ou aucune tant que le panneau des paroles n'avait pas été ouvert.
- **Arabe et hébreu** : les syllabes se remplissaient dans le mauvais ordre. Les lignes sont maintenant alignées à droite.
- **Vitesse de lecture** : à 2×, la phrase suivante pouvait s'allumer en retard.

## 0.22.0 — 31 décembre 2026

### Ajouté
- **Studio son** : dans le menu « … » du lecteur ou avec `Ctrl+K`. Trois pages : une table de mixage, des cartes d’ambiance et les réglages fins, chacun avec une explication. Il marche avec le lecteur intégré, pour la musique jouée sur ce PC.
  - Voix, basse, batterie et autres instruments ont chacun leur niveau, un bouton pour les couper et un pour les écouter seuls.
  - Huit réglages prêts : karaoké, voix seule, voix claire, sans batterie, sans basse, batterie et basse, gros rythme, original.
  - Neuf ambiances : ralenti et écho, nightcore, concert, nuit, lo-fi, son qui tourne, casque, grosses basses, aucun effet.
  - À régler soi-même : basses renforcées, clarté, largeur stéréo, réverbération, mode nuit, chaleur, son étouffé, son qui tourne, confort au casque et hauteur de la musique.
  - Il s’allume et s’éteint en fondu, sans couper la musique.
  - La séparation se fait en direct et reste approximative : il reste un peu de chaque instrument dans les autres.
- **Mode karaoké** : un bouton dans le grand lecteur, ou la touche `K`. La voix baisse, les paroles passent en grand, la phrase à chanter prend une couleur et trois points comptent avant qu'elle commence. Le niveau de la voix guide et la tonalité se règlent.
- **Traduction des paroles** : sous chaque phrase, en 15 langues, avec la touche `T` ou le menu du grand lecteur. Les paroles sont envoyées à MyMemory pour être traduites, puis gardées sur le PC. Le service gratuit a une limite par jour.
- **Titre suivant** : une carte l'annonce à la fin de la chanson en plein écran, et un fin trait montre l'avancée.
- **Décalage pour toutes les chansons**, en plus de celui de chaque titre.
- **Nouveau logo** : un S lumineux, du vert au violet, sur fond nuit.

### Amélioré
- **Syllabes au bon moment** : quand LRCLIB connaît le moment exact de chaque mot, l'app le suit. Sinon elle l'estime, avec le rythme de la chanson, les « e » muets, les voyelles tenues et les respirations.
- **Plus d'écritures** : cyrillique, grec, japonais, et arabe ou hébreu qui se remplissent de droite à gauche.
- **Grand lecteur** : couleurs de fond plus vives, passage en fondu d'une pochette à l'autre, halo plus doux, bord de remplissage adouci, et points de départ pendant l'introduction.

### Corrigé
- **Paroles en avance sur le son** : elles suivaient la musique décodée, environ 0,3 s avant qu'on l'entende. Elles suivent maintenant ce qu'on entend.
- **Phrase qui traîne pendant un solo** : la dernière phrase se remplissait pendant tout le passage sans paroles. Elle se termine maintenant au bon moment.
- Le décalage écrit dans certaines paroles est respecté, et un temps invalide ne ferme plus l'app.

## 0.21.0 — 31 décembre 2026

### Ajouté
- **Nouveau grand lecteur animé** : le fond reprend les couleurs de la pochette et bouge doucement avec la musique, la pochette recule sur pause et revient à la lecture.
- **Paroles en grand** : un bouton dans le grand lecteur donne tout l'écran aux paroles. À côté de la pochette, elles sont aussi nettement plus grosses.
- **Pensé pour la télé** : la taille suit celle de l'écran ; la barre du bas, les boutons et la souris se cachent après 4 secondes sans rien toucher ; sous Windows, l'écran ne s'éteint pas pendant la lecture.

### Amélioré
- **Profondeur des paroles** : la phrase chantée porte une légère lueur, les lignes s'estompent selon leur distance, s'éclairent au survol, et trois points se remplissent pendant les passages sans paroles.
- **Mode éco** : aucune de ces animations.

## 0.20.4 — 28 décembre 2026

### Corrigé
- **Musique qui s'arrête juste après être repartie** : si Soloist remet le titre à 0:00 en pause quelques secondes après la relance, l'app le relance une deuxième fois.

## 0.20.3 — 28 décembre 2026

### Amélioré
- **Page de recherche** : elle n'est plus vide. Sous tes recherches récentes, tu retrouves tes dernières playlists et tes derniers albums, les titres que tu as écoutés et tes artistes préférés.
- **Recherches récentes** : une lettre seule ou un signe tapé par erreur n'y est plus gardé. Les anciens partent à ta prochaine recherche.

## 0.20.2 — 28 décembre 2026

### Corrigé
- **Musique qui s'arrête entre deux titres** : avec Soloist, la musique pouvait rester en pause au début du titre suivant. Elle repart maintenant toute seule si « Lecture automatique » est activée.
- Le minuteur « à la fin du titre » n'est plus oublié quand le titre suivant met du temps à charger.

## 0.20.1 — 27 décembre 2026

### Amélioré
- **Rond de chargement** : redessiné, il tourne au rythme de ton écran au lieu de sauter 10 fois par seconde. Il ne se fige plus quand tu cliques sur une autre fenêtre.
- **File d'attente** : « En cours de lecture » devient une carte à la couleur de la pochette, avec une pochette plus grande et l'avancée du titre.
- **Petites barres du titre en cours** : elles bougent pendant la lecture, dans la file d'attente et dans les listes.
- **Pochettes** : elles arrivent en fondu au lieu d'apparaître d'un coup.
- **Pages en chargement** : les formes grises respirent doucement, pour voir que ça travaille.

### Corrigé
- Une page lente à s'ouvrir ne saute plus son animation d'arrivée.
- Le visualiseur garde son rythme quand une autre animation plus lente est à l'écran.

Le mode éco fige toutes ces animations.

## 0.20.0 — 27 décembre 2026

### Ajouté
- **Mode éco** : dans Paramètres → Apparence ou avec `Ctrl+K`. Plus d'animations ni de visualiseur, et moins d'images par seconde. La musique ne change pas.
- **Barre `Ctrl+K`** : elle comprend de nouvelles demandes.
  - « 1:30 » va à cet endroit du titre.
  - « vitesse 1,25 » change la vitesse (lecteur intégré).
  - « minuteur 23h30 » met en pause à cette heure, « minuteur 3 titres » après trois titres.
  - « eq rock » applique un préréglage de l'égaliseur (lecteur intégré).
  - « surprise » lance une playlist ou un album de ta bibliothèque au hasard.
  - Elle copie aussi le lien ou le nom du titre en cours, ouvre sa radio, son artiste ou son album, change de thème et enregistre la file d'attente comme playlist.
- **Son mono** : le même son dans les deux oreilles, avec `Ctrl+K` (lecteur intégré).
- **Minuteur** : pause après 3, 5 ou 10 titres, et « 10 minutes de plus » quand il tourne.
- **Touches 0 à 9** : elles vont de 0 % à 90 % du titre, y compris sur un clavier français.
- **Temps restant** : un clic sur la durée du titre l'affiche, dans la barre de lecture et le mini-lecteur.
- **Barre de progression** : le temps visé s'affiche sous la souris.
- **Mini-lecteur** : la molette règle le volume.
- **Raccourcis globaux** : aimer le titre, reculer et avancer de 10 s, même en jeu. Ils n'ont pas de touche au départ : choisis-les dans Paramètres → Lecture → Configurer les raccourcis.
- **Statistiques** : écoutes selon l'heure et le jour de la semaine, record de jours d'affilée, moyenne par jour actif et export de tout l'historique en CSV.

### Amélioré
- **Statistiques en fenêtre étroite** : les chiffres passent à la ligne au lieu de pousser la page hors de l'écran.
- **Processeur** : les raccourcis, le minuteur, la boucle A-B et la page Statistiques ne refont plus de travail à chaque image quand rien n'a changé.

## 0.19.9 — 24 décembre 2026

### Amélioré
- **Journal** : l'app y note la mémoire utilisée toutes les 20 minutes et l'étape en cause quand la fenêtre se bloque un instant. Ces mesures restent sur ton PC.

## 0.19.8 — 23 décembre 2026

### Corrigé
- **Lecture automatique** : le réglage est maintenant visible avec Soloist, dans Paramètres → Lecture. C'est lui qui fait repartir ta liste au début quand elle se termine.

## 0.19.7 — 23 décembre 2026

### Ajouté
- **Mélange espacé** : dans le menu « … » d'une playlist ou des Titres likés. Il espace les titres d'un même artiste et garde pour la fin ceux que tu viens d'écouter. L'aléatoire normal ne change pas, et ta playlist non plus.
- **Boutons de la barre de lecture au choix** : dans Paramètres → Apparence, tu gardes ou non le mini-lecteur, l'activité d'écoute, les paroles, la file d'attente et les appareils. Ceux que tu masques restent accessibles avec `Ctrl+K`.
- **Mode minimal** : plus de barre latérale, et seulement la lecture, le volume et le grand lecteur en bas. Tu retrouves tes réglages en le quittant.
- **Biographie des artistes** : un bouton sur la page de l'artiste affiche le début de son article Wikipédia, avec le lien. L'article est retrouvé grâce à l'identifiant Spotify, pas au nom, donc pas de confusion entre deux artistes. Rien n'est envoyé tant que tu ne cliques pas.
- **Importer une playlist** : dans « Créer une playlist », choisis un fichier M3U8, CSV, TXT ou JSON qui contient des liens Spotify, comme ceux que l'app exporte. Elle crée une nouvelle playlist et ne touche pas aux autres.
- **Statistiques comparées** : la page compare la période affichée à celle d'avant et compte les artistes que tu écoutes ici pour la première fois.

### Amélioré
- **Transitions** : les pages, la pochette et le titre passent en fondu. Si tu as désactivé les animations de Windows, tout change d'un coup.
- **Mémoire** : l'app garde moins de playlists, de pochettes et d'historique dont elle ne se sert plus.
- **Carte de paroles** : l'aperçu se redessine plus vite.
- **Vider les pochettes** : la fenêtre ne se fige plus pendant le nettoyage.
- **Français** : colonnes des listes, menu près de l'horloge, préréglages de l'égaliseur, tailles et messages d'erreur sont traduits.
- **Grands nombres** : ils s'écrivent comme dans ta langue, « 1 284 930 » en français.
- **Lisibilité** : les textes gris du thème sombre et les couleurs du thème clair ressortent mieux.
- **Clavier et lecteurs d'écran** : les curseurs de l'égaliseur se règlent avec les flèches, et les pochettes et tuiles ont un nom. Le repère de sélection se voit partout, et `Entrée` lance un épisode de podcast.

### Corrigé
- **Plantages** : « Titres oubliés » quand la liste raccourcit, et l'app lancée juste après le démarrage de Windows.
- **Fin de liste** : la musique repart aussi quand Soloist annonce le titre suivant juste avant de se mettre en pause. Un podcast terminé, lui, ne repart plus.
- **Gros ajouts** : Spotify n'accepte que 100 titres à la fois dans une playlist. Au-delà, l'app les envoie maintenant en plusieurs fois au lieu d'un seul envoi refusé.
- **Minuteur** : il ne se perd plus pendant le chargement d'un titre.
- **Surcouches** : une surcouche transparente (jeu, enregistrement) ne fige plus les animations.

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
