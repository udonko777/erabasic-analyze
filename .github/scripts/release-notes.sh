#!/usr/bin/env bash
# Print the release notes of one version from clients/vscode/CHANGELOG.md.
#
# Usage: release-notes.sh <version>   (e.g. 0.1.6, without the `v`)
#
# The section is everything between `## <version>` and the next `## ` heading. Its `###` headings
# are promoted to `##`, the level the GitHub Release body uses. Fails if the section is missing
# or empty, so it doubles as a check that the notes were written.
set -euo pipefail

version=${1:?usage: release-notes.sh <version>}
changelog=${CHANGELOG:-clients/vscode/CHANGELOG.md}

notes=$(awk -v heading="## $version" '
  $0 == heading { inside = 1; next }
  inside && /^## / { exit }
  inside { print }
' "$changelog" | sed 's/^###\( \|$\)/##\1/')

# Trim leading and trailing blank lines.
notes=$(printf '%s\n' "$notes" | sed -e '/./,$!d' | tac | sed -e '/./,$!d' | tac)

if [ -z "$notes" ]; then
  echo "::error file=$changelog::no release notes for $version: add a non-empty \`## $version\` section" >&2
  exit 1
fi
printf '%s\n' "$notes"
