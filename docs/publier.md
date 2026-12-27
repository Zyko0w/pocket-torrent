# Publier une version

Le code et les versions sont dans ce dépôt. Une nouvelle version sort **toute seule** quand son numéro change sur `main`.

## À chaque version

1. Changez le numéro dans `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` et `package.json`.
2. Ajoutez une section du même numéro en haut de `NOUVEAUTES.md`.
3. Envoyez sur `main` : GitHub teste, construit, signe et publie.

## Une seule fois : la clé

La clé est la même qu'avant ; en changer empêcherait les applications installées de se mettre à jour. Dans *Settings → Secrets and variables → Actions* :

| Secret | Valeur |
| --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY` | contenu de `%USERPROFILE%\.tauri\torrent-cloud.key` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | son mot de passe |

## Quitter l'ancien dépôt

Les versions jusqu'à la 0.6.0 cherchent leurs mises à jour dans `pocket-torrent-releases`. Pour les amener ici :

1. *Actions → Anciennes versions → Run workflow* recopie ici les versions 0.1.1 à 0.6.0.
2. Publiez la 0.6.1 dans ce dépôt.
3. Dans `pocket-torrent-releases`, créez une version `v0.6.1` avec **seulement** le fichier `latest.json` de celle-ci. Il pointe vers ce dépôt, et la signature reste valable.
4. Archivez l'ancien dépôt **sans le supprimer** : une application pas encore à jour y passera une dernière fois.
