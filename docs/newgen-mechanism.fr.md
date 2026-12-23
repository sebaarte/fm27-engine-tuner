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

### 1.2 Pied faible et ambidextrie

Quand le jeu génère les deux pieds, il donne 20 au pied fort et au plus 19 au pied faible (§4.2). La probabilité de tirer **20 aux deux pieds est donc de 0 %**. Le tuner utilise un pied faible d’au moins 15 pour ses statistiques « deux pieds ». Ce seuil ne désigne pas nécessairement le libellé affiché par FM. Ces chiffres ne couvrent ni les joueurs aux pieds prédéfinis, ni leur progression en carrière.

Pour un droitier, le pied faible est le gauche ; c’est le cas de 34/35 des AMR **avant** inversion. Après inversion, les valeurs sont simplement échangées : la distribution de la note du pied faible ne change pas.

| Profil (CA/PA) | Moyenne | ≤ 7 | 8–12 | 13–14 | **≥ 15** | ≥ 16 | ≥ 18 |
|---|---:|---:|---:|---:|---:|---:|---:|
| CA 50 / PA 100 | 10,8 | 1,2 % | 83,3 % | 7,9 % | **7,6 %** | 5,4 % | 1,5 % |
| CA 60 / PA 130 | 11,4 | 1,0 % | 72,9 % | 16,4 % | **9,8 %** | 6,9 % | 1,9 % |
| CA 80 / PA 160 | 12,7 | 0 % | 50,0 % | 27,3 % | **22,7 %** | 14,5 % | 3,4 % |

Un PA ≥ 140 supprime totalement les pieds faibles très mauvais (≤ 7). Ces chiffres sont exacts pour le code décodé, et ont été contrôlés par émulation : χ² de 12 à 17 pour 18 degrés de liberté, écart maximal de 0,36 point.

Pour les **AMR**, en tenant compte aussi du 1/35 de gauchers initiaux, on obtient les probabilités suivantes. La colonne Elite suppose que la règle de pied faible du §7.3 est active.

| CA / PA | FM : ≥ 15 | Elite : ≥ 15 | FM : ≥ 18 | Elite : ≥ 18 |
|---|---:|---:|---:|---:|
| 50 / 100 | 7,51 % | 2,02 % | 1,50 % | 0,06 % |
| 60 / 130 | 9,63 % | 2,16 % | 1,88 % | 0,08 % |
| 80 / 160 | 22,38 % | 6,49 % | 3,41 % | 1,15 % |

Pour les AMR de PA ≥ 140, les effectifs de référence d’Elite donnent 17 joueurs sur 262 à 15 ou plus, dont 3 à 18 ou plus. Le réglage à 70 % de gauchers change le côté du pied fort, pas ces proportions.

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

### 4.4 Réglage du pied préféré par poste dans le tuner

Dans **Newgens → Probability distributions**, chaque poste principal propose **FM** (aucune intervention), **Left** (100 % de gauchers), **Right** (0 %) ou **Custom %**. Le choix est indépendant de la zone, de la taille et du rôle. Par exemple, `AMR = 75` et `AML = 20` visent respectivement 75 % et 20 % de gauchers **après** les inversions du jeu. Ce sont des probabilités, pas des quotas par promotion.

Sur le build vérifié, le hook cible uniquement l’appel à `0x017BC710` en `0x031EE871` dans la finalisation des newgens. Le jeu a déjà converti les notes d’attributs sur 100 (`0x0369378E` et suite). Après la normalisation originale, juste avant la copie en `0x031EE876`, le tuner peut échanger les octets 39 et 40 du bloc (`premier argument + 8`, soit `joueur + 0x150`). Le tirage est dérivé des attributs générés sans consommer le générateur aléatoire du jeu. Le hook exige deux pieds initialement absents (masque du cinquième argument), deux notes valides et un seul poste à 20. À égalité des pieds, il ne change rien.

