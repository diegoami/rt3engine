#!/usr/bin/env python3
"""The compatibility matrix of the profiles, cell by cell (#459).

Each cell names the test that holds it. This runs them one at a time and says
of each: passed, FAILED, or skipped with what was missing. A test that skipped
any part of itself is skipped, never passed.

    python3 tools/profile-matrix.py              # the cells that need no game file
    python3 tools/profile-matrix.py --installed  # those of the real installations too

Exit 1 when a cell failed or its test is gone. Skipped cells do not change the
exit code; they are counted on a line of their own.
"""
import argparse
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
KIT, CTL, PLAY, ENGINE = "rt3-kit", "rt3ctl", "rt3play", "engine"

# (cell, package, test file, tests)
MADE_UP = [
    ("Default and explicit selectors: which root is taken", KIT, "profile",
     ["the_names_are_exact_and_vanilla_is_the_default", "with_only_vanilla_installed_nothing_need_be_said",
      "with_all_three_installed_only_the_request_chooses", "the_first_root_named_is_final",
      "the_research_variable_is_named_but_not_read"]),
    ("Default and explicit selectors: a game under each", CTL, "profile_matrix",
     ["a_game_is_played_and_resumed_under_every_selector"]),
    ("Default and explicit selectors: the program itself", CTL, "profile_matrix",
     ["the_program_takes_the_default_and_the_explicit_selector"]),
    ("Default and explicit selectors: the play window", PLAY, "profiles",
     ["every_start_is_on_1_05_and_a_missing_profile_leads_back"]),
    ("Three valid roots: their data reads and fits", KIT, "catalogue",
     ["a_record_is_found_by_its_name_whatever_its_place", "equal_content_is_an_equal_catalogue_and_an_edit_is_another"]),
    ("Three valid roots: a moved copy is the same", KIT, "profile",
     ["a_moved_copy_is_the_same_content_and_the_user_s_files_are_none_of_it"]),
    ("Wrong profile: the root is another's, partial, mixed or unknown", KIT, "profile",
     ["a_root_of_another_profile_is_refused_by_its_content", "a_partial_or_mixed_root_is_named_part_by_part",
      "a_community_root_must_be_as_recorded", "an_incomplete_root_names_all_that_is_missing",
      "unreadable_content_stops_and_is_named", "two_names_for_one_file_are_ambiguous"]),
    ("Wrong profile: every kept game against every selector and root", CTL, "profile_matrix",
     ["a_game_opens_nowhere_else"]),
    ("Wrong profile: said to the player", PLAY, "profiles", ["refusals_about_profiles_are_said_in_plain_words"]),
    ("Stale content: a changed recipe or locomotive is another content", KIT, "profile",
     ["a_changed_recipe_or_locomotive_is_another_content"]),
    ("Stale content: a game waits for the data it was begun with", CTL, "profile_matrix",
     ["a_game_waits_for_the_data_it_was_begun_with"]),
    ("Legacy resume: a game with no profile is vanilla's alone", CTL, "profile_matrix",
     ["a_legacy_game_is_vanillas_alone"]),
    ("Unsupported formats: no game of an unproven version", CTL, "profile_matrix",
     ["an_unproven_version_is_refused_under_every_selector"]),
    ("Isolation: selections in turn", KIT, "profile", ["launches_in_turn_leave_nothing_behind"]),
    ("Isolation: games in turn, files and installations", CTL, "profile_matrix",
     ["the_profiles_keep_out_of_each_others_way"]),
]
INSTALLED = [
    ("Recognised as recorded", KIT, "profile", ["the_owner_s_installations_are_the_recorded_ones"]),
    ("Catalogues", KIT, "catalogue", ["the_owners_installations_fit_together"]),
    ("A chain and a locomotive of each", ENGINE, "catalogues",
     ["a_common_chain_runs_on_every_root", "a_chain_of_the_full_patch_runs_on_its_root_and_nowhere_else",
      "an_added_locomotive_is_there_on_its_root_alone"]),
    ("Unnamed 1.05 prints what it always did", CTL, "profile_option",
     ["a_run_without_the_option_prints_what_it_always_did", "a_listing_is_the_same_with_and_without_the_option"]),
    ("A world, a session and wrong roots by command", CTL, "profile_option",
     ["a_world_of_each_profile_says_what_it_is", "a_community_installation_is_not_played_unasked",
      "a_session_takes_the_option_at_every_step", "no_run_leaves_a_profile_to_the_next"]),
    ("A game with freight kept and resumed on each", CTL, "session_identity",
     ["a_game_with_freight_resumes_on_each_installation", "a_game_opens_only_under_its_profile_and_on_its_installation",
      "a_game_without_a_profile_is_no_community_game", "a_moved_installation_is_the_same_and_an_edited_one_is_not"]),
    ("A start of version 9901: listed, played by nothing", CTL, "save_formats",
     ["a_start_of_version_9901_is_listed_and_played_by_nothing"]),
    ("List railways in 9701, 9801 and 9901 saves", CTL, "save_formats",
     ["a_save_with_a_railway_is_listed_in_every_version_and_played_in_one"]),
    ("Run a 9701 railway on each profile", CTL, "save_formats",
     ["a_9701_railway_runs_under_each_profile"]),
    ("Run a 9901 editor map beside its shipped twin", CTL, "save_formats",
     ["a_map_of_1_06_is_played_as_its_twin_by_1_06_alone"]),
    ("Observer", CTL, "observe", ["observer_says_its_profile_and_refuses_another_page"]),
    ("Native play by mouse, and back to 1.05", PLAY, "profiles",
     ["a_railway_is_played_and_continued_under_each_profile_and_back", "a_game_of_another_profile_is_not_opened",
      "folders_are_found_and_remembered_by_profile"]),
    ("The full patch's own models", PLAY, "profiles", ["the_full_patch_is_drawn_with_its_own_models"]),
]


def verdict(code, output, asked):
    """What a run of the named tests says: (state, words)."""
    passed = re.search(r"test result: \w+\. (\d+) passed; (\d+) failed", output)
    if code or not passed or int(passed[2]):
        return "FAILED", "a test failed, or it did not build"
    if int(passed[1]) != asked:
        return "FAILED", f"{passed[1]} of {asked} tests are there"
    missing = sorted({line.strip() for line in output.splitlines() if "skipping" in line})
    return ("skipped", "; ".join(missing)) if missing else ("passed", "")


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--installed", action="store_true", help="also the cells of the real installations")
    args = ap.parse_args(argv)
    counts = {"passed": 0, "FAILED": 0, "skipped": 0}
    for title, cells in [("Without a game file", MADE_UP), ("On the installations", INSTALLED if args.installed else [])]:
        if cells:
            print(f"\n{title}")
        for cell, package, file, tests in cells:
            done = subprocess.run(["cargo", "test", "-q", "-p", package, "--test", file, "--", "--exact",
                                   "--nocapture", *tests], cwd=REPO, capture_output=True, text=True, errors="replace")
            state, words = verdict(done.returncode, done.stdout + "\n" + done.stderr, len(tests))
            counts[state] += 1
            print(f"  {state:8}{cell}" + (f"\n          {words}" if words else ""), flush=True)
            if state == "FAILED":
                print((done.stdout + done.stderr)[-3000:], file=sys.stderr)
    print(f"\npassed {counts['passed']}\nFAILED {counts['FAILED']}\nskipped {counts['skipped']} (not a pass)")
    if not args.installed:
        print(f"not asked for: {len(INSTALLED)} cells of the real installations (--installed)")
    return 1 if counts["FAILED"] else 0


if __name__ == "__main__":
    sys.exit(main())
