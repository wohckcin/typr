# Full review fixes

Source: the full project review of 2026-12-22. All 20 findings are in scope. Each entry says what is wrong and what must be true afterwards.

## Must fix

1. **Template field edits vanish on navigation.** Jumping (⌘K), the sidebar and commands change the screen without asking, and field values live only in memory. After: field drafts are stored like text drafts and survive a restart, and every screen change out of a dirty editor asks save, discard or stay, then continues to the place the user asked for.
2. **Refused writes are silent.** After: a refused command with no handler of its own shows a toast, once. Trashing a card tells its refusal. "Save and leave" on a blank card keeps the editor open and says why.
3. **Mochi import cannot read a real Mochi export.** It reads an invented format. After: it reads a zip holding `data.json` (Transit JSON) or `data.edn`, version 2, plus media files.
4. **Markdown export does not survive re-import.** After: export then import reproduces the same cards, whatever blank lines they hold. Files without the separator import as before.
5. **Naming is quadratic or worse.** After: importing 10,000 distinct cards and importing 1,000 cards with one first line each take about 2 s in a release build, and renaming a deck re-renders only cards with a template in force.
6. **Table selection is invisible in light mode, and Shift-picked rows are never marked.** After: both are visible in light and dark, and distinct from each other.
7. **A narrow heatmap opens on January.** After: it opens scrolled to today, and earlier weeks stay reachable.

## Should fix

8. **The editor traps the user after a refused action that was not a save.** After: only a refused save keeps the editor open. Other refusals are toasts.
9. **Late replies replace the current screen, and text typed during a save is lost.** After: a reply to a request the user has moved on from is ignored, and a finished save clears the draft only if it is the text that was saved.
10. **A session lets one prompt be graded twice (Back then Forward), and Shuffle can show a sibling already revealed.** After: neither happens.
11. **"Review new N" ignores what was already learned today, and due counts go stale while the app is open.** After: every new count is capped by today's remaining allowance, counts follow the clock each minute and on focus, and a session with nothing in it says so.
12. **Every draft write rebuilds the snapshot, and starting a large session is quadratic.** After: draft writes publish no snapshot, and starting is linear.
13. **A saved view can switch to another deck when SQLite reuses the deleted deck's id.** After: it never does, and the view still says its deck is gone.
14. **Moving a plain card into a templated deck erases its text.** After: the text is kept until the user fills the fields.
15. **Accessibility gaps.** Filter rows lack a focus style. Template inputs lack names. Diagram masks need a mouse. "Merge group" and "Remove group" look enabled with nothing picked, and group buttons repeat one name. Checkbox and input borders are about 1.5:1 and 1.26:1, and the dark switch track 2.90:1. A pressed Ghost button loses its feedback in light. After: all are fixed, with controls at 3:1 or better.
16. **Tests that cannot fail, and TSX suites CI skips.** Five assertions pass a selector to `shows()`, which matches literal text. After: they can fail, and CI runs `tests/command.test.tsx` and `tests/library.test.tsx` and has a macOS job.
17. **`shell_over` is about 970 lines, and pages and components import each other.** After: navigation, the palette and the dialogs have their own files, and shared library logic sits below both layers.
18. **Docs contradict the code, and dead code remains.** After: DESIGN.md and README match, and code with no production caller is gone, with tests pointed at what ships.

## Nice to have

19. **Polish.** The editor header is flush with the dialog top. Default study text is smaller than its buttons. The table truncates tags and due dates beside an empty Card column. Dark progress tracks and tags are nearly invisible. Settings shows a "Cloud sync" switch for a feature that does not exist.
20. **Jump-to searches only a card's first line and shows raw Markdown.** After: it finds text on any side, shows plain text, and shows the second side's first line as the second line.

## Folded into finding 3

- An imported review dated in the future freezes a card, and an extreme date panics.
- One picture used by many cards is copied once per card and can fill the disk.
