.PHONY: fmt clippy test build audit boundaries trace package-check validate

fmt:
	cargo fmt --all -- --check

clippy:
	cargo clippy --workspace --all-targets --all-features -- -D warnings

test:
	cargo test --workspace --all-features

build:
	cargo build --workspace --all-features --release

audit:
	cargo audit --file Cargo.lock

boundaries:
	cargo metadata --format-version 1 --no-deps | python3 scripts/check_boundaries.py

trace:
	python3 scripts/check_traceability.py

package-check:
	python3 scripts/check_package.py packaging

validate: fmt clippy test boundaries trace package-check build
	openspec validate implement-wisp --strict
