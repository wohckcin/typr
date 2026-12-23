#!/usr/bin/env bash
# Refuses a literal or a base control in a screen.
#
# A screen draws with the tokens in `crates/typr/src/ui` (colours by role, radii, type and spacing
# from the Tailwind scale), and with the app's own components, never with a `nsh_base` control or a
# number of its own. The `ui` layer is where those values are named, so it is not checked here.
#
# It also refuses an import that points up out of `components` (to `pages` or `shell`) or out of
# `scope` (to `components`, `pages` or `shell`).
#
# Usage: scripts/check-tokens.sh [file...]
#   No arguments checks the screens this change covers. A file named on the command line is
#   checked in place, which is how the test proves the check refuses one.
set -uo pipefail

screens=(
  crates/typr/src/shell/mod.rs
  crates/typr/src/shell/dashboard.rs
  crates/typr/src/shell/dialogs.rs
  crates/typr/src/shell/palette.rs
  crates/typr/src/shell/screen.rs
  crates/typr/src/shell/screens.rs
  crates/typr/src/shell/store_bridge.rs
  crates/typr/src/shell/navigation.rs
  crates/typr/src/shell/navigator.rs
  crates/typr/src/shell/study.rs
  crates/typr/src/shell/editor.rs
  crates/typr/src/shell/menu.rs
  crates/typr/src/components/sidebar.rs
  crates/typr/src/components/card_text.rs
  crates/typr/src/components/child_decks.rs
  crates/typr/src/components/deck_header.rs
  crates/typr/src/components/filter_popover.rs
  crates/typr/src/components/selection_bar.rs
  crates/typr/src/pages/dashboard.rs
  crates/typr/src/pages/grid.rs
  crates/typr/src/pages/library.rs
  crates/typr/src/pages/notebook.rs
  crates/typr/src/pages/table.rs
  crates/typr/src/pages/editor/mod.rs
  crates/typr/src/pages/editor/events.rs
  crates/typr/src/pages/editor/diagram.rs
  crates/typr/src/pages/editor/dialogs.rs
  crates/typr/src/pages/editor/fields.rs
  crates/typr/src/pages/editor/inspector.rs
  crates/typr/src/pages/editor/moving.rs
  crates/typr/src/components/embed.rs
  crates/typr/src/pages/diagnostics.rs
  crates/typr/src/pages/history.rs
  crates/typr/src/pages/keymap.rs
  crates/typr/src/pages/settings.rs
  crates/typr/src/pages/study.rs
  crates/typr/src/pages/trash.rs
)

# The styled layer: files whose path has `typr/src/ui/` declare no keys or roles; nsh_base owns them.
renderer=()
lower=()
if [ "$#" -gt 0 ]; then
  screens=("$@")
  lower=("$@")
  for file in "$@"; do
    case "$file" in
      */typr/src/ui/*) renderer+=("$file") ;;
    esac
  done
else
  while IFS= read -r file; do renderer+=("$file"); done < <(find crates/typr/src/ui -name '*.rs' | sort)
  while IFS= read -r file; do lower+=("$file"); done < <(find crates/typr/src/components crates/typr/src/scope -name '*.rs' | sort)
fi

# Any pixel length or colour constructor written directly in a screen (`px(..)`, `rgb(..)`, `hsla(..)`).
literal='\b(px|rgb|rgba|hsl|hsla)\('
# Any `nsh_base` import or qualified reference other than `use nsh_base::(theme|tokens_of)`.
base='use nsh_base::|nsh_base::'

status=0
for file in "${screens[@]}"; do
  if [ ! -f "$file" ]; then
    echo "check-tokens: $file is missing" >&2
    status=1
    continue
  fi
  if hits=$(grep -nE "$literal" "$file"); then
    echo "check-tokens: $file writes a literal; take it from crates/typr/src/ui:" >&2
    printf '%s\n' "$hits" | sed "s|^|  $file:|" >&2
    status=1
  fi
  if hits=$(grep -nE "$base" "$file" | grep -vE 'use nsh_base::(theme|tokens_of)' ); then
    if [ -n "$hits" ]; then
      echo "check-tokens: $file uses a base control; use the app's ui component:" >&2
      printf '%s\n' "$hits" | sed "s|^|  $file:|" >&2
      status=1
    fi
  fi
done

# Key bindings and roles come from the nsh_base control a component wraps.
bound='on_key_with\(|\.role\('
for file in "${renderer[@]}"; do
  [ -f "$file" ] || continue
  if hits=$(grep -nE "$bound" "$file"); then
    echo "check-tokens: $file handles keys or roles; leave them to the nsh_base control it wraps" >&2
    printf '%s\n' "$hits" | sed "s|^|  $file:|" >&2
    status=1
  fi
done

# Prints each import of a layer in `above`: the layer's name as a word in a `use`, which may run over
# several lines, or `layer::` anywhere else. A `//` comment may name one.
imports='
  { sub(/(^|[[:space:]])\/\/.*/, "") }
  !joined && /^[[:space:]]*(pub(\([^)]*\))?[[:space:]]+)?use[[:space:]]/ { joined = 1; first = NR; text = "" }
  joined {
    text = text " " $0
    if (!/;/) next
    joined = 0
    if (text ~ "[^A-Za-z0-9_](" above ")[^A-Za-z0-9_]") print first ":" text
    next
  }
  (" " $0) ~ "[^A-Za-z0-9_](" above ")::" { print NR ":" $0 }
'
for file in "${lower[@]}"; do
  case "$file" in
    */typr/src/components/*) above='pages|shell' ;;
    */typr/src/scope/*) above='pages|components|shell' ;;
    *) continue ;;
  esac
  [ -f "$file" ] || continue
  hits=$(awk -v above="$above" "$imports" "$file") || status=1
  if [ -n "$hits" ]; then
    echo "check-tokens: $file imports from a layer above it; move what they share down:" >&2
    printf '%s\n' "$hits" | sed "s|^|  $file:|" >&2
    status=1
  fi
done

exit "$status"
