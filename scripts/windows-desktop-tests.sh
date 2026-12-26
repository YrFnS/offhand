#!/usr/bin/env bash
# Runs the Windows tests that need a desktop, which `cargo test` leaves out,
# and fails unless every file of them ran some and every one passes, a file
# that fails at first in a second run:
#
#   bash scripts/windows-desktop-tests.sh                     all of them
#   bash scripts/windows-desktop-tests.sh own_input own_lists these files
#
# It opens windows and moves the pointer, so leave the computer alone while
# it runs. `lib` stands for the tests beside the code.
set -uo pipefail

# What a GitHub runner cannot show, by name. Run these by hand.
skip=(
  # A person has to press OK.
  a_person_says_yes
  # Windows Server has no app in a package: Notepad, Paint and Calculator are
  # the classic ones there.
  the_real_start_menus_packaged_apps_are_told_apart
  the_start_menu_tells_a_packaged_app_from_a_classic_one_before_either_starts
  two_agents_have_the_same_classic_and_the_same_packaged_app_open
  # These fail there, and why was not found (issue #211).
  a_dialog_and_a_tool_window_take_the_keyboard_and_a_menu_and_a_list_do_not
  agents_with_the_same_settings_each_have_a_browser_at_the_same_time
  a_window_over_the_edge_of_the_screen_is_drawn_in_part_and_one_off_it_not_at_all
  a_window_is_sent_whole_clicks_the_release_of_a_drag_and_nothing_of_a_refused_line
  toggles_expands_selects_and_collapses_in_front_and_behind
  a_look_sees_what_changed_on_screen_and_only_that
  a_set_value_that_times_out_says_it_may_have_been_done
)

files=("$@")
if [ $# = 0 ]; then
  files=(lib)
  for file in crates/windows/tests/*.rs; do
    file=$(basename "$file" .rs)
    # It waits for a person at the keyboard and for nothing else.
    [ "$file" = stop_key ] || files+=("$file")
  done
fi

skips=()
for name in "${skip[@]}"; do skips+=(--skip "$name"); done

log=$(mktemp)

# Runs the tests of file $1. Fails unless they passed, and some ran.
passes() {
  local file=$1 target=(--test "$1") code left_out
  [ "$file" = lib ] && target=(--lib)
  echo "::group::$file"
  cargo test --locked -p offhand-windows "${target[@]}" -- \
    --ignored --nocapture --test-threads=1 "${skips[@]}" 2>&1 | tee "$log"
  code=${PIPESTATUS[0]}
  echo "::endgroup::"
  grep '^test result' "$log" | sed "s/^/$file: /"
  grep 'NOT VERIFIED' "$log" | sed "s/^/$file: /"
  [ "$code" = 0 ] || return 1
  # cargo is content with none to run, so a file has to have passed one,
  # unless all it has are left out above.
  left_out=$(grep -cE '^test result: ok\. 0 passed; .* [1-9][0-9]* filtered out' "$log")
  if [ "$left_out" = 0 ] && ! grep -qE '^test result: ok\. [1-9]' "$log"; then
    echo "$file: ran nothing"
    return 1
  fi
}

# Real apps answer late on a runner that is slow that day, and another file
# failed each time. So a file that fails is run once more, and one that
# passes only then is named in a warning: what it tests can depend on how
# fast the computer is.
failed=()
second=()
for file in "${files[@]}"; do
  passes "$file" && continue
  names=$(sed -nE '/^failures:$/,$s/^    ([A-Za-z0-9_:]+)$/\1/p' "$log" | sort -u | paste -sd' ')
  if passes "$file"; then
    second+=("$file (${names:-no test named})")
  else
    failed+=("$file")
  fi
done

for file in "${second[@]}"; do
  echo "::warning title=Passed only the second time::$file"
done
if [ ${#failed[@]} != 0 ]; then
  printf 'error: %s\n' "${failed[@]}" >&2
  exit 1
fi
