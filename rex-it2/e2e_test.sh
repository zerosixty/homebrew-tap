#!/usr/bin/env zsh
# Live e2e test for rex-it2 - run in a FRESH Rex block
# Usage: source <(curl -fsSL ...) || run as script

set -euo pipefail

LOG_FILE="${HOME}/rex-it2-e2e-$(date +%s).log"
exec > >(tee -a "$LOG_FILE") 2>&1

echo "=== rex-it2 e2e test started at $(date) ==="
echo "Log: $LOG_FILE"
echo "REX_BLOCK: ${REX_BLOCK:-unset}"
echo "ITERM_SESSION_ID: ${ITERM_SESSION_ID:-unset}"
echo "TERM_PROGRAM: ${TERM_PROGRAM:-unset}"
echo ""

# Step 1: Install shell function
echo "--- Step 1: Install shell function ---"
REX_IT2_BIN="$(command -v rex-it2)"
echo "rex-it2 binary: $REX_IT2_BIN"
eval "$($REX_IT2_BIN init zsh)"
echo "Function installed."

# Step 2: Verify function
echo ""
echo "--- Step 2: Verify function ---"
whence -f claude
echo "Function verified."

# Step 3: Run doctor
echo ""
echo "--- Step 3: Doctor check ---"
$REX_IT2_BIN doctor
echo "Doctor passed."

# Step 4: Start Claude (user must do this manually)
echo ""
echo "--- Step 4: START CLAUDE MANUALLY ---"
echo "Run: claude"
echo "Then in Claude:"
echo "  1. Create teammate 'mate1' with task: pwd"
echo "  2. Create teammate 'mate2' with task: pwd"
echo "  3. Wait for both to complete and send results via SendMessage"
echo "  4. Finish your turn (press Enter in leader)"
echo "  5. Receive both messages"
echo "  6. Stop both teammates"
echo ""
echo "Press Enter when teammates are created and running..."
read -r

# Step 5: Capture teammate pane IDs while alive
echo ""
echo "--- Step 5: Capture teammate pane IDs ---"
TEAM_DIR="${HOME}/.claude/teams"
if [[ -d "$TEAM_DIR" ]]; then
    for team in "$TEAM_DIR"/*/; do
        if [[ -f "$team/config.json" ]]; then
            echo "Team config: $team/config.json"
            cat "$team/config.json" | jq -r '.members[] | "\(.name): \(.tmuxPaneId)"' 2>/dev/null || cat "$team/config.json"
        fi
    done
else
    echo "No teams directory found at $TEAM_DIR"
fi

# Step 6: List Rex blocks while teammates alive
echo ""
echo "--- Step 6: it2 session list (teammates alive) ---"
it2 session list
echo ""

# Step 7: User confirms pane layout
echo "--- Step 7: Confirm pane layout ---"
echo "Verify: first teammate pane is to the RIGHT of leader"
echo "        second teammate pane is BELOW the first"
echo "Press Enter after verifying..."
read -r

# Step 8: Stop teammates (user does this in Claude)
echo ""
echo "--- Step 8: STOP TEAMMATES IN CLAUDE ---"
echo "Stop both teammates now."
echo "Press Enter after stopping..."
read -r

# Step 9: Measure pane disappearance
echo ""
echo "--- Step 9: it2 session list (after stop) ---"
for i in {1..10}; do
    echo "Check $i:"
    it2 session list
    sleep 0.5
done

# Step 10: Final doctor
echo ""
echo "--- Step 10: Final doctor ---"
$REX_IT2_BIN doctor

echo ""
echo "=== e2e test completed at $(date) ==="
echo "Log saved to: $LOG_FILE"
echo ""
echo "Please share this log for verification."