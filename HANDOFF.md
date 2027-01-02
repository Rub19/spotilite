# Handoff : publier Spotilite 0.24.0 depuis l'autre PC

Ce fichier suffit pour finir le travail. Compte environ une heure, surtout de l'attente. Toutes les commandes se tapent dans **PowerShell**, une par une.

## Où on en est

| Étape | État |
| --- | --- |
| Code de la 0.24.0 | Fini, sur la branche `claude/amazing-franklin-yzgs8h` |
| Tests sous Linux | Passent tous |
| Fusion des dernières nouveautés dans `main` | **À faire** (étape 3) |
| Tests sous Windows | **À faire** (étape 4) |
| Essai avec un vrai compte Spotify | **À faire** (étape 5) |
| Signature et publication | **À faire** (étape 6) |

La dernière version en ligne est la 0.20.4. Les 0.21.0, 0.22.0 et 0.23.0 n'ont jamais été publiées : la 0.24.0 contient tout.

## Ce que contient la version

Par rapport à la 0.20.4, la dernière en ligne. Le détail est dans `CHANGELOG.md`.

| Version | L'essentiel |
| --- | --- |
| 0.21.0 | Grand lecteur animé, paroles en grand, taille adaptée à la télé |
| 0.22.0 | Studio son, karaoké, traduction des paroles, nouveau logo |
| 0.23.0 | Clic droit sur une phrase, paroles centrées, plus de chansons synchronisées, moins de dessin en plein écran, interface plus soignée |
| 0.24.0 | Pochette qui s'envole, visualiseur plein écran (`V`), fond des pages, mini-lecteur coloré, minuteur en douceur |

**Pas encore vérifié**, d'où les étapes 4 et 5 :
- rien n'a tourné sous Windows : le code Rust a seulement été compilé pour Windows depuis Linux, et le fichier audio C++ propre à Windows n'a pas été compilé ;
- rien n'a été essayé avec un vrai compte Spotify ni de vraies pochettes ;
- la baisse du volume du minuteur n'a pas été écoutée ;
- la fenêtre qui choisit « Mon image » n'a pas été ouverte.

## 1. La clé de signature

Sans elle, impossible de publier : les copies installées refusent tout ce qu'elle n'a pas signé. Vérifie qu'elle est sur ce PC :

```powershell
Test-Path "$HOME\.spotilite-release\private-key.hex"
```

- `True` : passe à l'étape 2.
- `False` : copie le dossier `.spotilite-release` depuis le PC qui l'a, **avec une clé USB**, dans `C:\Users\<ton nom>\`.

Ne l'envoie jamais par mail, par messagerie ou sur GitHub, et ne la colle dans aucune discussion. Ne crée pas une nouvelle clé : les copies déjà installées ne pourraient plus se mettre à jour.

## 2. Les outils (une seule fois)

Saute ceux que tu as déjà.

