## Agent skills

### Issue tracker

Issues are tracked in GitHub Issues (`Popoch39/better_clickup`) via the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Default vocabulary: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one root `GLOSSARY.md` and `docs/adr/`. See `docs/agents/domain.md`.

### Rust

- **Toujours charger les skills `rust-best-practices` et `rust-async-patterns`** avant d'écrire, modifier ou relire du code Rust, et suivre leurs consignes.

## UI and animations

- **Style : suivre la maquette Spatial, toujours, dès qu'on touche à l'UI.** Source : le canvas « Better ClickUp — design proposals » (https://claude.ai/artifact/X276SUVVUTCM6LZ9XWBiN5), boards `SpatialApp.dc.html` (coque, Board view, dock et drawer), `SpatialTask.dc.html` (page d'une Task) et `SpatialHome.dc.html` (Home et palette ⌘K). Les lire avec l'outil MCP `claude-artifacts` `read_file` (slug `f319a8b3-e016-4786-ab10-32be1afba7aa`, path `project/<board>` ; un fichier long arrive en plusieurs parties, suivre `next_offset`). Les autres propositions du canvas (Graphite, Paper, Sonora) sont écartées. Reproduire layout, hiérarchie, espacements, rayons, couleurs, typo (Inter pour le texte, Space Grotesk pour les titres et les nombres) et états hover/press/focus. Ce que la maquette ne couvre pas se déduit de son système (palette, rayons, easing `cubic-bezier(.2,.8,.2,1)` sur 140 à 260 ms) plutôt que de s'inventer. La maquette est du HTML/CSS : la traduire en gpui, sans chercher un équivalent ligne à ligne de chaque règle CSS.
- **Toujours charger le skill `gpui-kit`** avant d'écrire, modifier ou relire du code d'UI (gpui, composants, état, layout, animations), et suivre ses Coding Guides ; `gpui-kit-design-guides` en plus dès qu'il s'agit de rendu visuel.
- **Animations fluides, modernes et optimisées, toujours.** Chaque changement d'état visible (apparition, changement de vue, hover, chargement, ouverture/fermeture) s'anime : courtes, easing naturel, rendu lisse à 120 fps sans saccade, un rendu moderne (pas d'effet daté ni de transition sèche), rien de mou ni de gratuit. Optimisées : animer peu de propriétés, ne pas re-render toute la vue à chaque frame, pas d'allocation ni de calcul lourd dans la closure d'animation, pas d'animation en boucle qui tourne hors écran ou une fois l'état atteint.
- **Toujours vérifier gpui dans la doc et le code source avant d'écrire**, ne jamais deviner une API de mémoire. Version : celle que pinne gpui-kit (`gpui = "=0.3.0"`, ADR 0001). Sources locales : `~/.cargo/registry/src/index.crates.io-*/gpui-0.3.0/` (API d'animation dans `src/elements/animation.rs`, exemples `examples/animation.rs` et `examples/svg_animation.rs`), doc sur docs.rs/gpui/0.3.0, et les skills de gpui-kit dans `~/.cargo/git/checkouts/gpui-kit-*/38686fc/skills/` (`gpui-kit`, `gpui-kit-design-guides`).

## Performance

- **Viser 120 fps, toujours.** Une frame qui dépasse le budget de l'écran (8 ms à 120 Hz) est un bug, au même titre qu'un test rouge. Toute modification d'UI se juge aussi à ce qu'elle redessine par frame.
- **Ce qui s'anime vit dans une vue cachée.** gpui redessine toute vue hors d'une frontière `Entity::cached(style)` dès que la fenêtre est sale, et `request_animation_frame`, `transition`/`ease_control`, `with_animation`, `use_keyed_state` et le scroll notifient la vue courante. Une zone qui s'anime ou réagit au pointeur est donc une entité `Render` posée avec `.cached(Vue::layout())` par son parent (modèles : `ColumnView`, `TaskDrawer`, `Navigation`), pas un `RenderOnce` dans une grosse vue.
- **Règles des vues cachées** (`gpui-0.3.0/src/view.rs`) : la taille vient du style passé à `cached`, pas du contenu, donc seulement pour une zone de taille définie ; le cache ne saute que sur `cx.notify()` de la vue, donc elle `observe` chaque entité qu'elle lit ; une vue cachée redessinée redessine toutes ses descendantes, donc cacher les feuilles (colonnes, panneaux) et laisser leurs ancêtres non cachés et légers. Le `notify` d'une vue marque aussi sales tous ses ancêtres (`window.rs`, `mark_view_dirty`) : une feuille cachée sous un ancêtre caché se redessine avec toutes ses sœurs à chaque frame de l'une d'elles. Jamais de vue cachée dans une vue cachée.
- **Animations en boucle sans redessin** : une animation qui tourne tant qu'un état dure (shimmer, points d'attente) passe par un `svg()` avec `with_timed_transformation`, que la fenêtre fait avancer sans redessiner la vue (modèles : `Shimmer`, `LogoLoader`). Un `with_animation(...repeat())` notifie sa vue à chaque frame.
- **Ne pas faner une zone qui contient des vues cachées** : l'opacité et la position font partie de la clé du cache, donc un `fade_in` sur un ancêtre redessine toutes les vues cachées dessous à chaque frame du fondu. Poser `motion::veil_out` par-dessus à la place.
- **Pas de travail par frame hors de la zone qui bouge** : pas de `window.refresh()`, pas de `cx.notify()` sans changement d'état réel (comparer avant de notifier), pas de timer plus fréquent que ce que l'écran affiche, pas de calcul sur tout le board dans un `render` appelé à chaque frame.
- **Builds optimisés** : les profils de `Cargo.toml` (dépendances en `opt-level = 3` même en dev, release en LTO) font partie de la perf, ne pas les affaiblir. La fluidité se juge sur `cargo run --release`, mais c'est l'utilisateur qui le lance : pour vérifier une modif, s'en tenir à `cargo check`, `cargo clippy` et `cargo test` (profil dev). Ne lancer un build `--release` que sur demande.

## Code structure

- **Bien architecturé, toujours.** Une fonction fait une chose : pas de fonction à rallonge, découper dès qu'un bloc a un rôle nommable (construire un sous-élément, calculer un état, gérer un événement). Les `render` gpui restent courts et délèguent à des fonctions ou des composants (`RenderOnce`/`IntoElement`) par zone de l'écran.
- **Réutilisable** : un élément d'UI, un style ou une animation qui sert (ou servira clairement) à plusieurs endroits devient un composant ou un helper partagé, rangé dans un module dédié, au lieu d'être recopié. Chercher d'abord s'il existe déjà, dans le code du projet ou dans gpui-kit.
- **Modules découpés par responsabilité** : un fichier par écran ou composant, la logique (état, appels API, transformation de données) séparée du rendu. Pas de fichier fourre-tout.
- Découper pour la lisibilité et la réutilisation réelle, pas pour une abstraction spéculative : pas de trait, de générique ou de couche « au cas où ».
