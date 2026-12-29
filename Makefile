.PHONY: check check-fast check-pose check-package build-web lint test e2e hooks package

check: check-fast
	cargo build --bin birthday-bash
	npm --prefix web run --ignore-scripts test:e2e -- --reporter=dot
	npm --prefix web run --ignore-scripts test:stage-load -- --reporter=dot

check-fast: lint test

# ONNX Runtime allows one environment per process.
check-pose:
	@model="$${BIRTHDAY_BASH_POSE_MODEL-assets/drawn_humanoid_pose.onnx}"; \
		test -r "$$model" || { printf 'Cannot read pose model at %s. See scripts/pose/README.md.\n' "$$model" >&2; exit 1; }
	npm --prefix web run build
	cargo test --release --test ort_pose_detector detects_golden_drawings_in_under_50_ms -- --ignored --exact --nocapture
	cargo test --release --test server_skeleton real_model_fits_the_torso_and_limbs_in_new_previews -- --ignored --exact --nocapture
	cargo test --release --test server_skeleton real_model_selects_the_rig_for_uploaded_drawings -- --ignored --exact --nocapture
	cargo test --release --test server_skeleton real_model_handles_ten_concurrent_previews -- --ignored --exact --nocapture

build-web:
	npm --prefix web run build

lint: build-web
	./scripts/check-glossary.sh
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	npm --prefix web run lint

test: build-web
	cargo test
	python3.15 -B -m unittest discover -s scripts/pose -p 'test_*.py'

e2e:
	npm --prefix web run test:e2e -- --reporter=dot
	npm --prefix web run --ignore-scripts test:stage-load -- --reporter=dot

package:
	./scripts/package-release.sh

check-package:
	./scripts/check-package.sh

hooks:
	git config core.hooksPath .githooks
