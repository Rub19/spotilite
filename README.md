<!-- ░░ HEADER ░░ -->
<div align="center">
  <img src="https://capsule-render.vercel.app/api?type=waving&color=0:0d1117,50:1ED760,100:0d1117&height=110&section=header" width="100%" />

  <h1>Spotilite</h1>
  <p><strong>Client Spotify natif pour Windows, léger et rapide, écrit en Rust</strong></p>

  <img src="https://readme-typing-svg.demolab.com?font=JetBrains+Mono&size=14&pause=1400&color=1ED760&center=true&vCenter=true&width=480&lines=Natif+en+Rust%2C+sans+navigateur+embarque;Paroles+%7C+Egaliseur+%7C+Mini-lecteur+%7C+Wrapped;Raccourcis+globaux%2C+meme+en+jeu" alt="Spotilite" />

  <br/><br/>

  <p>
    <a href="https://github.com/Rub19/spotilite/releases">
      <img src="https://img.shields.io/badge/Releases-Télécharger-0d1117?style=for-the-badge&logo=github&logoColor=1ED760&labelColor=161b22" alt="Releases" />
    </a>
    <img src="https://img.shields.io/badge/Windows-10%20%2F%2011-0d1117?style=for-the-badge&logo=windows&logoColor=1ED760&labelColor=161b22" alt="Windows" />
    <img src="https://img.shields.io/badge/Rust-egui%20%2B%20librespot-0d1117?style=for-the-badge&logo=rust&logoColor=1ED760&labelColor=161b22" alt="Rust" />
    <img src="https://img.shields.io/badge/Licence-MIT-0d1117?style=for-the-badge&logo=opensourceinitiative&logoColor=1ED760&labelColor=161b22" alt="Licence MIT" />
  </p>

  <p>
    <img src="https://skillicons.dev/icons?i=rust,windows,python" alt="Stack" />
  </p>

  <img src="docs/captures/accueil.jpg" alt="L'accueil de Spotilite" width="860" />
</div>

<br/>

## Installation et mise à jour

