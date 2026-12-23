# FM27 — Génération des newgens : postes, pieds, rôles et attributs

**Périmètre :** FM27 Windows x64 `27.2.1+2536568`, Steam build `27314995`, `fm_Data\Plugins\x86_64\game_plugin.dll` (SHA-256 `56f41570…83eb0e5`). Les adresses sont des RVA de cette version.

**Sources des preuves :**
- **(S) statique** : désassemblage Capstone du code natif ;
- **(É) émulation** : exécution du vrai code machine de `0x03694BD0` sous Unicorn, 120 000 tirages ;
- **(M) mémoire** : lecture seule de la table des gabarits dans le processus FM27 en cours (PID 19900), sans aucune écriture.

Rien n’a été modifié dans le jeu, les sauvegardes ou le processus.

## 0. État des questions

| Question | État | Où |
|---|---|---|
| Probabilité qu’un ailier droit (AMR) soit **gaucher** ou **droitier** à la fin de la génération | **Répondu**, avec les conditions de pays et de taille | §1.1, §4 |
| Qualité du **pied faible** (probabilité d’un « deux pieds ») | **Répondu** selon le PA | §1.2, §4.2 |
| Capacité à jouer **à droite et à gauche** | **Répondu** pour le tirage de génération ; les retouches ultérieures ne sont décrites que qualitativement | §1.3, §3 |
| Répartition des **rôles** (Winger, InsideForward, etc.) | **Répondu** : table de 1 172 gabarits extraite, poids et filtres décodés | §5 |
| Valeurs **finales** des attributs (moyenne, P(dribble ≥ 15)…) | **Partiel** : multiplicateurs par rôle connus ; la formule finale de la boucle d’attributs n’est pas entièrement décodée | §6 |

Hypothèses des tables chiffrées :
- les pieds sont absents à l’entrée, ce qui est le cas d’un newgen standard ;
- aucun filtre de style du responsable des jeunes, puis variante en §5.3 ;
- multiplicateur de contexte du pied faible égal à 1 (valeur par défaut) ;
- les postes ne changent pas entre le tirage initial et le choix du rôle.

## 1. Réponse courte : l’ailier droit (AMR)

### 1.1 Pied fort final

Il y a deux étapes :
1. **Tirage initial** (`0x03694BD0`) : 2,86 % de gauchers. Un AMR a toujours une note de 20 à droite, donc le moteur emprunte la branche « droite ≥ gauche ».
2. **Inversion selon le rôle** (`0x0369611C–0x03696168`) : si le rôle tiré est **InsideForward** (bit 27) ou **InsideWinger** (bit 49), et que le pied du même côté que l’aile principale est le plus fort, **les deux notes de pied sont échangées**.

Formule : P(gaucher) = 1/35 + 34/35 × P(rôle InsideForward ou InsideWinger).

Les tables ci-dessous incluent la cascade des postes secondaires (§3). Un MR, un AMC ou un WBR secondaire ajoute en effet les gabarits de ces catégories à la sélection.

| Nation / zone du gabarit | Taille ≤ 176 cm | 177–185 cm | ≥ 186 cm |
|---|---:|---:|---:|
| Angleterre (765) | **28,6 %** gauchers | **29,7 %** | 2,9 % |
| France (769) | 38,5 % | 30,3 % | 2,9 % |
| Allemagne (771) | 20,9 % | 26,1 % | 2,9 % |
| Italie (776) | 30,0 % | 21,0 % | 2,9 % |
| Espagne (796) | 30,8 % | 32,6 % | 2,9 % |
| Arabie saoudite (133) | 40,0 % | 2,9 % | 2,9 % |
| Continents (6 ID internes `-1` à `-6`) | 29,6–42,6 % | 17,9–34,1 % | 2,9–26,4 % |

