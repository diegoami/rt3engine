.PHONY: test rust fmt clippy evidence-regen evidence-check evidence-skip-test journey-proof-test research-tools-test baseline-check

# prefer cargo on PATH, fall back to the rustup default location
CARGO := $(shell command -v cargo 2>/dev/null || echo $$HOME/.cargo/bin/cargo)

RT3_HOME ?= $(shell printenv RT3_HOME)

rust:
	$(CARGO) test --workspace

fmt:
	$(CARGO) fmt --all -- --check

clippy:
	$(CARGO) clippy --workspace --all-targets -- -D warnings

# Install-backed evidence: regenerate/check docs/evidence artifacts from the
# original installation behind RT3_HOME. Self-skips without RT3_HOME (CI).
# The script checks every artifact and fails on any drift or producer error.
evidence-regen:
	RT3_HOME="$(RT3_HOME)" CARGO="$(CARGO)" sh tools/evidence.sh regen

evidence-check:
	RT3_HOME="$(RT3_HOME)" CARGO="$(CARGO)" sh tools/evidence.sh check

# Install-free regression for the optional save-entry skip.
evidence-skip-test:
	sh tools/evidence-skip-test.sh

# What the recorded play of the real program must show (milestone 10, C9).
journey-proof-test:
	python3 tools/journey-proof-test.py

# The research tools (#446, #449, #450, #447, #448, #437, #436, #438, #439, #454), on synthetic inputs: no
# game file, no installation and no external reference is read, and nothing
# boots. (The last builds one small example of the workspace.)
research-tools-test:
	python3 tools/install-audit-test.py
	python3 tools/exe-diff-test.py
	python3 tools/address-survey-test.py
	python3 tools/profile-baseline-test.py
	python3 tools/version-register-test.py
	python3 tools/version-cases-test.py
	python3 tools/artifacts-test.py
	python3 tools/oracle-profiles-test.py
	python3 tools/original-baseline-test.py
	python3 tools/fidelity-compare-test.py
	python3 tools/oracle-order-test.py
	python3 tools/oracle-stages-test.py
	python3 tools/clock-compare-test.py
	python3 tools/town-change-test.py
	python3 tools/cargo-trip-test.py
	python3 tools/cargo-trip-engine-test.py
	python3 tools/event-case-test.py
	python3 tools/profile-qualification-test.py
	python3 tools/named-car-test.py
	python3 tools/rival-industry-test.py
	python3 tools/rival-orders-test.py
	python3 tools/rival-trains-test.py
	python3 tools/rivals-count-test.py
	python3 tools/rival-money-test.py
	python3 tools/price-hold-test.py
	python3 tools/line-refused-test.py
	python3 tools/level-in-saves-test.py
	python3 tools/level-trip-test.py
	python3 tools/level-rivals-test.py
	python3 tools/level-pay-test.py
	python3 tools/one-way-test.py
	python3 tools/event-property-test.py
	python3 tools/events-in-saves-test.py
	python3 tools/oracle-play-on-test.py
	python3 tools/fidelity-scoreboard-test.py
	python3 tools/fidelity-scoreboard.py --check

# The frozen 1.05 behaviour every profile change is held against (#450):
# minutes long, so not part of `test`. Skips itself without RT3_HOME.
baseline-check:
	$(CARGO) build -q --release -p rt3ctl
	RT3_HOME="$(RT3_HOME)" python3 tools/profile-baseline.py --check docs/evidence/profile-baseline-105-v1.json

# Full local suite: Rust workspace + evidence verification.
test: rust evidence-check evidence-skip-test journey-proof-test research-tools-test