1. Télécharge `spotilite-vX.Y.Z-x86_64-pc-windows-msvc.zip` depuis les [Releases](https://github.com/Rub19/spotilite/releases/latest).
2. Décompresse le dossier où tu veux et garde `spotilite-portable.txt` à côté de l'exécutable.
3. Lance `spotilite.exe`. Il te guide pour créer ta clé Spotify gratuite (**Client ID**, environ deux minutes), puis connecte-toi dans ton navigateur.

Ensuite, plus rien à télécharger à la main : Spotilite repère les nouvelles versions et les installe. Chaque version est signée, et une version dont la signature n'est pas la bonne est refusée. Les nouveautés de chaque version sont dans le [changelog](CHANGELOG.md).

> Windows peut afficher « Windows a protégé votre ordinateur » : clique sur **Informations complémentaires → Exécuter quand même**. L'écoute demande un compte **Spotify Premium**.

<br/>

## Fonctionnalités

| Module | Ce que ça fait |
| :--- | :--- |
| **Lecture** | Lecteur intégré ou Spotify Soloist, contrôle des autres appareils Spotify Connect, boucle A-B sur un passage, minuteur de sommeil |
| **Audio** *(lecteur intégré)* | Fondu enchaîné de 2 à 12 s, vitesse de 0,5× à 2× sans changer la hauteur, pause automatique quand le casque se débranche |
| **Égaliseur** | 10 bandes, préréglages prêts à l'emploi (basses, aigus, voix…), tes propres préréglages, balance et mono |
| **Paroles** | Synchronisées ou en lecture libre, décalage réglable par titre, copie en un clic, plein écran, carte de paroles à partager en image |
| **Mini-lecteur** | Petite fenêtre toujours au premier plan, avec la pochette et la ligne chantée |
| **Raccourcis** | Tous personnalisables, plus des raccourcis globaux qui marchent en jeu |
| **Playlists** | Export en M3U8, CSV, TXT ou JSON, recherche des doublons, retour au titre en cours |
| **Statistiques** | Titres, artistes et albums favoris, Wrapped du mois, de l'année ou d'une période libre, export en image |
| **Activité d'écoute** | Ce que tes amis écoutent, comme sur mobile |
| **Apparence** | Studio de thèmes, import et export, couleur tirée de la pochette |
| **Windows** | Zone de notification avec tes playlists récentes, notification au changement de titre, démarrage avec l'ordinateur |

<div align="center">
  <br/>
  <img src="docs/captures/statistiques.jpg" alt="La page Statistiques" width="860" />
  <br/><br/>
  <img src="docs/captures/mini-lecteur.png" alt="Le mini-lecteur" width="390" />
</div>

<br/>

## Utilisation

| Action | Raccourci par défaut |
| :--- | :--- |
| Lecture / pause | `Espace`, ou `Ctrl+Alt+Espace` depuis n'importe où |
| Titre précédent / suivant | `Ctrl+←` / `Ctrl+→`, ou `Ctrl+Alt+←` / `Ctrl+Alt+→` depuis n'importe où |
| Volume | `Ctrl+↑` / `Ctrl+↓`, ou `Ctrl+Alt+↑` / `Ctrl+Alt+↓` depuis n'importe où |
| Reculer / avancer de 10 s | `Maj+←` / `Maj+→` |
| Aller de 0 % à 90 % du titre | `0` à `9` |
| Barre de commandes : tout lancer par son nom | `Ctrl+K` |
| Mini-lecteur | `Ctrl+M`, ou l'icône de la barre de lecture |
| Paroles, grand lecteur | `L`, `F`, ou un clic sur la pochette en cours |
| Aimer le titre en cours | `B` |
| Voir et changer les raccourcis | Paramètres → Lecture → **Configurer les raccourcis** |

<br/>

## Données et vie privée

- **Réglages et historique** : ils restent sur ton PC, dans `%APPDATA%\paolino\spotifast` et `%LOCALAPPDATA%\paolino\spotifast` (les noms d'origine de Spotifast).
- **Connexion** : elle se fait sur la page de Spotify et reste dans le coffre d'identifiants de Windows quand il est disponible. Spotilite ne voit jamais ton mot de passe.
- **Statistiques** : elles sont calculées sur ton PC, à partir de ce que tu y écoutes.
- **Export des réglages** : le mot de passe du proxy n'y figure jamais.

> Ne partage pas ces dossiers : ils contiennent ton historique et tes réglages.

<br/>

## Compiler depuis les sources

Il faut [Rust](https://rustup.rs) et les outils de build C++ de Visual Studio. Le chemin court évite l'erreur `LNK1104` de Windows.

```powershell
$env:CARGO_TARGET_DIR = 'C:\sfbuild'
cargo run --release --locked
```

```powershell
cargo test --features demo
```

<br/>

## Structure du dépôt

| Dossier ou fichier | Rôle |
| :--- | :--- |
| `src/app.rs`, `src/backend.rs` | État de l'application, réseau et tâches de fond |
| `src/ui/` | Interface : pages, barre de lecture, mini-lecteur, dialogues |
| `src/player.rs`, `src/sink.rs`, `src/eq.rs` | Lecteur intégré, sortie audio, égaliseur |
| `src/soloist/` | Pilotage de Spotify Soloist |
| `src/stats.rs`, `src/wrapped_poster.rs` | Statistiques et image Wrapped |
| `src/hotkeys.rs`, `src/win_notify.rs` | Raccourcis globaux et notifications Windows |
| `assets/i18n/` | Traductions |
| `packaging/release.py` | Construction, signature et publication d'une version |

<br/>

## Crédits et licence

Spotilite est un fork de [Spotifast](https://github.com/crmne/spotifast), © Carmine Paolino. Les deux projets sont sous [licence MIT](LICENSE).

---

*Spotilite n'est ni affilié ni approuvé par Spotify. Spotify est une marque de Spotify AB.*

<!-- ░░ FOOTER ░░ -->
<div align="center">
  <br/>
  <img src="https://capsule-render.vercel.app/api?type=waving&color=0:0d1117,50:1ED760,100:0d1117&height=80&section=footer" width="100%" />
</div>
