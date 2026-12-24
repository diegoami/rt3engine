.PHONY: test rust fmt clippy evidence-regen evidence-check evidence-skip-test journey-proof-test research-tools-test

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

# The research tools (#446, #449): the installation audit, the executable
# diff and the address survey, on synthetic inputs. No game file, no
# installation and no external reference is read.
research-tools-test:
	python3 tools/install-audit-test.py
	python3 tools/exe-diff-test.py
	python3 tools/address-survey-test.py

# Full local suite: Rust workspace + evidence verification.
test: rust evidence-check evidence-skip-test journey-proof-test research-tools-test
