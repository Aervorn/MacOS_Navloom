<p align="center">
  <img src="Design/Navloom-icon.svg" width="128" alt="Icône de Navloom" />
</p>

<h1 align="center">Navloom</h1>

<p align="center">
  <a href="https://github.com/Aervorn/MacOS_Navloom/releases/latest"><img src="https://img.shields.io/github/v/release/Aervorn/MacOS_Navloom?label=version&color=A78BFA" alt="Dernière version" /></a>
  <img src="https://img.shields.io/badge/macOS-14.6%2B-1C1B33?logo=apple&logoColor=white" alt="macOS 14.6+" />
  <img src="https://img.shields.io/badge/Apple%20Silicon%20%26%20Intel-universelle-60A5FA" alt="App universelle" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-2DD4BF" alt="Licence MIT" /></a>
</p>

<p align="center">
  <a href="README.md">🇬🇧 English</a> · 🇫🇷 Français
</p>

---

Navloom est une petite boîte à outils pour garder en forme les favoris et les onglets de tes navigateurs sur macOS.

Il récupère les favicons manquantes, repère les doublons et les liens morts, copie les favoris d'un navigateur à l'autre avec leurs icônes, et rassemble les onglets ouverts de tous tes navigateurs pour les faire passer de l'un à l'autre. Tout se passe sur ton Mac, dans une seule fenêtre, avec une sauvegarde avant chaque modification.

Navloom fonctionne avec les navigateurs basés sur Chromium (Chrome, Edge, Brave, Vivaldi, Opera…) et existe en français et en anglais.

> [!NOTE]
> **Développé avec l'aide d'une IA.** Navloom est ma première application macOS. Elle a commencé en Swift et SwiftUI, que je ne connaissais pas, et repose maintenant sur Tauri, Rust et React. Je l'ai développé avec Claude, l'assistant IA d'Anthropic : les idées, les choix d'interface et de fonctionnement, les tests de chaque outil sur mes propres navigateurs et la relecture des changements viennent de moi, mais une grande partie du code a été écrite avec l'aide de Claude. Je préfère jouer carte sur table.

## 📸 Captures d'écran

<p align="center">
  <img src="docs/screenshots/home_fr.png" width="800" alt="Écran d'accueil de Navloom" />
</p>

| Icônes | Doublons | Liens morts |
|:---:|:---:|:---:|
| <img src="docs/screenshots/faviconsync_fr.png" width="260" alt="Icônes" /> | <img src="docs/screenshots/twins_fr.png" width="260" alt="Doublons" /> | <img src="docs/screenshots/ghosts_fr.png" width="260" alt="Liens morts" /> |
| **Echo** | **Ferry** | **Sauvegardes** |
| <img src="docs/screenshots/echo_fr.png" width="260" alt="Echo" /> | <img src="docs/screenshots/ferry_fr.png" width="260" alt="Ferry" /> | <img src="docs/screenshots/backups_fr.png" width="260" alt="Sauvegardes" /> |

## ✨ Fonctionnalités

Choisis un profil de navigateur dans la barre latérale : les cinq premières vues travaillent sur ses favoris.

### 📚 Tous les favoris et À corriger

Parcours et recherche les favoris du profil, avec leurs dossiers et leurs icônes. En sélectionner un affiche son emplacement et ce qui ne va pas. **À corriger** rassemble les favoris sans icône, les doublons et les liens morts.

Pour supprimer, tu **marques** des favoris depuis n'importe quelle vue (**Marquer à supprimer**), tu vérifies la liste, puis tu supprimes tout en une fois. Navloom garde toujours au moins une copie de chaque adresse.

### ⭐ Sans icône : les favicons manquantes

Après un changement de navigateur, un import de favoris ou un bug, beaucoup de favoris se retrouvent sans icône. Navloom les récupère sur les sites (`favicon.ico`, puis les icônes déclarées dans la page) et les écrit dans la base d'icônes du navigateur.

