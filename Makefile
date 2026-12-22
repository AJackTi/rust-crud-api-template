.PHONY: check fmt fmt-check clippy test doc smoke audit deny spellcheck clean

check: fmt-check clippy test doc smoke

audit: deny spellcheck

fmt:
	cargo fmt --all

fmt-check:
	cargo fmt --all -- --check

clippy:
	cargo clippy --workspace --all-targets --all-features -- -D warnings

test:
	cargo test --workspace --all-features

doc:
	RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps

smoke:
	bash scripts/smoke-test.sh

deny:
	cargo deny check

spellcheck:
	typos

clean:
	cargo clean
