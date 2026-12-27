# Design system

Quiet and small. The app should look like part of the system, not like a product page.

- **Mark:** a voice wave that ends in a text cursor. Source in `assets/source/logo.svg`; `pnpm assets` builds the rest.
- **Type:** IBM Plex Sans Thai, 400 and 500. 13.5 px in settings, 15 px in the bar.
- **Colour:** defined in `apps/desktop/src/styles.css`. Paper `#f7f6f2`, ink `#17211e`, accent green `#3f7d6e`,
  danger `#c23d24`. Dark: `#161b1a` and `#ecefec`. The accent marks state and never decorates.
- **Shape:** radius 6 and 10 px, one shadow, one-pixel lines.
- **Motion:** 120 and 200 ms, opacity and small movement. Off with reduced motion.
- **Icons:** Lucide. No emoji.
- **Words:** say what happens, in a short sentence. Thai and English for every string, in `src/i18n.ts`.

Avoid gradients, glass effects, glow, sparkles, card grids, badges and text that explains the obvious.
