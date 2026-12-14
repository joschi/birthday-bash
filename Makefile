.PHONY: check check-fast check-pose lint test e2e hooks

check: check-fast
	cargo build --bin birthday-bash
	npm --prefix web run --ignore-scripts test:e2e

check-fast: lint test

check-pose:
	@model="$${BIRTHDAY_BASH_POSE_MODEL-assets/drawn_humanoid_pose.onnx}"; \
		test -r "$$model" || { printf 'Cannot read pose model at %s. See scripts/pose/README.md.\n' "$$model" >&2; exit 1; }
	npm --prefix web run build
	cargo test --release --test ort_pose_detector --test server_skeleton -- --ignored --nocapture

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
