// The library as a `nsh test` run sees it. The first test is run with no data folder, so the sidebar
// says the library is closed; the second with TYPR_DATA_DIR pointing at a fresh one. A Rust app's
// tests in TypeScript open the app's root with `open("..")`, and the steps are the same as a TSX
// app's.

import { expect, open, test } from "nsh/test";

test("a library that cannot open says so and still shows the app", async () => {
  const app = await open("..");
  await app.waitFor("text:/^Library closed/");
  // The rows are the app's navigation whatever the library's state.
  for (const label of ["Home", "Due today", "All cards"]) {
    expect(app.texts()).toContain(label);
  }
  await app.waitFor("role:button[Settings]");
  await app.waitFor("role:button[Trash]");
});

test("an empty deck offers the one action and says what is missing", async () => {
  const app = await open("..");
  // A library opened in a fresh folder is seeded with decks that hold no cards.
  await app.waitFor("role:treeitem[Flashcards]");
  await app.press("role:treeitem[All cards]");
  await app.waitFor("text:No cards yet");
  expect(app.texts()).toContain("New card");
  // Two controls: the header's button and the empty state's action under the sentence.
  expect(app.count("role:button[New card]")).toBe(2);
});
