# Changelog

This log tracks user-visible features and major architecture changes, including the project website. It is organized by release status; entries describe changes made to this repository.

## Unreleased

### Project website

- Added a standalone static landing page introducing Axiom, its local-first agent workflow, context and verification approach, and existing benchmark results.
- Organized the product story around its existing capabilities: focused context, explicit scope, evidence-backed delivery, local-first operation, and benchmark results. Kept the download call to action as a release placeholder.
- Established a cream-and-navy visual system with coral accents, original geometric Axiom artwork, Mango Grotesque headings, and Inter body text.
- Added desktop split-character heading entrances, bounded heading and illustration parallax, section seams, and Lenis 1.3.25 smooth scrolling. Mobile keeps native scrolling; reduced-motion preferences disable the motion effects.
- Reworked the hero with the supplied navy-and-ivory fluted glass wallpaper, double-scale Mango Grotesque headline, and simplified triangle mark. Removed the hero description, artwork, and action buttons, and made the transparent header stay at the top with contrast adapting to each section.
- Tightened the hero headline line spacing and pulled its left and bottom inset closer to the viewport edge across screen sizes.
- Bundled the supplied variable Mango Grotesque font with its included license. Added a site-wide film-grain overlay and sticky desktop section layers that rise over preceding content; mobile and reduced-motion preferences keep natural document scrolling.
- Kept the future software download destination as an explicit "coming soon" state until release links are provided.
- Added reduced-motion and narrow-screen behavior. Inter and the pinned Lenis script are loaded from their CDNs; the page remains usable if those resources are unavailable.
- Documented local preview instructions in the README. The website does not change the CLI, runtime, or agent integrations.
