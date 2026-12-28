<p align="center">
  <img src="app-icon.png" width="120" alt="Logo Pocket Torrent">
</p>

<h1 align="center">Pocket Torrent</h1>

<p align="center">
  Le client BitTorrent léger pour Windows, avec VPN intégré.<br>
  Rapide, privé, sans compte ni télémétrie.
</p>

<p align="center">
  <a href="https://github.com/Zyko0w/pocket-torrent/releases"><img src="docs/images/bouton-windows.png" width="250" alt="Télécharger pour Windows"></a>
</p>

<p align="center">
  <a href="https://github.com/Zyko0w/pocket-torrent/releases">Toutes les versions</a> · <a href="NOUVEAUTES.md">Nouveautés</a> · <a href="#installer">Installer</a> · <a href="#sécurité">Sécurité</a>
</p>

<p align="center">
  <img src="docs/images/banniere.jpg" alt="Pocket Torrent sur Windows">
</p>

### Tout se télécharge ici

Liens magnet, fichiers `.torrent` et liens directs, avec reprise. Choisis les fichiers, les priorités et les limites de vitesse, même en cours de route. Range avec des catégories et des étiquettes, renomme les fichiers sans interrompre le partage, ajoute des trackers.

### Le VPN déjà dedans

Importe le fichier WireGuard de ton VPN : seuls les téléchargements passent par lui. S'il se coupe, tout s'arrête aussitôt et reprend à son retour.

### Il se fait oublier

Le mode jeu ralentit ou met en pause dès qu'un jeu se lance. Un planificateur gère les horaires, et le PC peut s'éteindre à la fin.

<p align="center">
  <img src="docs/images/application.jpg" alt="Débit en direct et réglages du VPN">
</p>

### Tes séries arrivent seules

Les flux RSS (Jackett et Prowlarr compris) ajoutent les nouveaux épisodes, filtrés comme tu veux.

### Partager en un clic

Crée un torrent depuis un fichier ou un dossier, ou mets-le en ligne sur storage.to, GoFile, VikingFile ou ton propre hébergeur.

### Prudent par défaut

Échanges chiffrés, DNS chiffré, fichiers dangereux signalés, téléchargements marqués « venus d'Internet » pour que Windows les vérifie, analyse Microsoft Defender et liste de blocage d'IP en option.

## Installer

1. Ouvre la page des [versions](https://github.com/Zyko0w/pocket-torrent/releases) et prends le fichier `.exe` de la plus récente.
2. Lance-le, sans droit administrateur. Si SmartScreen s'affiche : *Informations complémentaires*, puis *Exécuter quand même*.

Windows 10 ou 11, 64 bits. Les mises à jour sont signées, proposées au démarrage et installées seulement après ton accord.

Pour désinstaller : *Paramètres Windows › Applications*. Tes fichiers téléchargés sont conservés.

### Sur Android

Une application à part, en Kotlin, avec le même moteur Rust : magnets et fichiers `.torrent`, choix des fichiers, téléchargement écran éteint. Wi-Fi seulement par défaut, et une option pour ne rien laisser passer sans VPN. Android 8 ou plus. Installation et mises à jour par [Pocket Launcher](https://github.com/Zyko0w/pocket-suite).

## Sécurité

Le projet a passé un audit et un test d'intrusion complets : voir [`docs/`](docs) et [`pentest/`](pentest).

<details>
<summary><b>Connexions réseau</b></summary>
<br>

Pocket Torrent n'établit que les connexions suivantes :

- pairs, trackers et nœuds DHT des torrents ;
- serveurs DNS chiffrés (Cloudflare, Quad9, Google) ;
- GitHub, pour la recherche de mises à jour (désactivable) ;
- routeur, pour l'ouverture du port (UPnP, NAT-PMP ; désactivée avec le VPN et en mode renforcé) ;
- serveur VPN, pour la redirection de port (si activée) ;
- proxy SOCKS5 choisi dans les réglages (s'il est activé, tout le trafic des téléchargements passe par lui) ;
- hébergeur choisi pour la mise en ligne (storage.to, GoFile, VikingFile ou personnalisé), seulement pour les envois demandés ;
- serveurs des flux RSS configurés (par le même chemin réseau que les téléchargements).

</details>

<details>
<summary><b>Moteur et protocoles</b></summary>
<br>

Basé sur [librqbit](https://github.com/ikatson/rqbit) (Rust), étendu pour Pocket Torrent : DHT, PEX, trackers HTTP et UDP, µTP, sources web (BEP 19), extension Fast (BEP 6), super-partage (BEP 16), partage partiel (BEP 21), priorité des pairs (BEP 40), DHT sécurisée (BEP 42), perçage de NAT (BEP 55), UPnP et NAT-PMP.

</details>

<details>
<summary><b>Développer</b></summary>
<br>

| Partie | Techno |
|---|---|
| Interface | React 19, TypeScript, Vite |
| Application | Tauri 2 |
| Moteur | Rust, librqbit |
| Tests | Vitest, Testing Library |

```bash
npm install
npm run tauri dev      # lance l'application en développement
npm run tauri build    # produit l'installateur
npm test               # tests de l'interface
cd android && ./gradlew assembleRelease   # application Android (SDK, NDK et cible Rust aarch64-linux-android)
```

Prérequis : [Rust](https://rustup.rs) et les Microsoft C++ Build Tools.

Publier une version : [guide](docs/publier.md).

</details>

## Utilisation responsable

Pocket Torrent est un outil de partage de fichiers. Utilise-le seulement pour les contenus que tu as le droit de télécharger et de partager.
