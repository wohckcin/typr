// The command palette. CI runs these on the macOS host (`nsh test --target macos --headless`), in a
// real AppKit window; they pass headless too. The later ones write
// cards: run them with TYPR_DATA_DIR pointing at a fresh folder, or they write into your own library.

import { expect, open, test } from "nsh/test";

const ROW = "Edit the selected card";

// Menu shortcuts (Save) need a desktop: headless is a phone unless told.
const newCard = async () => {
  const app = await open("..", { platform: "macos" });
  await app.waitFor("text:All cards");
  await app.keyboard.press("meta+k");
  await app.waitFor(ROW);
  await app.type("text:Jump to a deck, card, or command…", "new card");
  await app.keyboard.press("enter");
  await app.waitFor("text:Attach image…");
  return app;
};

test("the palette opens on its chord and Escape closes it", async () => {
  const app = await open("..");
  await app.waitFor("text:All cards");
  await app.keyboard.press("meta+k");
  await app.waitFor(ROW);
  expect(app.texts()).toContain("Review cards that are due");
  await app.keyboard.press("escape");
  await app.waitFor("text:All cards");
  expect(app.texts()).toContain("All cards");
});

test("typing narrows the palette and Return runs the row it is on", async () => {
  const app = await open("..");
  await app.waitFor("text:All cards");
  await app.keyboard.press("meta+k");
  await app.waitFor(ROW);
  // Settings is bound to `,`, and choosing it writes nothing.
  await app.type("text:Jump to a deck, card, or command…", "settings");
  await app.waitFor("Settings");
  await app.keyboard.press("enter");
  await app.waitFor("text:Theme");
  expect(app.texts()).toContain("Apply");
});

test("the shortcut panel lists the bindings and runs nothing", async () => {
  const app = await open("..");
  await app.waitFor("text:All cards");
  await app.keyboard.press("shift+/");
  await app.waitFor("Keyboard shortcuts");
  expect(app.texts()).toContain("Review cards that are due");
  await app.keyboard.press("enter");
  expect(app.texts()).toContain("Keyboard shortcuts");
  // The panel's search field has the keyboard here: with nothing in it, `?` still closes.
  await app.keyboard.press("shift+/");
  await app.waitFor("text:Keyboard shortcuts", { state: "gone" });
});

test("a command runs from the highlighted row", async () => {
  const app = await open("..");
  await app.waitFor("text:All cards");
  await app.keyboard.press("meta+k");
  await app.waitFor(ROW);
  // A fresh library lists its two decks, then the commands: the fifth row is "New card".
  for (let row = 1; row < 5; row++) await app.keyboard.press("down");
  await app.keyboard.press("enter");
  await app.waitFor("text:Attach image…");
  expect(app.texts()).not.toContain(ROW);
});

test("a command that starts with the query comes first, and commands come before cards", async () => {
  const app = await open("..");
  await app.waitFor("text:All cards");
  await app.keyboard.press("meta+k");
  await app.waitFor(ROW);
  // "Review new cards" holds "new card" too and is listed earlier: Return must run New card.
  await app.type("text:Jump to a deck, card, or command…", "new card");
  await app.keyboard.press("enter");
  await app.waitFor("text:Attach image…");
  await app.type("label:Card source", "gato");
  await app.press("role:button[Save]");
  await app.waitFor("text:Saved");
  await app.waitFor("text:Saved");
  await app.press("role:button[Close]");
  await app.waitFor("text:Attach image…", { state: "gone" });
  await app.keyboard.press("meta+k");
  await app.waitFor(ROW);
  const texts = app.texts();
  expect(texts).toContain("Cards");
  expect(texts.indexOf("Commands") < texts.indexOf("Cards")).toBe(true);
});

// These two write a card as well.
test("command-S saves from the source", async () => {
  const app = await newCard();
  await app.type("label:Card source", "sapo");
  await app.waitFor("text:Unsaved");
  await app.keyboard.press("meta+s");
  await app.waitFor("text:Saved");
});

// The bare letters the library binds, and the one history had: each stays text in the source.
test("command letters are typed into the source, not taken as commands", async () => {
  const app = await newCard();
  await app.type("label:Card source", "gato");
  for (const letter of "hsncoap") await app.keyboard.press(letter);
  await app.waitFor("id:preview-pane >> text:gatohsncoap");
  expect(app.texts()).not.toContain("Review history");
});