- Le reste correspond aux **droitiers** : par exemple 70,3 % pour un Anglais de 177–185 cm. Le statut « deux pieds » est traité en §1.2.
- Si l’on considère seulement les AMR **sans** poste secondaire hors des ailes offensives (catégorie 7 seule), la part d’InsideForward/InsideWinger est un peu plus élevée : par exemple 31,5 % au lieu de 27,6 % pour l’Angleterre en 177–185 cm.
- À **≥ 186 cm**, plusieurs nations n’ont qu’un gabarit Winger. Il n’y a alors aucune inversion et la probabilité reste à 2,86 %.
- Les seuils de taille valent pour les joueurs hommes. Lorsque le bit `0x1000` des drapeaux de personne est présent, ils deviennent 163 et 171 cm ; il s’agit probablement du football féminin, mais ce n’est qu’une inférence.

Répartition des rôles d’un AMR anglais de 177–185 cm, cascade incluse :

| Rôle | Part |
|---|---:|
| Winger | 57,8 % |
| InsideWinger | 15,1 % |
| InsideForward | 12,5 % |
| WideForward | 6,7 % |
| WideMidfielder | 2,3 % |
| Autres (AM, WingBack, AP, ChannelMidfielder, SS, AWB) | 5,6 % |

### 1.2 Pied faible : probabilité d’un vrai « deux pieds »

Pour un droitier, le pied faible est le gauche ; c’est le cas de 34/35 des AMR **avant** inversion. Après inversion, les valeurs sont simplement échangées : la distribution de la note du pied faible ne change pas.

| Profil (CA/PA) | Moyenne | ≤ 7 | 8–12 | 13–14 | **≥ 15** | ≥ 16 | ≥ 18 |
|---|---:|---:|---:|---:|---:|---:|---:|
| CA 50 / PA 100 | 10,8 | 1,2 % | 83,3 % | 7,9 % | **7,6 %** | 5,4 % | 1,5 % |
| CA 60 / PA 130 | 11,4 | 1,0 % | 72,9 % | 16,4 % | **9,8 %** | 6,9 % | 1,9 % |
| CA 80 / PA 160 | 12,7 | 0 % | 50,0 % | 27,3 % | **22,7 %** | 14,5 % | 3,4 % |

Un PA ≥ 140 supprime totalement les pieds faibles très mauvais (≤ 7). Ces chiffres sont exacts pour le code décodé, et ont été contrôlés par émulation : χ² de 12 à 17 pour 18 degrés de liberté, écart maximal de 0,36 point.

### 1.3 Peut-il jouer à gauche ?

Le tirage du profil donne l’aile opposée (`AML`) à **14,29 %** des AMR, avec une note de 15 à 19. Au moins 18 sur les deux ailes : **5,71 %**. Ce tirage ne donne **jamais** 20 à `AML`. Parmi les ailiers gauchers obtenus par inversion, les deux sont donc très souvent présents : un pied gauche fort et l’aile droite à 20, autrement dit un « ailier inversé ».

## 2. Chaîne native

| Étape | Repère | Rôle |
|---|---|---|
| Entrée par club | `0x031E1CD0` → `0x031F0BA0` (`create_newgens_for_club`) → `0x031F1F80` | Planifie et matérialise les jeunes. |
| Préparation | `0x031F32D0` | Poste principal à 20, cascade des postes secondaires (§3), CA/PA. |
| Finalisation | `0x031EE530` | Joueur temporaire, avec le drapeau `8` toujours posé à `0x031EE5A2`, puis `0x03692640`, la passe `0x017BC710` et la recopie des 69 octets. |
| Pieds | `0x03694BD0` | §4 (vérifié S + É). |
| Rôle et attributs | `0x036956F0` | Choix du **gabarit** via le sélecteur `REGENERATION_MANAGER_BASE` (vtable `+0x20` = `0x03204750` → `0x031FA460`). Ensuite : inversion de pied par rôle et génération des attributs avec les multiplicateurs du gabarit. |
| Création | `0x031EEAE0` → `0x036DF0A0` | Copie du bloc à `joueur + 0x150`. Le masque de rôle (`fiche + 0xE8`) devient le rôle préféré `joueur + 0x277`. |

Bloc de 69 octets :
- indices 0 à 14 : postes (GK 0, DL 2, DC 3, DR 4, DM 5, ML 6, MC 7, MR 8, AML 9, AMC 10, AMR 11, ST 12, WBL 13, WBR 14) ;
- indices 15 à 68 : attributs, dans l’ordre de `fm27-engine-tuner\crates\core\src\attrs.rs`, avec le pied gauche en 39 et le pied droit en 40.