**Save** conserve les règles dans `newgen_params.cfg`. **Deploy Newgens** les place en tête du CSV déployé, par exemple `# left_foot_pct.AMR = 75`. Les deux options du §7.3 utilisent le même mécanisme. Installer le plugin mis à jour puis redémarrer FM27 après déploiement. Les constantes de simulation ne sont pas appliquées. Ces repères proviennent de l’analyse statique du build indiqué, pas de mesures sur une promotion en jeu.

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

**Côtés dans le tuner.** Les 335 lignes communes DL/DR, AML/AMR et WBL/WBR sont dédoublées à l’ouverture des anciens fichiers, soit 1 507 lignes éditables pour les 1 172 gabarits d’origine. L’éditeur conserve des identifiants distincts et les mêmes valeurs initiales. Le sélecteur lit les postes à `joueur + 0x150` (`0x01B8C935` puis `0x04C71FA0`). Le tuner lui présente uniquement le côté le mieux noté de chaque paire éligible, y compris pour un poste secondaire, en conservant les catégories natives 1, 7 et 9. Une égalité entre deux côtés éligibles laisse le tirage au jeu.

**Continents.** Le sélecteur prend l’opposé de l’identifiant du continent (`0x031FA6AC–0x031FA6BA`, champ `+0x0C`). Les six enregistrements consécutifs de `shared\data\database\db\2700\2700_fm\lang_db.dat` donnent les correspondances suivantes :

| Zone | Nom anglais FM27 | Continent |
|---|---|---|
| `-1` | Africa | Afrique |
| `-2` | Asia | Asie |
| `-3` | Europe | Europe |
| `-4` | North America | Amérique du Nord |
| `-5` | Oceania | Océanie |
| `-6` | South America | Amérique du Sud |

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
- La boucle lit un premier coefficient en `0x03696694` (`[rbp + r15×4 + 0xD0]`). Le plancher monte pour certains indices quand certaines aptitudes de poste dépassent 14 (`maxss` à `0x036966D5`, `0x03696779`, `0x036967BA`).
- Le **multiplicateur du gabarit** vient d’un autre tableau. Le sélecteur appelé en `0x03696066` copie ses 69 flottants dans le tampon du joueur courant (`[rbp - 0x44]`). Si les conditions du jeu sont réunies, la boucle lit le multiplicateur en `0x03696A77`, puis multiplie la valeur en `0x03696A92` et la borne entre 1 et 20.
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
- le reste de la boucle après l’application du multiplicateur ;
- la normalisation de `0x017BC710`.

Les **valeurs finales** des attributs ne sont donc pas calculées ici : moyenne, probabilité de dribble ≥ 15, corrélations. Pour les obtenir, il faudrait émuler `0x036956F0` avec un joueur temporaire réaliste, ou mesurer une promotion de jeunes.

## 7. Quand le tableau affiche 100 %

### 7.1 Un gabarit ou un rôle ?

**Chance** compare le poids d’une ligne au poids total des lignes du même poste, de la même zone et de la même classe de taille. **Role mix** additionne les poids des lignes qui portent le même rôle. Pour comparer les deux affichages, sélectionner une seule zone et une seule taille.

Dans les 1 172 lignes d’origine, avant séparation des côtés et sans filtre du responsable des jeunes :

| Taille masculine | Groupes non vides | Une seule ligne | Un seul rôle |
|---|---:|---:|---:|
| ≤ 176 cm | 118 | 11 | 12 |
| 177 à 185 cm | 147 | 7 | 9 |
| ≥ 186 cm | 122 | 40 | 41 |
| Total | 387 | 58 | 62 |

Chez les grands joueurs, 40 groupes sur 122 n’offrent qu’un gabarit. Ce décompte donne le même poids à chaque groupe, pas à chaque joueur généré. Parmi les 58 groupes à une ligne, 12 concernent les MC, 9 les pistons et 8 les ailiers offensifs.

