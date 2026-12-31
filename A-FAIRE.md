# Reste à faire : publier la 0.22.0

Le code de la 0.22.0 est sur `main` et ses tests passent (1691, aucun échec). La 0.21.0 n'a pas été publiée : la 0.22.0 contient tout. Il manque seulement la version officielle, à publier depuis le PC qui a la clé de signature.

## Sur le PC qui a la clé

1. Vérifier que `private-key.hex` est bien dans le dossier `.spotilite-release` du compte Windows. Ne jamais l'envoyer ni l'ajouter au dépôt.
2. Récupérer le code, dans le dossier du projet :

   ```powershell
   git switch main
   git pull
   ```

3. Installer le module qui signe, s'il manque :

   ```powershell
   python -m pip install cryptography
   ```

4. Construire, signer et publier (la construction peut prendre plus de 20 minutes) :

   ```powershell
   python packaging/release.py --publish
   ```

5. Vérifier que la page des Releases montre la 0.22.0 avec trois fichiers : le `.zip`, `checksums.txt` et `checksums.txt.sig`.

## Ensuite

- [ ] Garder une copie de la clé dans un endroit sûr : sans elle, plus aucune mise à jour automatique.
- [ ] Sur le PC relié à la télé, remplacer la version d'essai 0.22.0 par la version officielle (même numéro, donc pas de mise à jour automatique).
- [ ] Soloist reste bloqué sur « Connecting » depuis un ordinateur (bug côté Spotify, spotify/soloist#35). En attendant, utiliser le lecteur intégré, ou essayer l'association depuis un téléphone.
- [ ] Supprimer ce fichier une fois tout fait.