L’ordre a été confirmé sur les gabarits : les gabarits de gardiens ont des multiplicateurs de 1,19 sur Prise de balle et 1,26 sur Réflexes, contre 0,15 pour les joueurs de champ.

## 3. Postes secondaires (tirage de la préparation)

Le poste principal est fixé à 20. La note secondaire vaut 15 + U{0..4}. La cascade de l’AMR (`0x031F40A2`) est faite de tests successifs et exclusifs :

| Poste ajouté | Probabilité depuis l’entrée de la cascade | Seuil |
|---|---:|---|
| `AML` | 14,29 % | `0x24924925` |
| `MR` | 28,57 % | `0x55555556` (1/3 des cas restants) |
| `WBR` | 4,76 % | `0x15555556` |
| `AMC` | 10,48 % | `0x33333334` |
| aucun | 41,90 % | — |

Cascade de l’AML (non symétrique) : AMR 16,67 %, ML 27,78 %, WBL 4,63 %, AMC 10,19 %, aucun 40,74 %.

Retouches ultérieures dans `0x03692640` :
- reconversion d’un milieu latéral à 18 vers l’aile, à une note de 10, 11 ou 12 (poids 25/25/50 %) ;
- plafonnement à 12 des postes offensifs si un poste défensif vaut 20.

## 4. Pieds : algorithme complet (`0x03694BD0`, vérifié par émulation)

### 4.1 Côté fort

- **Pieds déjà présents** : le meilleur pied est porté à 20.
- **Pieds absents** : le moteur compare G = max(DL, ML, AML, WBL) à D = max(DR, MR, AMR, WBR), le maximum étant calculé par `0x049F18F0` sur des octets signés.
  - **G ≤ D** : gaucher avec une probabilité de 1/35 (seuil `0x07507507`, soit 2,857 %).
  - **G > D** : gaucher avec une probabilité de 2/3 + 1/3 × 1/35 = 67,62 %. Si le getter `vtable + 0x3C0` renvoie au moins 15, cette probabilité devient 1/2 + 1/2 × 1/35 = 51,43 %.
- **Correction des latéraux** (`0x03695285`) : si DL ou DR vaut 20 et que le pied du même côté vaut au plus 14, les deux notes sont échangées.

### 4.2 Pied faible (cascade de tests de probabilité ≈ 1/k)

Calcul de m :
- m de base = 1. Il prend la valeur 0,667 ou 0,5 selon un identifiant de contexte de 8 à 24 lu dans la table `0x050E2138` (contexte non identifié).
- Pour un PA de 120 à 139, m est divisé par 1,25 ; à partir d’un PA de 140, il est divisé par 2,15.

Pour les newgens (drapeau 8 posé), k = int(base × m), avec base = 25, 4, 3 et 20.

| Test | Si tiré (pied faible gauche d’un droitier) | Si tiré (pied faible droit d’un gaucher) |
|---|---|---|
| 1/int(25m) | 16 + ⌊(U₀₋₃+U₀₋₃)/2⌋ → 16–19 | idem |
| sinon 1/int(4m) | 8 + ⌊(U₀₋₉+U₀₋₉)/2⌋ → 8–17 | 8 \| ⌊(U₀₋₇+U₀₋₇)/2⌋ → 8–15 |
| sinon 1/int(3m) | 8 \| ⌊(U₀₋₅+U₀₋₅)/2⌋ → 8–13 | 8 \| ⌊(U₀₋₃+U₀₋₃)/2⌋ → 8–11 |
| sinon 1/int(20m) | 1 + ⌊(U₀₋₁₃+U₀₋₁₃)/2⌋ → 1–14 | 1 + ⌊(U₀₋₁₀+U₀₋₁₀)/2⌋ → 1–11 |
| sinon | ⌊(CA+PA)/40⌋ + 5 + U₀₋₄ | idem |
| si le résultat est ≤ 7 | relevé à 8–12 avec p = 1/15 | relevé à 8–12 avec p = 1 % |