- La recherche ne modifie rien : tu vois les résultats (**trouvées**, **sans icône**, **échecs**, avec le motif) avant d'écrire.
- Un rapport texte peut être exporté.
- **Limites :** le navigateur doit être complètement fermé (Cmd + Q) pour écrire. Les sites qui demandent d'être connecté, ou qui ne déclarent leur icône qu'en JavaScript, restent sans icône. Les favoris qui pointent vers des appareils de ton réseau local demandent l'autorisation *Réseau local*.

### 🟦 Doublons

Les favoris qui pointent sur **exactement** la même URL sont regroupés. **Garder 1 exemplaire de chaque** marque toutes les autres copies à supprimer.

- **Limites :** les URL qui ne diffèrent que légèrement (`http`/`https`, `www`, `/` final) ne sont *pas* considérées comme des doublons.

### 👻 Liens morts

Navloom demande à chaque page si elle répond encore et classe les problèmes en **Morts** (404/410, domaine qui n'existe plus), **À vérifier** (délai dépassé, erreur serveur, certificat invalide…) et **Redirigés** (vers un autre site ou vers la page d'accueil). Ouvre une page depuis son détail pour la vérifier, puis marque-la à supprimer. Un rapport texte peut être exporté.

- **Limites :** certains sites répondent « page introuvable » aux visiteurs non connectés alors que la page existe pour toi : vérifie toujours avant de supprimer. Sans connexion à Internet, ou si elle se coupe en cours de route, Navloom le signale et ne donne aucun résultat.

**Supprimer ou écrire** demande que le navigateur soit fermé. Pour supprimer des favoris, sa **synchro des favoris** doit aussi être désactivée, sinon il les remettrait.

### 📡 Echo : copier les favoris d'un navigateur à l'autre

Les navigateurs savent importer les favoris des autres, mais perdent ou abîment souvent leurs icônes. Echo réplique les favoris d'un navigateur **source** vers un navigateur **cible**, avec leurs icônes, sans les retélécharger.

- Mode **Ajouter les manquants** : la cible garde tous ses favoris ; seuls ceux qui lui manquent sont ajoutés, dans les mêmes dossiers.
- Mode **Copie complète** : la cible devient identique à la source (dossiers, ordre, noms) ; les favoris de la cible absents de la source sont supprimés.
- Options de comparaison : URL absente de toute la cible ou seulement du même dossier, et variantes d'URL à traiter comme identiques (`http`/`https`, `www`, paramètres `?…`).
- **Limites :** une source et une cible à la fois. La comparaison peut se faire navigateurs ouverts ; pour écrire, la cible doit être fermée et sa synchro des favoris désactivée. Les favoris non web (`vivaldi://`, `opera://`…) ne sont pas copiés.

### ⛴️ Ferry : les onglets ouverts

Ferry rassemble en une seule liste les onglets ouverts de tous tes navigateurs lancés, regroupés par navigateur, fenêtre, profil et espace de travail (Opera et Vivaldi), avec une recherche et un export texte.

- Coche des onglets, des espaces ou des fenêtres entières pour les rouvrir dans un autre navigateur, avec le même nombre de fenêtres ou dans une seule.
- En option, les onglets d'origine sont fermés ensuite, **seulement** une fois leur copie retrouvée dans la cible.
- Les fenêtres de navigation privée sont masquées par défaut et peuvent être rouvertes en navigation privée.
- **Limites :** les espaces de travail ne peuvent pas être recréés dans la cible : chacun arrive dans sa propre fenêtre. Opera refuse de fermer les onglets d'un espace autre que celui affiché : ils sont copiés mais restent ouverts. La première fois, macOS te demande d'autoriser Navloom à contrôler chaque navigateur.

### 💾 Sauvegardes