- **Angleterre, AMR, ≥ 186 cm** : la seule ligne est `Winger` (poids 40). Le jeu reprend les mêmes multiplicateurs à chaque tirage dans ce groupe. Les notes restent variables (§6). Porter le poids à 80 ne change pas les 100 %.
- **Allemagne, même poste et même taille** : deux lignes `Winger` pèsent 60 et 44. Elles ont 57,7 % et 42,3 % de chances. Le rôle reste `Winger` à 100 %, mais les multiplicateurs peuvent changer.
- **Angleterre avec un deuxième poste AMC à 15 ou plus** : le gabarit `AttackingMidfielder` de poids 20 rejoint le `Winger` de poids 40. Le rôle `Winger` tombe à 66,7 %. Un filtre de recrutement peut au contraire écarter des lignes, ou provoquer un repli sur d’autres zones (§5.3).

### 7.2 Préréglage Elite

Dans **Newgens**, choisir **Elite preset…** puis **Apply Elite**. La confirmation remplace la table et les règles de jeu, y compris les modifications personnelles. Elle conserve les constantes de simulation. Le préréglage repart toujours de la référence, sans cumuler les changements. **Ctrl+Z** restaure l’état précédent en une fois. **Save** conserve le travail local. L’import et l’export CSV de l’éditeur portent uniquement sur les gabarits.

Le préréglage ajoute 200 lignes aux 1 507 lignes séparées par côté. Chacun des 508 groupes non vides conserve son poids total et propose au moins deux rôles avant le filtre du responsable. Aucun groupe vide n’est créé. Les probabilités restent conditionnelles aux postes et aux filtres du §5.2.

| Poste | Réglage |
|---|---|
| AML et AMR | Chaque groupe propose `Winger`, `InsideForward` et `InsideWinger`. Les deux rôles intérieurs reçoivent ensemble 72 % du poids de ces trois rôles à gauche et 60 % à droite, répartis à environ 55/45. Les autres rôles gardent leur poids. |
| DC | Une variante `Relanceur` de `BallPlayingCentreBack` dans chacun des 33 groupes existants. Elle privilégie passes, contrôle, technique, vision et sang-froid, en contrepartie de coefficients physiques et défensifs plus faibles. |
| MC et DM | Les 42 groupes MC réservent environ un quart du poids à un profil combinant dribbles et tacles. Les spécialistes restent disponibles. Les DM `BoxToBoxMidfielder` gagnent en dribbles. |
| DL, DR et pistons | Les rôles `WingBack`, `AdvancedWingBack` et `PlaymakingWingBack` favorisent davantage dribbles et appels. La vitesse de pointe ne change pas. |
| AMC et ST | Accélération : −0,10 en AMC au profit de la vision, du contrôle et du sang-froid. En ST : −0,12 au profit du volume de jeu (+0,07) et de la puissance (+0,05). Ce sont des coefficients, pas des points sur 20. |
| GK et autres groupes | Les cinq groupes de gardiens sans `BallPlayingGoalkeeper` lui réservent environ 20 %. Les autres groupes à rôle unique reçoivent une alternative du même poste et de la même taille. |

Exemple anglais du §7.1 sans poste secondaire : les 40 points de poids de l’AMR deviennent **16 `Winger`, 13 `InsideForward`, 11 `InsideWinger`**. Toutes zones et tailles confondues, les deux rôles intérieurs passent de 30,7 % du poids à 51,5 % en AMR et 61,8 % en AML. Ces proportions sont des choix de réglage. La base renseigne les pieds et les attributs, pas les fréquences de tirage de ces rôles.

**DC relanceurs.** Parmi 1 142 DC masculins de CA ≥ 120 aux trois notes renseignées, 465 ont au moins 12 en passes, contrôle et sang-froid. Pour limiter l’effet des petits échantillons nationaux, on ajoute au calcul de chaque pays l’équivalent de 100 joueurs au taux global (40,7 %). Les cibles du rôle `BallPlayingCentreBack` sont de 52 % en France, 48 % en Angleterre, 46 % en Espagne, 40 % en Italie, en Arabie saoudite et dans la zone 379, et 39 % en Allemagne. Les autres zones visent 35 %. Le poids entier entraîne des arrondis. Si le rôle existe déjà, la variante `Relanceur` reçoit environ 40 % de sa part. Sinon, elle reçoit toute cette part. Le seuil de trois notes sert de repère, pas de définition officielle du rôle.

### 7.3 Pieds et deuxième aile

