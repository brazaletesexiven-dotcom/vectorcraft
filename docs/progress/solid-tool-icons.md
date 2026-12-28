# Solid tool icon option

Adds an opt-in Solid choice to the existing User Interface > Tool Icons preference. Thirty original geometric SVGs cover common tools. Remaining tools use Current icons. Classic remains the default and existing preferences are preserved. Tool identities, groups, order, shortcuts, accessibility labels and button geometry are unchanged. The registered prefs.set command selects the same option without GUI interaction.

All drawings use currentColor, with transparent cutouts instead of fixed white or black backgrounds, so the theme supplies ink and disabled colours. Assets and provenance are recorded individually in ASSETS.md. No reference screenshots are included or traced.

The icon choice is separate from the existing RISO paper fix and print-window layout. The upstream arrow-only PR #1976 is not imported or modified; this is an isolated local icon-set experiment on the approved 0.27.0 base. Existing main history was reviewed for icons.rs. The ordinary descriptive name Solid refers to filled silhouettes, not a third-party product.

Validation status: source/asset consistency and formatting only. Compilation, rendering, keyboard/AccessKit checks and tests are pending because the operator requested no further compilation. Extended the per-tool distinct/resolving-icon check to Solid and added preference persistence and catalog-refresh coverage, without running those tests.
