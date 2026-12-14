.PHONY: check check-fast lint test e2e hooks

check: check-fast
	$(MAKE) e2e

check-fast: lint test

lint:
	./scripts/check-glossary.sh
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	npm --prefix web run lint
	npm --prefix web run typecheck

test:
	npm --prefix web run build
	cargo test

e2e:
	npm --prefix web run test:e2e

hooks:
	git config core.hooksPath .githooks