La branche « pied faible gauche » est plus généreuse (jusqu’à 17), ce qui avantage les droitiers. Quand k = int(…) vaut 1 ou 0, le test réussit toujours. C’est pourquoi, à partir d’un PA de 140, le pied faible ne descend jamais en dessous de 8.

### 4.3 Inversion par rôle (`0x036960D9–0x036961D7`)

Elle ne s’applique que si le drapeau 8 est posé, ce qui est toujours le cas pour les newgens. Le rôle r = 1 << `joueur+0x277` est retenu ; à défaut, c’est le masque du gabarit tiré.

| Rôle | Condition | Effet |
|---|---|---|
| InsideForward (bit 27), InsideWinger (bit 49) | AML > AMR et pied G > pied D, ou AMR > AML et pied D > pied G | Les pieds sont échangés : ailier inversé. |
| InsideWingBack (bit 44) | Même règle avec DL et DR | Échange : latéral inversé. |

La correspondance des bits avec les noms de rôles provient du catalogue local de `FM27TacticsDesktop` (`tactics_ui\catalog.json`, champ `flags`) : par exemple `InsideForward` = 134217728 = `0x8000000`.

## 5. Rôles : la table des gabarits

### 5.1 Structure (M)

La table est un vecteur de **1 172 gabarits** situé à `REGENERATION_MANAGER + 0x18 + 0x90` (instance relevée à `0x1F9FE1B7430` dans cette session). Chaque entrée contient :

| Offset | Contenu |
|---|---|
| `+0x00` | masque de rôle sur 64 bits (un seul bit) |
| `+0x08` | **poids** entier du tirage |
| `+0x0C` | zone : ID de nation (765, 769, 771, 776, 796, 133, 379, 2000169621, 2000169627) ou continent (`-1` à `-6`) |
| `+0x10` | 69 flottants : **multiplicateur par indice du bloc** (0 pour les postes) |
| `+0x124` | catégorie de poste |
| `+0x125` | classe de taille (0, 1 ou 2) |

Export complet : `fm27-gabarits-newgens.csv` (rôle, catégorie, zone, taille, poids, groupe dominant, 54 multiplicateurs nommés).

#### Vérification runtime en lecture seule

Sur le build FM27 vérifié, le vecteur actif contient 1 172 pointeurs uniques. Dans l’ordre du CSV, les poids, zones, catégories, classes de taille et 54 multiplicateurs correspondent aux données vanilla ; l’écart maximal des flottants est inférieur à 0,0005, dû à l’arrondi à trois décimales du CSV. Chaque masque de rôle lu ne contient qu’un bit ; la correspondance de tous ces bits avec les noms du CSV n’a pas été vérifiée dans cette comparaison.

La lecture n’a effectué aucune écriture et le vecteur est resté stable. `capacity_end == end` : il n’existe donc aucune capacité de pointeurs libre. L’intégration ne redimensionne pas ce vecteur : le wrapper vérifié lit une table de remplacement privée, et copie ses résultats dans les buffers du jeu avant de retourner. Les contrôles de version et de table s’effectuent avant toute substitution. Les constantes et le groupe choisi manuellement restent propres à la simulation de l’éditeur.

### 5.2 Sélection (`0x031FA460`, S)

1. **Catégories éligibles** (`0x01B8C910`) : toutes les catégories des postes **≥ 15** du joueur. Les catégories sont : 0 GK, 1 DL/DR, 2 DC, 3 DM, 4 MC, 5 ML/MR, 6 AMC, 7 AML/AMR, 8 ST, 9 WBL/WBR.
2. **Zone** :
   - continent de la nationalité, ou nation spécifique si elle est marquée (`+0x232` / `+0x22C`) ;
   - **à défaut** de gabarit correspondant, nouvelle recherche sans filtre de zone.
