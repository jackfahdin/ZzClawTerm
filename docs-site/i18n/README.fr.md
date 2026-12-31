<p align="center">
  <img src="../static/img/zzclawterm.svg" alt="" width="88" height="88">
</p>

<h1 align="center">ZzClawTerm</h1>

<p align="center">Terminal natif et gestionnaire de connexions à distance pour Windows, macOS et Linux</p>

<p align="center">
  <a href="https://jackfahdin.github.io/en/projects/zzclawterm/">Site du projet</a> ·
  <a href="https://github.com/jackfahdin/ZzClawTerm/releases/latest"><strong>Version stable</strong></a> ·
  <a href="./en/docusaurus-plugin-content-docs/current/intro.md">Guide (anglais)</a> ·
  <a href="./en/docusaurus-plugin-content-docs/current/getting-started/upgrade.md">Mise à niveau et restauration</a> ·
  <a href="https://github.com/jackfahdin/ZzClawTerm/issues">Signaler un problème</a>
</p>

<p align="center">
  <a href="../../README.md">简体中文</a> · <a href="./README.en.md">English</a> · <a href="./README.zh-TW.md">繁體中文</a> · <a href="./README.ja.md">日本語</a> · <a href="./README.ko.md">한국어</a> · <strong>Français</strong> · <a href="./README.pt-BR.md">Português (Brasil)</a> · <a href="./README.ru.md">Русский</a>
</p>

ZzClawTerm est une application de bureau développée en Rust avec GPUI. Affichez un terminal local à côté d’une session SSH pour modifier des fichiers distants, consulter les processus ou gérer des conteneurs Docker. Vous pouvez aussi ouvrir un bureau distant ou vous connecter à un appareil par port série.

## Installation

Dans la [dernière version stable](https://github.com/jackfahdin/ZzClawTerm/releases/latest), choisissez le fichier adapté à votre système et à votre processeur.

<table>
  <thead>
    <tr><th>Système</th><th>Fichier</th><th>Usage</th></tr>
  </thead>
  <tbody>
    <tr><td rowspan="3" align="center"><strong>Windows</strong></td><td align="center"><code>-setup.exe</code></td><td>Installation classique</td></tr>
    <tr><td align="center"><code>_portable.zip</code></td><td>Version portable à décompresser</td></tr>
    <tr><td align="center"><code>.msi</code></td><td>Installation pour tous les utilisateurs (version stable uniquement)</td></tr>
    <tr><td rowspan="2" align="center"><strong>macOS</strong></td><td align="center"><code>_arm64.dmg</code></td><td>Puce Apple (série M)</td></tr>
    <tr><td align="center"><code>_x64.dmg</code></td><td>Processeur Intel</td></tr>
    <tr><td rowspan="3" align="center"><strong>Linux</strong><br><sub>glibc 2.35+</sub></td><td align="center"><code>.deb</code></td><td>Ubuntu 22.04+, Debian 12+</td></tr>
    <tr><td align="center"><code>.rpm</code></td><td>Fedora, openSUSE</td></tr>
    <tr><td align="center"><code>.AppImage</code></td><td>Exécution directe après ajout du droit d’exécution</td></tr>
    <tr><td rowspan="2" align="center"><strong>Linux</strong><br><sub>glibc 2.31</sub></td><td align="center"><code>_glibc231.deb</code></td><td>Version compatible avec Ubuntu 20.04 et les systèmes similaires</td></tr>
    <tr><td align="center"><code>_glibc231.tar.gz</code></td><td>Version portable de compatibilité</td></tr>
  </tbody>
</table>

- **Architecture** : sous Windows et Linux, choisissez `x64` pour les processeurs Intel ou AMD 64 bits, et `arm64` pour les processeurs ARM 64 bits.
- **Windows** : lancez `-setup.exe` pour installer le logiciel. Pour la version portable, décompressez `_portable.zip` et lancez `ZzClawTerm.exe`. Les données sont dans `data/`.
- **macOS** : ouvrez le `.dmg` et glissez ZzClawTerm dans Applications.
- **Linux avec glibc 2.31** : choisissez un fichier dont le nom contient `glibc231`. Pour la version portable, lancez `./start-zzclawterm.sh` après extraction. Cette version utilise un répertoire de configuration distinct.

> **De 0.2.x à 0.3.x** : sauvegardez vos paramètres et vos clés, quittez l’application et installez la nouvelle version manuellement. Pour la version portable de Windows, conservez le dossier `data/` et remplacez tous les fichiers du programme.

## Premiers pas

- Créez une connexion SSH en indiquant l’hôte, le port, le nom d’utilisateur et la méthode d’authentification. Pour une connexion sans enregistrement, choisissez **SSH temporaire**.
- Ouvrez l’explorateur SFTP à côté du terminal. Vous pouvez modifier un fichier dans votre éditeur local et renvoyer les changements au serveur à l’enregistrement.
- Utilisez Mosh, Eternal Terminal ou Telnet, configurez des hôtes de rebond et des tunnels SSH ou automatisez vos tâches avec les macros et ZzClawScript.
- Transférez des fichiers via une connexion SFTP indépendante ou FTP/FTPS. Comparez plusieurs hôtes dans un tableau de bord. Le navigateur intégré utilise le composant Browser sous Windows et Linux standard, et WKWebView sous macOS.
- L’assistant IA peut expliquer la sortie du terminal et suggérer des commandes. Choisissez un mot de passe pour le fichier de sauvegarde chiffré `.zz`. Un mot de passe principal permet de synchroniser les données sélectionnées via WebDAV, S3 ou GitHub Gist.

## Composants et X11

Installez ou mettez à jour RDP Builtin, VNC, SPICE et Android dans **Plugins**. Vous pouvez aussi importer directement les archives ZIP signées de la [page des composants](https://github.com/jackfahdinfork/zzclawterm-plugins/releases). Windows permet d’utiliser son propre client RDP. Android MTP transfère les fichiers par USB sans activer le débogage USB.

Activez le transfert X11 dans la connexion SSH, puis configurez l’affichage local dans **Paramètres → X11** : ZzXsrv sous Windows x64, XQuartz sous macOS, Xorg ou Xwayland sous Linux.

## Compilation

Installez Git, rustup et les [dépendances de votre système](./en/docusaurus-plugin-content-docs/current/development/setup.md), puis exécutez :

```bash
git clone https://github.com/jackfahdin/ZzClawTerm.git
cd ZzClawTerm
cargo build --release --locked -p zzclawterm-app --bin zzclawterm
```

ZzClawTerm est basé sur [NyaTerm](https://github.com/nyakang/nyaterm) et distribué sous [licence Apache 2.0](../../LICENSE).
