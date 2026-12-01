STELLAR ?= stellar

.PHONY: build test fmt lint

build:
	$(STELLAR) contract build

# the factory tests deploy the real pool and lp wasm, so build first
test: build
	cargo test --workspace

fmt:
	cargo fmt --all

lint:
	cargo fmt --all --check
	cargo clippy --all-targets -- -D warnings
