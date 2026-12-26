# Typography Polish Design

## Intent & Why

`typr` uses the native platform UI font everywhere, with strong color and layout token discipline, but typography is still assembled ad hoc at call sites. Numbers use proportional glyphs across stats, counts, and tables; large `28pt` titles and stat figures have untuned tracking; card prose and the markdown source editor use default leading; and secondary headings vary subtly between screens.

This pass establishes a semantic `ui::typography` foundation inside the existing native-font visual world so hierarchy, alignment, and reading comfort are consistent across every screen.

## Goals, Non-Goals & Anti-Goals

**Goals**
- Centralize named typographic roles and metrics in `crates/typr/src/ui/foundation/typography.rs` (re-exported as `ui::typography`).
- Apply `tabular_nums()` to every numeric surface (Dashboard stat figures and review counts, deck progress/due badges, sidebar tree counts, data table cells, review progress, Settings numeric readouts, and history/diagnostics timings).
- Tune tracking and line-height by role: tightened tracking on `28pt` display titles and big stat numbers; comfortable reading line-height on card prose (`TextView`), review prompts/answers (scaling with `PreviewFontSize`), and the markdown source editor (`1.8×` line-height via `nsh_base::editor`'s `line_height` prop).
- Apply monospace consistently to keycaps (`Keycap`), file paths (Settings → Library & Diagnostics), and code/shortcut readouts.
- Apply `text_pretty()` to multi-line body descriptions, empty states, and review summary copy to prevent orphan trailing words.
- Unify section and subsection heading roles across Dashboard, Settings, Editor inspector/dialogs, Jump-to, Sidebar, and Trash.

**Non-Goals**
- Bundling or switching to custom web/display fonts (native platform UI font stays authoritative).
- Redesigning screen layouts, spacing scales, colors, or control heights.
- Adding user-facing font family pickers beyond the existing `PreviewFontSize` setting.

**Anti-Goals**
- Introducing raw `px(...)` or font-size literals in `pages/`, `components/`, or `shell/` (must pass `scripts/check-tokens.sh` and `tests/tokens.rs`).
- Breaking `PreviewFontSize` reactivity in Study, Editor preview, or Settings live preview.
- Breaking Dynamic Type / font scaling or introducing clipped/wrapped text at `720×520`, `960×640`, or `1728×1080`.

## Constraints

- **NSH 0.11 API**: `Styled` provides `font_weight`, `line_height(LineHeight)`, `letter_spacing(AbsoluteLength)`, `font_family`, `tabular_nums`, `text_pretty`, and `text_xs`/`text_sm`/`text_base`/`text_xl`/`text_size`. `nsh_base::editor` exposes `font_size`, `line_height`, and `font_family` props.
- **Token hygiene**: All `px(...)` lengths (tracking offsets, editor font/line-height) live in `crates/typr/src/ui/foundation/`.
- **Design Guides**: Preserve native platform UI font for chrome, monospace for code/paths/keycaps, tabular numerals for comparable numbers, and token-only foreground colors.

## Approaches Considered

- **Approach A — Semantic `ui::typography` foundation + UI/page migration (Selected)**: Add `ui::foundation::typography` with named roles and styling helpers, update `ui/components` (`editor`, `text_view`, `status`, `rows`, `data_table`, `tree`, `jump_to`), and migrate `pages/` and `components/` onto those roles. Trade-off: broader file touch up front, but establishes one source of truth that prevents future typographic drift.
- **Approach B — In-place tweaks via `tokens.rs` + direct call-site edits**: Add raw tracking/leading constants to `tokens.rs` and scatter `.tabular_nums()`/`.letter_spacing()` calls across screens. Rejected because screens would keep hand-assembling size + weight + color combinations and could drift again.

## Typographic System (`ui::typography`)

| Role | Size | Weight | Tracking | Line-height | Extra | Used on |
|---|---|---|---|---|---|---|
| `page_title` | `28pt` (`deck_title_size`) | Bold | `-0.6pt` | `1.2×` | — | Deck title, Dashboard `"Home"`, Trash title, `inline_heading_button` |
| `big_number` | `28pt` (`big_number_size`) | Bold | `-0.6pt` | `1.15×` | `tabular_nums` | Dashboard stat card values |
| `section_title` | `text_base` (16pt) | Semibold | `-0.2pt` | `1.35×` | — | Dashboard `"Activity"` / `"Decks"`, Settings section titles, Review summary heading (`text_xl` bold kept for completion hero with `-0.4pt` tracking) |
| `subsection_title` | `text_sm` (14pt) | Semibold | default | `1.4×` | — | Dialog titles, Editor inspector headings, Settings card row titles |
| `body` / `body_pretty` | `text_sm` (14pt) | Normal | default | `1.5×` | `text_pretty` on descriptions & empty states | General UI copy, descriptions, empty states |
| `prose` | `text_sm` (14pt) / `PreviewFontSize` | Normal | default | `1.6×` | — | `TextView` card prose, Study prompt/answer bands, Settings live preview |
| `editor_source` | `14pt` | Normal | default | `25pt` (`~1.8×`) | theme `font_mono` / `"monospace"` | `ui::editor` markdown source editor |
| `meta` | `text_xs` (12pt) | Normal | default | `1.4×` | `muted_foreground` | Captions, timestamps, helper copy, heatmap labels |
| `eyebrow` / `table_header` | `text_xs` (12pt) | Medium | `+0.2pt` | `1.35×` | `muted_foreground` | Sidebar section headers, Jump-to group headings, `DataTable` column headers, Inspector field labels |
| `mono` | `text_xs` / `text_sm` | Normal | default | `1.45×` | theme `font_mono` / `"monospace"`, `tabular_nums` | Keycaps, Library & Diagnostics file paths, slow-command timings |
| `numeric` modifier | inherits | inherits | default | inherits | `tabular_nums` | Badges, sidebar tree counts, deck progress/due counts, table numeric columns, review counters |

## Verification & Builder Discretion

- **Tests**: Pass `cargo test` (including `tests/tokens.rs`, `tests/appearance.rs`, `tests/a11y.rs`, `tests/ui_gallery.rs`) and add targeted unit/integration tests asserting the `ui::typography` roles, tabular numerals on key numeric elements, and editor/prose line-height.
- **Visual check**: Verify rendered screens in Light and Dark via `nsh test` / host captures (when available) across `1728×1080`, `960×640`, and `720×520`, and update `DESIGN.md` to remove the resolved `1.8` editor line-height limitation.
- **Left to the builder**: Exact Rust trait/helper ergonomics in `ui::typography` (extension trait vs constructor functions) that fit `typr`'s existing `Styled` chaining style cleanly, plus minor per-screen opt-ins where a role needs `truncate()` or reactive text.