3. **Classe de taille** : ≤ 176, 177–185, ≥ 186 cm.
4. **Groupe dominant** (optionnel) : il est demandé quand le club a un responsable du recrutement des jeunes, via `0x0369DB10` → `0x018AF960`. Seuls les gabarits dont le groupe d’attributs dominant correspond sont gardés. Groupes : 3 physique, 4 attaque, 5 défense, 6 jeu sans ballon/vision, 7 technique, 8 passe, 9 coups de pied arrêtés, 1 équilibré.
5. **Tirage pondéré** par `+0x08` (PCG32, `(r × ΣP) >> 32`).

Poids totaux par catégorie, toutes zones confondues :

| Catégorie | Répartition des rôles (poids) |
|---|---|
| 7 AML/AMR | Winger 8001, InsideForward 3028, WideForward 1688, InsideWinger 1421, PlaymakingWinger 362 |
| 5 ML/MR | Winger 4466, WideMidfielder 2042, InsideWinger 1124, PlaymakingWinger 197 |
| 6 AMC | AdvancedPlaymaker 2217, AttackingMidfielder 2139, SecondStriker 1668, ChannelMidfielder 1245, FreeRole 108 |
| 8 ST | ChannelForward 2923, TargetForward 1654, CentreForward 1255, Poacher 1079, DeepLyingForward 979, FalseNine 289 |
| 4 MC | CentralMidfielder 5760, ChannelMidfielder 1366, AdvancedPlaymaker 1361, AttackingMidfielder 1309, MidfieldPlaymaker 303 |
| 3 DM | DefensiveMidfielder 2664, DeepLyingPlaymaker 2434, BoxToBoxMidfielder 1967, HalfBack 846 |
| 2 DC | CentreBack 2642, NoNonsenseCentreBack 2424, BallPlayingCentreBack 2139, OverlappingCentreBack 884, AdvancedCentreBack 747, WideCentreBack 29 |
| 1 DL/DR | WingBack 5449, InsideFullBack 1969, FullBack 1380, InsideWingBack 629, PlaymakingWingBack 135 |
| 9 WBL/WBR | WingBack 3947, AdvancedWingBack 1895, InsideWingBack 755, PlaymakingWingBack 8 |
| 0 GK | Goalkeeper 2801, BallPlayingGoalkeeper 764, NoNonsenseGoalkeeper 673 |

### 5.3 Effet du responsable des jeunes (exemple : Angleterre, 177–185 cm, catégorie 7)

Le filtre de groupe change complètement la répartition des rôles :

| Groupe demandé | Rôles possibles |
|---|---|
| aucun | Winger 60,6 %, InsideWinger 16,8 %, InsideForward 14,7 %, WideForward 7,9 % |
| 7 technique | Winger 55,1 %, InsideWinger 19,2 %, InsideForward 16,8 %, WideForward 9,0 % |
| 4 attaque | InsideForward 61,8 %, WideForward 38,2 % (repli sans zone) → environ 63 % de gauchers |
| 3 physique | Winger 100 % |
| 6 jeu | PlaymakingWinger 100 % (repli sans zone) |
| 1, 5, 8, 9 | aucun gabarit : pas de rôle, pas d’inversion (gauchers ≈ 2,86 %) |

Le style du responsable est obtenu par une jump table sur un champ du membre du staff. La correspondance exacte entre ce champ et le style affiché dans le jeu n’est pas établie.

## 6. Attributs (partiel)

Ce qui est établi (S, M) :
- La boucle `0x03696547` parcourt les 69 indices. Elle ignore les postes et les pieds (`0x016AB050`) et ne remplit que les valeurs absentes (hors 1–20).
- **Entrée de capacité** : le PA dans 1/3 des cas, sinon une valeur uniforme entre CA et PA. Elle est ensuite transformée en `x / xmm7 + xmm8 + xmm9`, puis combinée avec un deuxième tirage.
- La valeur est pondérée par le **multiplicateur du gabarit** pour cet indice (`[rbp + r15×4 + 0xD0]`). Le plancher monte pour certains indices quand certaines aptitudes de poste dépassent 14 (`maxss` à `0x036966D5`, `0x03696779`, `0x036967BA`).
- La passe `0x017BC710` vient ensuite.

Profils moyens (multiplicateurs pondérés) des rôles de la catégorie 7 :

