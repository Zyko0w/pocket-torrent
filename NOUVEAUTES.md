# Nouveautés

La section de la version courante est affichée dans l'application au moment de la mise à jour.

## À venir

- Pocket Torrent sur Android : même moteur, magnets et fichiers `.torrent`, téléchargement écran éteint, Wi-Fi seulement par défaut.

## 0.7.0

- Sécurité : un lien magnet ou un fichier .torrent piégé ne peut plus atteindre ta box ni ton réseau local.
- Les fichiers téléchargés sont marqués « venus d'Internet » : Windows et Office les vérifient avant de les ouvrir.
- Étiquettes sur les torrents, avec un filtre dans la liste.
- Renommer un fichier sans arrêter le partage, ajouter ou retirer des trackers.
- Limites de ratio et de durée propres à chaque torrent, téléchargement dans l'ordre, super-partage.
- Correctifs : une pause ou un arrêt pouvait faire retélécharger jusqu'à 16 Mo, et la limite de ratio repartait de zéro après un redémarrage.
- Correctifs : reprises, flux RSS et envois en ligne plus fiables.

## 0.6.1

- Le code et les versions sont réunis dans un seul dépôt GitHub : les prochaines mises à jour viendront de là.

## 0.6.0

- Création de torrents : bouton « Créer » dans la zone d'ajout, à partir d'un fichier ou d'un dossier. Le torrent
  est partagé tout de suite ; son lien magnet se copie et son fichier `.torrent` s'enregistre (public ou privé,
  trackers au choix). Tes fichiers restent où ils sont : l'application ne les déplace ni ne les efface jamais.
- « Enregistrer le fichier .torrent… » dans le menu ⋯ de chaque torrent.
- Envoi en ligne plus rapide : le zip est préparé sans compression (à la vitesse d'une copie), et les envois vers
  storage.to et VikingFile partent en plusieurs morceaux à la fois. Durée et débit de chaque envoi dans le journal.
- Interface plus légère : les barres de progression n'occupent plus le processeur, même avec beaucoup de
  téléchargements en cours.
- Correctifs : une clé d'API d'hébergeur personnalisé n'est plus transmise à un autre site en cas de redirection ;
  un torrent dont le déplacement vers le dossier final est refusé ne reste plus affiché incomplet.
- Moteur torrent, Tauri et dépendances mis à jour : failles connues corrigées.

## 0.5.3

- Envoi en ligne d'un dossier de plusieurs fichiers : tout est mis dans un seul zip avant l'envoi (un seul lien,
  dossiers gardés). Un programme seul (.exe…) part aussi dans un zip : storage.to refuse les exécutables.
- Envoi trop gros pour le service choisi (plus de 25 Go pour storage.to) : refusé avec « choisis un autre
  hébergeur », vérifié dans la fenêtre d'envoi à chaque choix de service.

## 0.5.2

- Envoi en ligne refusé par storage.to : la raison donnée par le service est affichée, au lieu de
  « réponse de storage.to illisible ».
- Un téléchargement terminé reste dans « Terminés » pendant son envoi en ligne et après un échec ;
  l'envoi peut y être relancé (« Réessayer », ou « Envoyer en ligne… » pour changer de service ou de réglages).

## 0.5.1

- Vitesse au démarrage d'un torrent : elle n'alterne plus entre ~39 Ko/s et 0 quand les premières données
  arrivent au compte-gouttes. Mesurée sur une seconde à débit normal, sur quelques secondes quand il est
  très faible ; le temps restant est plus stable aussi.

## 0.5.0

- Mise en ligne sur d'autres services que storage.to : GoFile (un dossier et un seul lien par
  téléchargement) et VikingFile (un lien par fichier), avec compte facultatif. Le service se choisit
  dans Réglages › Envoi en ligne, ou à chaque envoi depuis le menu ⋯.
- Hébergeurs personnalisés : n'importe quel service qui accepte un envoi par formulaire ou en PUT et
  renvoie un lien, à configurer à la main, depuis un modèle (catbox.moe, litterbox, 0x0.st) ou en
  important un fichier `.sxcu` de ShareX. Les clés d'API sont rangées dans le Gestionnaire
  d'identification de Windows.
- Zone d'ajout : « Enregistrer sur ce PC » et « Mettre en ligne une fois fini » remplacent
  « Garder sur le PC » et « Envoyer sur storage.to ».

## 0.4.3

- Bouton « Copier le lien storage.to » sur la ligne d'un téléchargement envoyé (lien du dossier complet
  s'il y en a un, sinon du fichier ; désactivé une fois le lien expiré).
- Fenêtre d'envoi sur storage.to : les listes (durée de vie, nombre de téléchargements) s'ouvraient
  derrière la fenêtre et ne pouvaient pas être utilisées.

## 0.4.2

- Envoi sur storage.to à la demande : menu ⋯ d'un téléchargement terminé, avec durée de vie du lien,
  effacement après N téléchargements et, en option, effacement des fichiers du PC.
- Nouveau réglage storage.to : effacement des fichiers en ligne après N téléchargements.

## 0.4.1

- Notifications : elles ne s'affichaient pas (application non déclarée à Windows). Le bouton de test
  indique désormais pourquoi une notification ne peut pas s'afficher.
- Double-clic sur un fichier `.torrent` : association rétablie, fenêtre affichée au premier plan,
  fichier transmis même pendant le démarrage.
- Analyse Microsoft Defender : résultat affiché sous chaque téléchargement terminé, bouton de test.

## 0.4.0

| Ajouté | Retiré |
| --- | --- |
| Proxy SOCKS5 | Lecture pendant le téléchargement (bouton « Lire ») |
| Dossier des téléchargements en cours | |
| Filtres RSS en expressions régulières | |
| Perçage de NAT (BEP 55), fin de partie, BEP 40 et 42 | |

Sécurité : audit et test d'intrusion complets ; une dizaine de failles corrigées, dont deux sérieuses
(un paquet réseau pouvait arrêter la DHT ; un fichier de réglages abîmé désactivait le VPN obligatoire).

## 0.2.2

- Plantage de l'application lors de la lecture du presse-papiers (retour sur la fenêtre).
- Fenêtres de console qui s'ouvraient pendant l'analyse Microsoft Defender et l'arrêt programmé du PC.

## 0.2.1

| Ajouté | Retiré |
| --- | --- |
| Envoi en ligne sur storage.to | Envoi sur Cloudflare R2 |
| Flux RSS de séries | Création de torrents (« Partager en torrent ») |
| Limite de vitesse par torrent | |
| Proposition des liens magnet copiés | |
| Graphique du débit en direct | |

Retirés dans la 0.2.0 : dossiers surveillés, programmes externes (commandes à l'ajout ou à la fin
d'un téléchargement), import des réglages de la version web.