Les références sont les joueurs masculins de la base **27.0.0** ayant un seul poste à 20. La table et le plugin ciblent **27.2.1 Windows x64**. Les règles s’appliquent à tous les newgens admissibles, sans filtre de sexe, de pays ou de niveau. Les taux ne sont pas des quotas par promotion.

- **Pied préféré** : le préréglage prend pour référence les gauchers de CA ≥ 120 aux pieds distincts. Il vise 86 % de droitiers en AML. En AMR, la cible de **70 % de gauchers** dépasse volontairement les 53 % observés. Les DL et WBL restent surtout gauchers (97 % et 83 %). Aucun gaucher n’apparaît parmi les 336 DR et 62 WBR mesurés. On conserve 1 % et 2 % de gauchers pour ne pas les exclure. Ces réglages s’appliquent après l’inversion liée au rôle, même aux jeunes de faible potentiel.
- **Weak foot by position & PA** (`# elite_weak_foot = 1`) : le finaliseur lit le potentiel du joueur temporaire en `+0x266` (écriture en `0x031EE601`, lecture du jeu en `0x03694E5F`). Il tire la note du pied faible dans les effectifs observés par poste et PA fixe : 1 à 119, 120 à 139, 140 à 200. Pour les ML, MR, WBL et WBR, les deux dernières tranches sont regroupées, faute d’effectifs. Seules les notes renseignées de 1 à 19 sont tirées. Le pied fort garde sa note. À PA ≥ 140, la part sous 8 atteint ainsi 40,4 % chez les gardiens, 15,0 % chez les DC et 5,3 % chez les MC, au lieu de 0 % dans le modèle natif étudié.
- **Both wings ≈ 41%** (`# elite_both_wings = 1`) : chez les jeunes AMR de référence nés de 2008 à 2010, 40,9 % ont au moins 15 en AML. On utilise aussi ce repère pour l’autre côté. Après le choix du rôle, si l’aile opposée vaut moins de 15, le finaliseur lui attribue 15 à 19 dans 31 % des cas pour un AMR et 29 % pour un AML. Avec les tirages initiaux du §3, on obtient environ 40,9 % sur chaque aile. Les autres postes ne changent pas.

Les deux interrupteurs sont indépendants et globaux. Les parts sous 8 et à partir de 15 affichées près du poste suivent le PA de l’aperçu. Les tableaux de simulation plus bas décrivent le tirage **avant** ces corrections. Les règles du finaliseur respectent les conditions du §4.4. Elles ne touchent ni à la CA, ni au PA, ni aux joueurs déjà créés.

Pour appliquer les changements, mettre le plugin à jour, cliquer sur **Deploy Newgens** puis redémarrer FM27. Pour revenir à la génération d’origine, choisir **Reset to vanilla**, redéployer puis redémarrer. Ce retour ne modifie pas les promotions déjà générées.

### 7.4 Profils atypiques

**Atypical profiles 7.5%** (`# elite_atypical = 1`) est actif dans Elite. On peut aussi l’activer seul, sans remplacer ses gabarits. Pour conserver un ancien réglage personnalisé, activer ce bouton et régler `AMR` sur 70 au lieu de réappliquer Elite.

Le tirage concerne les joueurs pour lesquels FM a choisi un gabarit et qui ont **un seul poste à 20**, quel que soit leur potentiel. Un échange renforce un groupe d’attributs et en affaiblit un autre. Sur 1 000 joueurs admissibles, on attend en moyenne :

| Tirage | Probabilité | Joueurs sur 1 000 |
|---|---:|---:|
| Aucun échange | 92,5 % | 925 |
| Un échange | 5,5 % | 55 |
| Deux ou trois échanges | 2 % | 20 |

Les **2 % sont compris dans les 7,5 %**. Le plugin tire deux ou trois échanges à parts égales. Si trois échanges sont impossibles, il en applique deux. C’est notamment le cas des gardiens et des défenseurs centraux. Si les coefficients d’un gabarit personnalisé empêchent même le minimum prévu, le plugin ne modifie rien et signale le problème dans le journal.