Chaque écriture est précédée d'une sauvegarde du fichier qu'elle modifie (le fichier `Bookmarks` et/ou la base `Favicons`). L'écran **Sauvegardes** les liste et restaure n'importe laquelle (l'état actuel est lui-même sauvegardé avant).

- Emplacement par défaut : `~/Library/Application Support/Navloom/Backups` (modifiable dans les Réglages).
- Les anciennes sauvegardes peuvent être nettoyées, automatiquement si tu veux (par défaut, les 10 dernières « avant écriture » et les 5 dernières « avant restauration » sont conservées, par profil et par outil). Les sauvegardes en trop vont à la corbeille, elles ne sont pas supprimées définitivement.

## 🧩 Compatibilité

**macOS 14.6 (Sonoma) ou plus récent**, sur les Mac Apple Silicon et Intel.

| Navigateur | Icônes | Doublons | Liens morts | Echo | Ferry |
|---|:---:|:---:|:---:|:---:|:---:|
| Google Chrome · Beta · Canary | ✅ | ✅ ¹ | ✅ ¹ | ✅ | ✅ |
| Microsoft Edge · Beta · Dev · Canary | ✅ | ✅ | ✅ | ✅ | ✅ |
| Brave · Beta · Nightly | ✅ | ✅ | ✅ | ✅ | ✅ |
| Vivaldi · Snapshot | ✅ | ✅ | ✅ | ✅ | ✅ ² |
| Opera · Developer · GX · Air | ✅ | ✅ | ✅ | ✅ | ✅ ² ³ |
| Chromium | ✅ ⁴ | ✅ ⁴ | ✅ ⁴ | ✅ ⁴ | ✅ |
| Arc | ❌ | ❌ | ❌ | ❌ | ❌ |
| Safari | ❌ | ❌ | ❌ | ❌ | ❌ |
| Firefox (et Zen, LibreWolf…) | ❌ | ❌ | ❌ | ❌ | ❌ |

1. Les favoris enregistrés **dans ton compte Google** sont affichés (marqués « Compte ») mais ne peuvent pas être supprimés depuis Navloom : Chrome les remettrait depuis ses serveurs. Supprime-les dans Chrome.
2. Les espaces de travail sont lus et affichés.
3. Les onglets d'un espace autre que celui affiché peuvent être copiés mais pas fermés (Opera refuse).
4. Chromium n'apparaît qu'une fois qu'il a au moins un favori (avant, il n'a pas de fichier de favoris).

