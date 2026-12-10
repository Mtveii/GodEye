update:
	./scripts/update_container.sh

check:
	cargo run --quiet -- --check

test:
	cargo test --locked --all-targets

lint:
	cargo fmt --check
	cargo clippy --all-targets --locked -- -D warnings
