## Agent skills

### Issue tracker

Issues are tracked in GitHub Issues (`Popoch39/better_clickup`) via the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Default vocabulary: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one root `GLOSSARY.md` and `docs/adr/`. See `docs/agents/domain.md`.

## UI and animations

- **Style : prendre exemple sur Sonora** ([`sonorahq/sonora`](https://github.com/sonorahq/sonora), client musical natif en Rust/gpui). Avant de concevoir ou retoucher un écran, un composant ou une interaction, regarder comment Sonora le fait (layout, hiérarchie, espacements, typo, couleurs, états hover/press/focus, transitions) et s'en inspirer. Lire son code avec `gh` (`gh api repos/sonorahq/sonora/contents/crates`) ou un clone dans le scratchpad. Sonora tourne sur un fork de gpui (`sonorahq/gpui`) : une API qu'il utilise peut ne pas exister dans notre version, l'adapter plutôt que la copier.
- **Animations soignées et optimisées, toujours.** Chaque changement d'état visible (apparition, changement de vue, hover, chargement, ouverture/fermeture) s'anime : courtes, easing naturel, rien de mou ni de gratuit. Optimisées : animer peu de propriétés, ne pas re-render toute la vue à chaque frame, pas d'allocation ni de calcul lourd dans la closure d'animation, pas d'animation en boucle qui tourne hors écran ou une fois l'état atteint.
- **Toujours vérifier gpui dans la doc et le code source avant d'écrire**, ne jamais deviner une API de mémoire. Version : celle que pinne gpui-kit (`gpui = "=0.3.0"`, ADR 0001). Sources locales : `~/.cargo/registry/src/index.crates.io-*/gpui-0.3.0/` (API d'animation dans `src/elements/animation.rs`, exemples `examples/animation.rs` et `examples/svg_animation.rs`), doc sur docs.rs/gpui/0.3.0, et les skills de gpui-kit dans `~/.cargo/git/checkouts/gpui-kit-*/38686fc/skills/` (`gpui-kit`, `gpui-kit-design-guides`).

## Code structure

- **Bien architecturé, toujours.** Une fonction fait une chose : pas de fonction à rallonge, découper dès qu'un bloc a un rôle nommable (construire un sous-élément, calculer un état, gérer un événement). Les `render` gpui restent courts et délèguent à des fonctions ou des composants (`RenderOnce`/`IntoElement`) par zone de l'écran.
- **Réutilisable** : un élément d'UI, un style ou une animation qui sert (ou servira clairement) à plusieurs endroits devient un composant ou un helper partagé, rangé dans un module dédié, au lieu d'être recopié. Chercher d'abord s'il existe déjà, dans le code du projet ou dans gpui-kit.
- **Modules découpés par responsabilité** : un fichier par écran ou composant, la logique (état, appels API, transformation de données) séparée du rendu. Pas de fichier fourre-tout.
- Découper pour la lisibilité et la réutilisation réelle, pas pour une abstraction spéculative : pas de trait, de générique ou de couche « au cas où ».