**Non compatibles :** Arc (il ne range pas ses favoris dans le même format et ne relit pas les icônes posées de l'extérieur), Safari et les navigateurs basés sur Firefox (formats de favoris différents).

## 🔐 Autorisations nécessaires

| Autorisation | Pourquoi | Quand |
|---|---|---|
| **Accès complet au disque** | Sur les versions récentes de macOS, Chrome, Edge et Brave (versions stables) protègent leur dossier de données. Sans cet accès, ils n'apparaissent pas dans Navloom. Les autres navigateurs n'en ont pas besoin. | Au premier lancement, si l'un de ces navigateurs est installé. Navloom explique comment l'accorder. |
| **Automatisation** (contrôle de chaque navigateur) | Ferry lit les onglets ouverts et en ouvre de nouveaux via AppleScript. | La première fois que Ferry lit ou ouvre des onglets dans un navigateur donné. |
| **Réseau local** | La recherche d'icônes et la vérification des liens en ont besoin pour joindre les favoris qui pointent vers des appareils de ton réseau (box, NAS…). | Quand un tel favori est vérifié. |

Pour accorder l'Accès complet au disque : **Réglages Système › Confidentialité et sécurité › Accès complet au disque**, ajoute Navloom avec le bouton **+**, active-le, puis relance Navloom.

## 🔒 Confidentialité

Navloom ne collecte rien et n'envoie rien à ton sujet. Pas de compte, pas de statistiques, pas de pistage. Les seules requêtes réseau sont celles de la recherche d'icônes et de la vérification des liens, envoyées directement aux sites de tes propres favoris pour récupérer leurs icônes ou vérifier qu'ils répondent (GitHub est aussi contacté pendant cette vérification, pour savoir si ta connexion marche), et la recherche de mises à jour (à chaque lancement, puis toutes les 24 h), qui télécharge seulement les informations de la dernière version depuis GitHub (désactivable dans les **Réglages**). Navloom ne lit que tes favoris, tes icônes et quelques réglages des navigateurs (noms de profils, état de la synchro).

## 📥 Installation

1. Télécharge `Navloom-x.y.z.dmg` depuis la [dernière version](https://github.com/Aervorn/MacOS_Navloom/releases/latest).
2. Ouvre-le et fais glisser **Navloom** sur le dossier **Applications**.
3. Lance Navloom depuis ton dossier Applications.

> [!WARNING]
> **Navloom n'est pas notarisé par Apple.** Il est signé avec le certificat personnel de l'auteur, et non avec un compte développeur Apple payant : macOS le bloque donc à la première ouverture. C'est normal, il suffit de l'autoriser une fois :
>
> 1. Ouvre Navloom : macOS indique qu'il ne peut pas le vérifier. Clique sur **Terminé**.
> 2. Ouvre **Réglages Système › Confidentialité et sécurité** et descends jusqu'à la section **Sécurité**.
> 3. À côté du message concernant Navloom, clique sur **Ouvrir quand même**, puis confirme avec ton mot de passe.
>
> Sous macOS 14 (Sonoma), tu peux aussi faire un Ctrl-clic sur l'app et choisir **Ouvrir**.
>
> Si tu préfères le Terminal : `xattr -dr com.apple.quarantine /Applications/Navloom.app`
>
> Tu peux vérifier que le téléchargement est authentique en comparant son empreinte SHA-256 (`shasum -a 256 Navloom-x.y.z.dmg`) à celle indiquée dans les notes de version.

## 🔄 Mises à jour

Navloom cherche une nouvelle version à chaque lancement, puis toutes les 24 h. Aucune fenêtre ne s'ouvre toute seule : la ligne **Mises à jour**, en bas de la barre latérale, affiche un point et le numéro de la nouvelle version. Clique dessus pour lire les nouveautés, puis sur **Installer et relancer**.

Pour chercher toi-même, clique sur cette ligne, passe par le menu Navloom › **Rechercher les mises à jour…**, ou par **Rechercher maintenant** dans Réglages › Mises à jour, où tu peux aussi couper la recherche automatique.

Navloom ne se relance jamais pendant une écriture dans un navigateur, ni tant que des favoris sont marqués à supprimer : dans ce cas, la ligne devient **Relancer Navloom**, et rien n'est retéléchargé.

> [!NOTE]
> Rien ne s'installe sans ton accord. Les mises à jour sont signées, et Navloom refuse tout fichier qui n'a pas été signé par l'auteur.

Tu viens de la 0.2.0 ? Accepte la mise à jour proposée par l'app. Tu viens d'une 0.1.x ? Télécharge le nouveau DMG depuis la [page des versions](https://github.com/Aervorn/MacOS_Navloom/releases) et remplace l'app dans ton dossier Applications.

Tes autorisations et tes sauvegardes sont conservées d'une version à l'autre.

## 📝 Historique des versions

### 0.3.2
- **Liens morts** : sans connexion à Internet, ou si elle se coupe pendant la vérification, Navloom te le dit au lieu de classer tous les liens « Morts ».
- Un appareil de ton réseau introuvable (`nas.local`, par exemple) est maintenant classé « À vérifier », et non plus « Morts ».
- **Mises à jour** : la barre latérale montre la progression du téléchargement, et les Réglages la date de la dernière recherche.
- Navloom ne se relance pas pendant une écriture, ni s'il reste des favoris marqués à supprimer : il te prévient, puis **Relancer Navloom** termine la mise à jour sans rien retélécharger.
- L'écran **Sauvegardes** utilise les noms actuels : Sans icône, Doublons et Liens morts.
- L'**Accès complet au disque** n'est plus demandé pour un navigateur qui n'est pas installé.
- Limite : cette version s'installe encore avec l'ancienne fenêtre de mise à jour. La nouvelle servira à partir de la suivante.

### 0.3.1
- Le « panier » disparaît : on **marque** maintenant les favoris « à supprimer », puis on les supprime en une fois.
- Nouvelle fenêtre de mise à jour, la même que dans mes autres applis : version proposée, version installée et nouveautés. Le résultat d'une recherche s'affiche en message bref.
- Les messages d'erreur sont traduits et plus clairs. Dans Ferry, une fenêtre qui ne s'ouvre pas n'est plus annoncée comme un problème de lecture.
- **Garder 1 exemplaire de chaque** tient compte des copies que tu as déjà marquées, et un lien qui répond à nouveau n'est plus marqué à supprimer.
- Réseau local : les appareils désignés par un nom court (`http://nas:5000`) ou une adresse IPv6 sont reconnus, pour les icônes comme pour les liens.
- **Arrêter** interrompt tout de suite une vérification, même entre les deux passages.
- « Synchro des favoris active » ouvre directement l'explication, Échap ferme toujours les fenêtres, et plusieurs petits défauts d'affichage sont corrigés.

### 0.3.0
- Navloom a été reconstruit avec Tauri, Rust et React, avec une nouvelle interface, claire ou sombre.
- Les outils sur les favoris sont devenus des vues d'une même bibliothèque : **Tous les favoris**, **À corriger**, **Sans icône**, **Doublons** et **Liens morts**, avec le détail de chaque favori.
- Les suppressions faites depuis n'importe quelle vue sont rassemblées dans un panier et appliquées en une fois.
- Le profil de navigateur se choisit une seule fois, dans la barre latérale, avec les icônes des navigateurs dans les listes.
- **Après la mise à jour, vérifie tes Réglages :** ils repartent des valeurs par défaut. Si tu utilisais ton propre dossier de sauvegardes, choisis-le à nouveau.

### 0.2.0
- Mises à jour automatiques avec [Sparkle](https://sparkle-project.org) : Navloom vérifie une fois par jour si une nouvelle version existe et propose de l'installer (**Navloom › Rechercher les mises à jour…**, options dans **Paramètres › Mises à jour**).
- **⌘,** ouvre maintenant les Paramètres.

### 0.1.1
- Nouveau certificat de signature et nouvel identifiant d'app. **Après la mise à jour, redonne l'Accès complet au disque et l'Automatisation** (Réglages Système › Confidentialité et sécurité ; supprime d'abord l'ancienne entrée Navloom si elle apparaît encore). Les réglages sont réinitialisés ; les sauvegardes sont conservées.

### 0.1.0
- Première version publique : FaviconSync, Twins, Ghosts, Echo et Ferry, sauvegardes et restauration, français et anglais.

## 🛠️ Compiler depuis les sources

Prérequis : macOS 14.6 ou plus récent, les outils en ligne de commande de Xcode, [Rust](https://rustup.rs), [Node.js](https://nodejs.org) et [pnpm](https://pnpm.io).

```bash
git clone https://github.com/Aervorn/MacOS_Navloom.git
cd MacOS_Navloom
pnpm install
pnpm tauri dev      # lancer l'app
pnpm tauri build    # la compiler
cargo test --workspace
```

Le moteur est dans `crates/navloom-core` (sans code d'interface), l'app dans `src-tauri` et l'interface dans `src`.

`scripts/make-dmg.sh` fabrique les versions publiées. Il demande le certificat de signature et les clés de mise à jour de l'auteur : il ne fonctionne donc que sur son Mac.

## 🤝 Contribuer et signaler un problème

Les signalements de bugs, les idées et les pull requests sont les bienvenus !

- **Un bug ?** [Ouvre une issue](https://github.com/Aervorn/MacOS_Navloom/issues/new) en indiquant ta version de macOS, le navigateur concerné, ce que tu as fait et ce qui s'est passé. Un rapport exporté ou une capture d'écran aident beaucoup.
- **Une idée, un navigateur à prendre en charge ?** Ouvre une issue pour en discuter d'abord.
- **Une pull request ?** Limite-la à un seul changement, vérifie que les tests passent (`cargo test --workspace`), et ajoute tout nouveau texte dans `src/locales/en.json` et `fr.json`.

## ⚠️ Avertissement

Navloom modifie les fichiers de tes navigateurs. Il crée toujours une sauvegarde avant d'écrire, et il a été conçu et testé avec soin, mais il est fourni **« tel quel », sans aucune garantie**. L'auteur ne peut pas être tenu responsable d'une perte de données ou de tout autre dégât. Tu l'utilises à tes risques, et garde tes propres sauvegardes de ce qui compte pour toi.

Navloom n'est affilié ni à Google, ni à Microsoft, ni à Brave, Vivaldi, Opera ou tout autre éditeur de navigateur. Leurs noms ne sont cités que pour décrire la compatibilité.

## 📄 Licence

Navloom est distribué sous [licence MIT](LICENSE).
