#!/usr/bin/env bash
# Runs the Windows tests that need a desktop, which `cargo test` leaves out,
# and fails unless every one passes and every file of them ran some:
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
  # The same: it measures the packaged Calculator, and waits 15 seconds for
  # one in each of its 30 runs.
  uwp_xaml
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
  for file in crates/windows/tests/*.rs crates/windows/tests/*/main.rs; do
    [ -e "$file" ] || continue
    # A folder with a `main.rs` is a test too, by the folder's name.
    file=$(basename "${file%/main.rs}" .rs)
    # It waits for a person at the keyboard and for nothing else.
    [ "$file" = stop_key ] || files+=("$file")
  done
fi

skips=()
for name in "${skip[@]}"; do skips+=(--skip "$name"); done

log=$(mktemp)
failed=()
for file in "${files[@]}"; do
  target=(--test "$file")
  [ "$file" = lib ] && target=(--lib)
  echo "::group::$file"
  cargo test --locked -p offhand-windows "${target[@]}" -- \
    --ignored --nocapture --test-threads=1 "${skips[@]}" 2>&1 | tee "$log"
  code=${PIPESTATUS[0]}
  echo "::endgroup::"
  # cargo is content with none to run, so a file has to have passed one,
  # unless all it has are left out above.
  left_out=$(grep -cE '^test result: ok\. 0 passed; .* [1-9][0-9]* filtered out' "$log")
  if [ "$code" != 0 ]; then
    failed+=("$file")
  elif [ "$left_out" = 0 ] && ! grep -qE '^test result: ok\. [1-9]' "$log"; then
    failed+=("$file (ran nothing)")
  fi
  grep '^test result' "$log" | sed "s/^/$file: /"
  grep 'NOT VERIFIED' "$log" | sed "s/^/$file: /"
done

# One test of the binary, which needs no desktop and is not ignored: what
# `offhand doctor` says of administrator, which a runner is. It is run here
# as well because this run shows what a test prints.
if [ $# = 0 ]; then
  echo "::group::doctor of the binary"
  cargo test --locked -p offhand --test doctor -- --nocapture administrator 2>&1 | tee "$log"
  code=${PIPESTATUS[0]}
  echo "::endgroup::"
  if [ "$code" != 0 ] || ! grep -qE '^test result: ok\. [1-9]' "$log"; then
    failed+=("doctor of the binary")
  fi
fi

if [ ${#failed[@]} != 0 ]; then
  printf 'error: %s\n' "${failed[@]}" >&2
  exit 1
fi