| Rôle | Centres | Dribbles | Finition | Appels | Vision | Contrôle | Technique | Accélération | Vitesse | Passes | Force | Jeu de tête |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Winger | 1,06 | 1,16 | 0,92 | 1,07 | 0,90 | 1,05 | 1,13 | **1,33** | **1,29** | 1,01 | 0,78 | 0,71 |
| InsideForward | 0,98 | 1,17 | **1,08** | **1,24** | 1,03 | 1,21 | 1,21 | 1,20 | 1,09 | 1,07 | 0,79 | 0,77 |
| WideForward | 0,94 | 1,17 | 1,03 | 1,17 | 0,94 | 1,12 | 1,16 | 1,27 | 1,24 | 1,00 | 0,83 | 0,76 |
| InsideWinger | 0,97 | 1,20 | 0,94 | 1,05 | 1,09 | 1,21 | **1,24** | 1,22 | 1,07 | 1,10 | 0,77 | 0,69 |
| PlaymakingWinger | **1,15** | 1,12 | 0,95 | 1,21 | **1,23** | 1,21 | 1,24 | 1,04 | 1,00 | **1,24** | 0,81 | 0,73 |

**Non établi :**
- les constantes `xmm7`, `xmm8` et `xmm9` ;
- la fin de la boucle (environ 7 Ko de code entre `0x036967DE` et `0x0369D2FC`) ;
- la normalisation de `0x017BC710`.

Les **valeurs finales** des attributs ne sont donc pas calculées ici : moyenne, probabilité de dribble ≥ 15, corrélations. Pour les obtenir, il faudrait émuler `0x036956F0` avec un joueur temporaire réaliste, ou mesurer une promotion de jeunes.

## 7. Leviers pour diversifier les rôles

Cette section décrit les leviers sans rien modifier.

- **Poids des gabarits** (`+0x08`) : c’est le levier principal de la répartition des rôles. Par exemple, augmenter InsideForward, PlaymakingWinger ou WideForward dans la catégorie 7.
- **Multiplicateurs** (`+0x10`) : ils déterminent le profil d’attributs de chaque rôle.
- **Zones et classes de taille** : plusieurs combinaisons n’ont qu’un ou deux gabarits (par exemple, une seule option Winger à ≥ 186 cm pour la plupart des nations). Ajouter ou repondérer des entrées produirait plus de variété.
- **Seuils PCG32** de la cascade des postes et du pied (`0x07507507`, constantes 25/4/3/20, multiplicateurs 1,25/2,15) : ce sont des constantes du code.

La table est en mémoire et n’est pas exposée par l’éditeur officiel. Son fichier source sur disque n’est pas identifié. Une approche de type `fm27-engine-tuner`, qui modifie la table une fois chargée, est donc la piste la plus directe.

## 8. Limites

- Les distributions sont **calculées à partir du code et des données**, pas mesurées sur des promotions réelles.
- La part d’AMR principaux parmi les newgens, la distribution des tailles et le style des responsables des jeunes dépendent du club et du pays. Les tables sont conditionnelles à ces facteurs.
- La table de gabarits a été lue sur la partie chargée dans le processus en cours. Une autre base de données pourrait contenir d’autres entrées.
- Non identifiés :
  - le nom des continents `-1` à `-6` ;
  - les nations 379, 2000169621 et 2000169627 ;
  - le contexte de la table `0x050E2138` ;
  - le getter `vtable + 0x3C0`.

### Références locales

- Jeu : `E:\SteamLibrary\steamapps\common\Football Manager 27\fm_Data\Plugins\x86_64\game_plugin.dll` (RVA ci-dessus). Les vtables viennent du RTTI `.?AVREGENERATION_MANAGER@@` : COL `0x050A8320`, vtable du sous-objet `+0x18` à `0x050A81D8`.
- Noms des rôles et des nations : `fm_Data\FM27TacticsDesktop\releases\…\source\tactics_ui\catalog.json` et `game_db_names\*.json`.
- Ordre des attributs : `D:\Scratches\fm27-engine-tuner\crates\core\src\attrs.rs:196–256`.
- Éditeur : `Football Manager 27 Editor\shared\data\editor.fmf`, trame 50 (champs joueur, `Porl`).