```powershell
winget install Git.Git
winget install GitHub.cli
winget install Rustlang.Rustup
winget install Python.Python.3.13
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

**Ferme puis rouvre PowerShell**, et termine par :

```powershell
python -m pip install cryptography
gh auth login
```

Pour `gh auth login`, choisis GitHub.com, HTTPS, puis la connexion par navigateur, avec le compte **Rub19**.

## 3. Récupérer le code et fusionner

Si le projet n'est pas encore sur ce PC :

```powershell
gh repo clone Rub19/spotilite C:\spotilite
```

Puis, dans le dossier du projet :

```powershell
cd C:\spotilite
git remote -v
```

La ligne `origin` doit montrer `Rub19/spotilite`. Si elle montre `crmne/spotifast`, c'est le projet d'origine : n'y envoie rien et refais un clone avec la commande ci-dessus, dans un autre dossier.

```powershell
git switch main
git pull
git merge --ff-only origin/claude/amazing-franklin-yzgs8h
git push origin main
```

Si le merge répond « Already up to date », c'est déjà fait.

## 4. Lancer les tests

Le chemin court évite l'erreur `LNK1104` de Windows. Il vaut pour cette fenêtre de PowerShell.

```powershell
$env:CARGO_TARGET_DIR = 'C:\sfbuild'
cargo test --lib --features demo
```

La dernière ligne doit dire `0 failed`. Sinon, **ne publie pas** et donne le message d'erreur à Claude.

## 5. Construire et essayer, sans rien publier

```powershell
python packaging/release.py
```

Cela peut prendre plus de 20 minutes. Le script vérifie aussi que la clé est la bonne. À la fin, il affiche `Ready in …`. Ferme Spotilite s'il est ouvert, puis lance la nouvelle version :

```powershell
C:\sfbuild\release\spotilite.exe
```

À essayer avec ton compte :

- [ ] Une chanson joue, et ses paroles suivent la musique.
- [ ] Clic droit sur une phrase : la répéter, la copier, puis « Cette phrase commence maintenant ».
- [ ] Plein écran (`F`) : `↑` et `↓` changent de phrase, `C` recale.
- [ ] Menu « … » des paroles : « Centrer les paroles ».
- [ ] Mini-lecteur (`Ctrl+M`) : il montre les paroles de la bonne chanson, même après un changement de titre.
- [ ] Mini-lecteur : il prend la couleur de la pochette et la phrase chantée se remplit.
- [ ] Plein écran : `V` fait bouger des barres, puis une onde, avec le son.
- [ ] Paramètres → Apparence → « Fond des pages » : « Pochette floutée », puis « Mon image » avec une photo de ton téléphone.
- [ ] Clic sur une playlist : sa pochette grandit jusqu'en haut de la page.
- [ ] Minuteur de 15 minutes : la musique baisse pendant les 30 dernières secondes, puis le volume revient quand tu relances la lecture.
- [ ] Accueil, page d'un artiste, file d'attente et statistiques : rien de coupé ni de décalé.

## 6. Publier

```powershell
python packaging/release.py --publish
```

La construction est déjà faite, donc c'est plus rapide. Vérifie ensuite :

```powershell
gh release view v0.24.0 --repo Rub19/spotilite
```

Il doit y avoir trois fichiers : le `.zip`, `checksums.txt` et `checksums.txt.sig`.

## Si ça bloque

| Message | Solution |
| --- | --- |
| `LNK1104` | Refais `$env:CARGO_TARGET_DIR = 'C:\sfbuild'` et ferme Spotilite |
| `link.exe not found` | Les outils C++ de Visual Studio manquent (étape 2) |
| `No module named 'cryptography'` | `python -m pip install cryptography` |
| `private key does not match` | Ce n'est pas la bonne clé : reprends celle de l'autre PC |
| `Commit your changes first` | `git status` montre les fichiers modifiés. N'efface rien sans savoir ce que c'est |
| `Not possible to fast-forward` | `main` a changé entre-temps : demande à Claude de fusionner |
| `gh` refuse l'accès | `gh auth login`, avec le compte Rub19 |

## Après la publication

- [ ] Garder une copie de la clé dans un endroit sûr : sans elle, plus aucune mise à jour automatique.
- [ ] Sur le PC relié à la télé, vérifier que la version d'essai 0.22.0 passe bien à la 0.24.0 (mise à jour automatique, ou à la main si `spotilite-portable.txt` manque).
- [ ] Soloist reste bloqué sur « Connecting » depuis un ordinateur (bug côté Spotify, spotify/soloist#35). En attendant, utiliser le lecteur intégré, ou essayer l'association depuis un téléphone.
- [ ] Supprimer ce fichier une fois tout fait.

## Idées pour la suite

Rien n'est commencé. Par ordre de préférence :
1. Corriger d'abord ce que l'essai sous Windows aura montré.
2. Mesurer la mémoire et le processeur sur la version finale, sous Windows : les mesures faites jusqu'ici viennent d'une version non optimisée.
3. Réglages du visualiseur : force et hauteur des barres, si elles gênent la lecture ou se voient trop peu.
4. Minuteur en douceur avec Soloist : il ne marche qu'avec le lecteur intégré.

Le choix des boutons de la barre de lecture existe déjà (Paramètres → Apparence).

## Pour le Claude qui prend la suite

Lis `REPRISE.md` d'abord : il donne les règles du projet et ce que veut l'utilisateur. Le détail de cette version est dans `CHANGELOG.md`.

- Branche `claude/amazing-franklin-yzgs8h` : tout le code de la 0.24.0. `claude/transitions-pages-morceaux` contient la même chose et peut être ignorée.
- Fichiers des nouveautés : `src/ui/flight.rs` (envol des pochettes), `src/page_background.rs` (fond des pages), `fullscreen_visualizer` dans `src/ui/player_bar.rs`, `sung_line` dans `src/ui/lyrics.rs` (phrase du mini-lecteur), `sleep_gain` dans `src/sink.rs` (minuteur).
- Captures sans compte : `cargo run --features demo -- --demo --demo-show lyrics-fullscreen-view,fullscreen-spectrum`. Autres écrans : `page-cover`, `page-picture`, `lyrics,mini`, `settings-appearance`, et `light` pour le thème clair.
- Tout texte affiché passe par `gettext`, avec son entrée dans `assets/i18n/fr.po` et `assets/i18n/spotifast.pot`.
- Ne jamais commiter la clé de signature, ni publier sans l'accord de l'utilisateur.
