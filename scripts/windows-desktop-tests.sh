#!/usr/bin/env bash
# A probe for issue #211, not for merging. On this branch the script runs
# only the seven desktop tests that were left out because they fail on a
# GitHub runner and nobody found why. Each runs alone, by its whole name,
# and has `limit` seconds: then it is ended with all it started and the
# next one runs. The last lines say what became of each:
#
#   bash scripts/windows-desktop-tests.sh
#
# It ends the processes a test leaves behind, which it knows by their names,
# so it runs on a GitHub runner and nowhere else.
set -uo pipefail

if [ "${GITHUB_ACTIONS:-}" != true ]; then
  echo "error: this probe ends processes by their names, so it runs on a GitHub runner only" >&2
  exit 2
fi

# The seconds one test has.
limit=180

# Each test: its target, as cargo is told it, and its whole name.
tests=(
  "--lib platform::owned_tests::a_dialog_and_a_tool_window_take_the_keyboard_and_a_menu_and_a_list_do_not"
  "--test=own_browsers agents_with_the_same_settings_each_have_a_browser_at_the_same_time"
  "--test=own_watch own_watch_desk::screen::a_window_over_the_edge_of_the_screen_is_drawn_in_part_and_one_off_it_not_at_all"
  "--test=own_mouse_whole a_window_is_sent_whole_clicks_the_release_of_a_drag_and_nothing_of_a_refused_line"
  "--test=act act_behind::toggles_expands_selects_and_collapses_in_front_and_behind"
  "--test=own_long_page a_look_sees_what_changed_on_screen_and_only_that"
  "--test=own_modal a_set_value_that_times_out_says_it_may_have_been_done"
)

# What a test starts and can leave behind: itself, the copy of itself that
# is its stand-in, Edge, Windows PowerShell and Character Map.
kinds='offhand_windows-[0-9a-f]+|own_[a-z_]+-[0-9a-f]+|act-[0-9a-f]+|offhand-modal-stand-in-[0-9]+|msedge|powershell|charmap'

# The processes of those kinds there are now, one `"name","id"` a line.
theirs() {
  tasklist //FO CSV //NH 2>/dev/null | grep -Eio "^\"($kinds)\.exe\",\"[0-9]+\"" | sort -u
}

# Ends the process with the Windows id $1 and every process it started.
end_tree() {
  taskkill //T //F //PID "$1" 2>&1 | sed 's/^/  /'
}

# Runs the command after `$1`, a file its output goes to as well, for no
# longer than `limit`. Sets `code` to what it ended with, or `killed`.
limited() {
  local log=$1 pid shown ends
  shift
  killed=
  "$@" >"$log" 2>&1 &
  pid=$!
  # Shows the output while it comes, so a run that is cancelled has it too.
  tail -n +1 -s 0.2 -f "$log" &
  shown=$!
  ends=$((SECONDS + limit))
  while kill -0 "$pid" 2>/dev/null; do
    if [ "$SECONDS" -ge "$ends" ]; then
      killed=1
      # The tree first: a process whose parent is gone is in no tree.
      end_tree "$(cat "/proc/$pid/winpid")"
      kill -9 "$pid" 2>/dev/null
      break
    fi
    sleep 1
  done
  wait "$pid"
  code=$?
  sleep 1
  kill "$shown" 2>/dev/null
  wait "$shown" 2>/dev/null
}

echo "::group::build"
targets=()
for test in "${tests[@]}"; do targets+=("${test%% *}"); done
cargo test --locked -p offhand-windows "${targets[@]}" --no-run || exit 1
echo "::endgroup::"

log=$(mktemp)
summary=()
failed=0
for test in "${tests[@]}"; do
  target=${test%% *}
  name=${test#* }
  before=$(theirs)
  echo "::group::$name"
  began=$SECONDS
  limited "$log" cargo test --locked -p offhand-windows "$target" -- \
    --ignored --exact --nocapture --test-threads=1 "$name"
  took=$((SECONDS - began))
  # What it left behind: each process of those kinds that was not there
  # before it ran.
  left=$(comm -13 <(echo "$before") <(theirs))
  for process in $left; do
    echo "left behind: $process"
    end_tree "$(echo "$process" | cut -d'"' -f4)"
  done
  echo "::endgroup::"

  if [ -n "$killed" ]; then
    # A step is on the line of the test's name when it is the first.
    last=$(grep -ao 'STEP .*' "$log" | tail -n 1)
    [ -n "$last" ] || last=$(grep -av '^[[:space:]]*$' "$log" | tail -n 1)
    said="KILLED after $limit s; its last step: $last"
  elif [ "$code" = 0 ] && grep -aq '^test result: ok\. 1 passed' "$log"; then
    said="PASSED in $took s"
  elif [ "$code" = 0 ]; then
    said="RAN NOTHING: the target has no test of this name"
  else
    # The lines of each panic: where, and the assertion with its values.
    panics=$(grep -a -A4 'panicked at' "$log" | head -n 20 | tr -s '\r\n' ' ' | cut -c1-900)
    said="FAILED in $took s (exit $code): ${panics:-no panic was printed}"
  fi
  [ "${said%% *}" = PASSED ] || failed=1
  [ -z "$left" ] || said+="; left behind: $(echo "$left" | tr '\n' ' ')"
  summary+=("$name: $said")
done

echo "What became of the seven:"
printf '%s\n' "${summary[@]}"
exit "$failed"
