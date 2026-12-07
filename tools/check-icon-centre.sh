#!/bin/bash
# Is every button's symbol centred in its button? Draws each transport / icon button's symbol offscreen,
# measures where its ink is against the button's centre, in points, and fails when one is more than 0.5 pt off
# (a play triangle is judged by its optical centre). Pictures go to icon-centre-out/. Needs a Mac (SwiftUI).
# Usage: tools/check-icon-centre.sh        (checks U-12 in docs/check-items.md)
set -u
cd "$(dirname "$0")/.."
export CENTRE_STRICT=1 CENTRE_OUT="${CENTRE_OUT:-$PWD/icon-centre-out}"
swift test --filter IconCentreTests 2>&1 | tee icon-centre.log | grep -E "CENTRE|error:|failed|Executed"
exit "${PIPESTATUS[0]}"
