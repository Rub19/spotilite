# Reste à faire : publier la 0.23.0

Le code de la 0.23.0 est sur `main`. Ses tests passent sous Linux (1752, aucun échec) et le code Rust compile pour Windows, mais les tests n'ont pas encore tourné sous Windows. Les 0.21.0 et 0.22.0 n'ont pas été publiées : la 0.23.0 contient tout. Il manque seulement la version officielle, à publier depuis le PC qui a la clé de signature.

## Sur le PC qui a la clé

1. Vérifier que `private-key.hex` est bien dans le dossier `.spotilite-release` du compte Windows. Ne jamais l'envoyer ni l'ajouter au dépôt.
2. Récupérer le code, dans le dossier du projet :

   ```powershell
   git switch main
   git pull
   ```

3. Lancer les tests, et ne pas publier si l'un d'eux échoue :

   ```powershell
   cargo test --lib --features demo
   ```

4. Installer le module qui signe, s'il manque :

   ```powershell
   python -m pip install cryptography
   ```

5. Construire, signer et publier (la construction peut prendre plus de 20 minutes) :

   ```powershell
   python packaging/release.py --publish
   ```

6. Vérifier que la page des Releases montre la 0.23.0 avec trois fichiers : le `.zip`, `checksums.txt` et `checksums.txt.sig`.

## Ensuite

- [ ] Garder une copie de la clé dans un endroit sûr : sans elle, plus aucune mise à jour automatique.
- [ ] Sur le PC relié à la télé, vérifier que la version d'essai 0.22.0 passe bien à la 0.23.0 (mise à jour automatique, ou à la main si `spotilite-portable.txt` manque).
- [ ] Soloist reste bloqué sur « Connecting » depuis un ordinateur (bug côté Spotify, spotify/soloist#35). En attendant, utiliser le lecteur intégré, ou essayer l'association depuis un téléphone.
- [ ] Supprimer ce fichier une fois tout fait.