**Comment les groupes sont formés.** Le plugin utilise 25 des 28 axes d’entraînement individuel [relevés dans l’interface de FM27 par la communauté](https://github.com/bikeracer4487/fm27-lineup-optimizer/blob/main/docs/Research/fm27-individual-training-focuses-and-roles.md#2-the-focuses-and-their-attributes). Il exclut `Long Throws`, `Penalty Taking` et `Corner Taking`. Les affinités et les fusions sont des choix du préréglage, pas des règles de FM.

Chaque axe a une affinité avec le poste principal. Un axe hors sujet exclut le groupe entier (`Shooting` pour un DC). Un groupe qui contient un axe typique peut seulement perdre du poids (`Ball Control` pour un ailier). Seuls les groupes composés d’axes utiles mais moins attendus peuvent en gagner. Les deux côtés d’un même poste ont les mêmes affinités.

Un groupe réunit **un à trois axes cohérents** : par exemple, `Tackling` et `Marking`, jamais `Pressing` et `Passing`. Chaque groupe modifie **au moins quatre attributs distincts**. Un attribut ne change qu’une fois par joueur. Entre le plus petit et le plus grand groupe de ce joueur, l’écart ne dépasse pas un attribut. Le nombre total d’attributs renforcés et celui des attributs affaiblis diffèrent aussi d’un au maximum.

| Exemple possible | Qualités favorisées | Qualités moins favorisées |
|---|---|---|
| Milieu défensif à l’aise sous pression | Dribbles, décisions, contrôle, technique, collectif, sang-froid, concentration | Volume de jeu, accélération, puissance, endurance, vitesse, détente |
| Latéral créatif | Centres, passes, vision, décisions, technique, inspiration | Jeu de tête, marquage, tacles, courage, agressivité, concentration |
| Ailier puissant dans les airs | Jeu de tête, puissance, détente, courage | Accélération, vitesse, équilibre, agilité |

Dans le premier exemple, `Ball Control` et `Ball Retention` se partagent le contrôle de balle. Il compte une seule fois, soit sept attributs renforcés contre six affaiblis. Ni les passes ni la vision ne reçoivent de bonus : le milieu peut être très à l’aise sous pression sans devenir meneur de jeu.

Le plugin répartit le même poids entre les deux groupes de chaque échange. Il vise une variation de 0,20 à 0,35 par coefficient et la réduit si une baisse risque de passer sous 0,35 ou une hausse de dépasser 3. Un coefficient nul reste nul. Seule la copie du gabarit propre au joueur change, avant la normalisation (§6). Le rôle, les pieds, la CA et le PA restent inchangés. Le tirage ne garantit ni les notes finales ni un quota par promotion.

## 8. Limites

- Les distributions sont **calculées à partir du code et des données**, pas mesurées sur des promotions réelles.
- La part d’AMR principaux parmi les newgens, la distribution des tailles et le style des responsables des jeunes dépendent du club et du pays. Les tables sont conditionnelles à ces facteurs.
- La table de gabarits a été lue sur la partie chargée dans le processus en cours. Une autre base de données pourrait contenir d’autres entrées.
- Non identifiés :
  - les nations 379, 2000169621 et 2000169627 ;
  - le contexte de la table `0x050E2138` ;
  - le getter `vtable + 0x3C0`.

### Références locales

- Jeu : `E:\SteamLibrary\steamapps\common\Football Manager 27\fm_Data\Plugins\x86_64\game_plugin.dll` (RVA ci-dessus). Les vtables viennent du RTTI `.?AVREGENERATION_MANAGER@@` : COL `0x050A8320`, vtable du sous-objet `+0x18` à `0x050A81D8`.
- Noms des rôles et des nations : `fm_Data\FM27TacticsDesktop\releases\…\source\tactics_ui\catalog.json` et `game_db_names\*.json`.
- Ordre des attributs : `D:\Scratches\fm27-engine-tuner\crates\core\src\attrs.rs:196–256`.
- Éditeur : `Football Manager 27 Editor\shared\data\editor.fmf`, trame 50 (champs joueur, `Porl`).
