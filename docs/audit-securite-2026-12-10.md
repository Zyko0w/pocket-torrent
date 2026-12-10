# Audit de sécurité — 10/12/2026 (Pocket Torrent 0.5.3)

## Résumé

Portée : ce qui a changé depuis l'audit du 25/09 (0.2.2), surtout l'**envoi en ligne** (GoFile,
VikingFile, storage.to, hébergeurs personnalisés, archive zip), et un nouveau passage sur
l'interface, les commandes IPC, les suppressions de fichiers et la chaîne d'approvisionnement.
Méthode : skills `security-best-practices` (guides React et front web), `security-and-hardening`
(modèle de menace, STRIDE, chemins des suppressions, chaîne d'approvisionnement) et
`security-review` ; `npm audit`, `npm audit signatures`, `cargo audit`.

- **Corrigé** : une fuite de clé d'API d'hébergeur personnalisé par redirection (moyenne) et
  25 failles connues dans les dépendances (20 Rust, 5 npm). `cargo audit` et `npm audit` : 0,
  sans aucune exception.
- **Accepté et documenté** : un risque NTLM qui suppose une action visible de l'utilisateur,
  `style-src 'unsafe-inline'` dans la CSP.
- Aucune faille critique ni élevée exploitable trouvée.

Relancer : `cargo test --lib` (src-tauri), `npm test`, `cargo audit` (src-tauri), `npm audit`.

## Frontières de confiance (modèle de menace)

| Frontière | Données non fiables | Défense vérifiée |
| --- | --- | --- |
| Hébergeurs de fichiers → app | Réponses, liens, codes HTTP, redirections | Lien HTTPS seulement (`hosts/http.rs:120`), copié jamais ouvert ; réponse bornée à 1 Mio ; redirections limitées au même site (n° 1) |
| Interface → cœur Rust (IPC, 61 commandes) | Chemins, liens, réglages | Réglages validés (`settings/mod.rs:205`, hébergeurs : `settings/upload.rs:110`) ; exports en .json/.log/.txt ; suppressions confinées (voir plus bas) |
| Utilisateur → réglages | Adresse et en-têtes d'un hébergeur personnalisé | HTTPS obligatoire, sans caractère de contrôle ni guillemet, longueurs bornées ; en-têtes analysés avant d'être rangés |
| Torrents, pairs, DHT, trackers, flux RSS | Tout | Audits du 24/09 et du 25/09, `pentest/run.ps1` |

## Corrigé

| N° | Gravité | Problème | Correctif | Test |
| --- | --- | --- | --- | --- |
| 1 | Moyenne | **Clé d'API d'un hébergeur personnalisé transmise à un autre site.** `reqwest` suit les redirections, et en changeant de site il ne retire que `Authorization` et `Cookie`. Un en-tête choisi par l'utilisateur (« X-Api-Key: … ») partait vers le site de la redirection, même en `http://` lisible par tous : au bouton « Tester » (GET), et à l'envoi si le service répondait 301, 302 ou 303 (requête rejouée en GET). | Pour les hébergeurs personnalisés, une redirection n'est suivie que sur le même site (schéma, nom, port) : `same_site_redirects` (`hosts/http.rs:141`), `Network::same_site_client` (`direct.rs:102`). Le client est choisi par `Host::client` (`hosts/mod.rs:152`) pour le test, l'envoi et la suppression. | `hosts::custom::tests::api_key_does_not_follow_a_redirect_to_another_site` (`custom.rs:386`). **Contre-test** : sans le correctif, l'autre site reçoit la clé. `redirect_on_the_same_site_is_still_followed` (`:403`) : rien de cassé. |
| 2 | Moyenne (dépendances) | `cargo audit` : 20 avis. Notamment `rustls` (secrets TLS visibles par `Debug`, retour au chiffrement classique), `rustls-webpki` (certificats intermédiaires retirés de la confiance acceptés quand même), `serde_json` (débordement de pile sur une entrée hostile), `url`, `quinn-proto`, `quinn-udp`, `cookie`, `webpki-root-certs` ; `tokio` et `rustix` « unsound » ; `serde` et d'autres retirés par leurs auteurs. | Mises à jour de correctif compatibles (`Cargo.lock`). `zip` : voir n° 5. | `cargo audit` : 0. |
| 3 | Faible (développement) | `npm audit` : 5 avis (3 élevés) dans Vite, Vitest, undici et source-map-js. Ce sont des **outils de développement** : l'app livrée n'embarque que le résultat compilé. | `npm audit fix` (sans `--force`, versions majeures inchangées). | `npm audit` : 0. |
| 4 | Faible (CI) | La CI lance `cargo audit`, qui échoue sur tout avis non corrigé : les avis `zip` (n° 5) l'auraient gardée rouge. | Exceptions d'abord listées avec leur raison (`src-tauri/.cargo/audit.toml`), puis retirées une fois `zip` corrigé. | `cargo audit` sort avec le code 0, sans exception. |
| 5 | Faible | `zip` 4.x : 6 avis (RUSTSEC-2026-0367, -0368, -0369, -0429, -0545, -0548), tous sur l'**ouverture** d'archives (l'app ne fait qu'en écrire ; le module de mise à jour n'ouvre que des fichiers signés). Version imposée par `tauri-plugin-updater` 2.12, et bloquée par `rust-version = "1.88"` qui retenait 17 bibliothèques, dont tout Tauri. | `rust-version` relevé à 1.95 ; Tauri 2.13 et `tauri-plugin-updater` 2.14.1 (qui passe à `zip` 9) ; `zip` 9.9 pour l'app ; `windows`, `webview2-com` et `tauri-winrt-notification` alignés sur Tauri (une seule copie de chacun). | `archive::tests::archive_keeps_folders_and_contents` ; `cargo audit` : 0. |

## Risques acceptés

| N° | Gravité | Risque | Pourquoi il est accepté |
| --- | --- | --- | --- |
| 6 | Faible | **Chemin réseau dans la zone d'ajout.** `engine/add.rs:48` et `manager/add.rs:77` testent `Path::new(link).is_file()` : un chemin `\\serveur\partage\x.torrent` collé puis ajouté fait se connecter Windows en SMB à ce serveur, qui reçoit l'empreinte NTLM de la session. | Il faut une action visible de l'utilisateur : coller le chemin puis cliquer sur « Ajouter », ou ouvrir un .torrent depuis un partage. Aucune page web ne peut le déclencher, car le gestionnaire de liens ne reçoit que `magnet:`. Le sélecteur de fichiers passe par la même commande : refuser ces chemins empêcherait d'ajouter un .torrent posé sur un NAS. Les **listes importées**, dont le contenu n'est pas visible, les refusent déjà (`transfer.rs:20`). Piste si besoin : refuser `\\` seulement pour le texte collé, en séparant côté interface les chemins choisis dans le sélecteur. |
| 7 | Faible | CSP : `style-src 'self' 'unsafe-inline'` (`tauri.conf.json:28`). | Il ne protège que des styles injectés : les scripts restent limités à `'self'`, sans `unsafe-eval`. Le retirer demande de vérifier l'interface entière dans WebView2 (styles posés par React, par Tauri et par les bibliothèques) : à faire lors d'un prochain passage sur l'interface, pas à l'aveugle. |
| 8 | Info | `cargo audit` : 4 avertissements « non maintenu » (`chrono`, `zbus_names`, `zvariant`, `zvariant_derive`) ; 11 avant la mise à jour de Tauri. | Signalements de maintenance, pas des failles ; `zbus` et `zvariant` ne servent que sous Linux. À revoir avec les prochaines versions de Tauri. |

## Vérifié, résiste

- **Interface** (guides REACT-XSS, REACT-DOM, REACT-URL, JS-XSS, JS-STORAGE) : aucun
  `dangerouslySetInnerHTML`, `innerHTML`, `eval`, `new Function`, `window.open` ni navigation
  construite à partir de données. Les liens de partage sont copiés, jamais ouverts. Le
  `localStorage` ne garde que deux préférences d'affichage (tri, mode avancé). Pas de source
  maps en production.
- **Secrets** : clés et jetons dans le Gestionnaire d'identification de Windows ; l'interface ne
  reçoit que « enregistré : oui ou non » (`prefs.rs:6`). En-têtes marqués sensibles et analysés
  avant d'être rangés (`prefs.rs:35`), effacés avec leur hébergeur ; erreurs réseau sans l'adresse
  (signée) de l'envoi.
- **Envoi en ligne** : le client réseau de l'app est relié au VPN ; VPN coupé, rien ne sort. Le
  zip est écrit hors du runtime, l'espace disque vérifié avant, et il est effacé dans tous les cas.
- **Suppressions** (`security-and-hardening` : opérations destructives sur des chemins venant de
  données) : `safe_remove` (`delivery.rs:299`) n'efface que sous un dossier de téléchargement,
  jamais le dossier lui-même, et refuse `..`. `remove_torrent_file` (`actions.rs:384`) n'efface
  qu'un `.torrent`, jamais un flux NTFS caché. Un lien symbolique est effacé seul : Rust ne suit
  pas les liens en effaçant.
- **Permissions Tauri** : `core:default`, ouvrir et enregistrer un fichier, mise à jour,
  redémarrage. Ni système de fichiers ni shell exposés à l'interface.
- **Chaîne d'approvisionnement** : `npm ci` en CI, droits en lecture seule, actions GitHub figées
  sur un commit précis ; 156 paquets npm avec signature vérifiée ; seuls `esbuild` et `fsevents`
  lancent un script d'installation (attendus) ; `cargo audit` dans la CI.
