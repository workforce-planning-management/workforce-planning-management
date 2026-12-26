##
# Makefile for workforce-planning-management.
##

SERVICE := workforce-planning-management-service-with-rust
UI := workforce-planning-management-ui-with-svelte

##
# make: Build everything,
##
.PHONY: default
default:
	cd $(SERVICE) && make
	cd $(UI) && make demo

##
# make help: Display this help message.
##
.PHONY: help
help:
	@awk '/^##/{a=1-a}a' $(MAKEFILE_LIST) | cut -c3-

# newline: This is a print helper when you want to embed a newline in a message.
define newline


endef

##
# make check: Check this project, such as printing some of its important tools, their versions, and paths. This task is intended to help with installation, debugging, and maintenance.
##
.PHONY: check
check::
	@echo "Check this project, such as printing some of its important tools, their versions, and paths. This task is intended to help with installation, debugging, and maintenance."

check:: check-uname check-cargo check-pnpm

##
# make check-uname: Print the uname information of the system.
##
.PHONY: check-uname
check-uname:
	@echo "\n### uname ###"
	uname -a

##
# make check-cargo: Print the version and path of the command `cargo`.
##
.PHONY: check-cargo
check-cargo:
	@echo "\n### cargo ###"
	cargo --version || true
	which -a cargo || true

##
# make check-pnpm: Print the version and path of the command `pnpm`.
##
.PHONY: check-pnpm
check-pnpm:
	@echo "\n### pnpm ###"
	pnpm --version || true
	which -a pnpm || true

##
# make lint: Proofread everything.
##
.PHONY: lint
lint: lint-markdown

##
# make lint-markdown: Proofread Markdown files.
##
.PHONY: lint-markdown
lint-markdown:
	rumdl check --config .rumdl.toml .

##
# make publish-github-pages: Publish the website subproject to its own sibling repository.
##
.PHONY: publish-github-pages
publish-github-pages:
	bin/publish-github-pages

##
# make run-demo: Start the demo: the service and the interface side by side, until Ctrl-C.
##
.PHONY: run-demo
run-demo:
	$(MAKE) -j2 run-demo-service run-demo-ui

##
# make run-demo-service: Start the demo back-end service.
##
.PHONY: run-demo-service
run-demo-service:
	cd $(SERVICE) && make demo

##
# make run-demo-ui: Start the demo front-end UI.
##
.PHONY: run-demo-ui
run-demo-ui:
	cd $(UI) && make demo

##
# make smoke: Run the cheap-first local smoke checks across all projects.
##
.PHONY: smoke
smoke:
	sh scripts/ci-local.sh --smoke

##
# make test-changed: Run local smoke checks for the changed projects only.
##
.PHONY: test-changed
test-changed:
	sh scripts/ci-local.sh --changed

##
# make test: Test everything.
##
.PHONY: test
test: test-service test-ui test-github-discussions test-demo

##
# make test-service: Test the back-end service.
##
.PHONY: test-service
test-service:
	cd $(SERVICE) && cargo test --locked --workspace --lib

##
# make ci-minimum-supported-rust-version: Check and test on the minimum supported Rust version (N-2) and N-1.
##
.PHONY: ci-minimum-supported-rust-version
ci-minimum-supported-rust-version:
	bin/make-ci-minimum-supported-rust-version

##
# make test-benchmarks: Run the Criterion benchmarks (bin/test-benchmarks); `--quick` is each benchmark once.
##
.PHONY: test-benchmarks
test-benchmarks:
	bin/test-benchmarks

##
# make test-coverage: Line coverage with cargo-llvm-cov, held at CI's floors (bin/test-coverage).
##
.PHONY: test-coverage
test-coverage:
	bin/test-coverage

##
# make test-ui: Test the front-end UI.
##
.PHONY: test-ui
test-ui:
	cd $(UI) && pnpm exec vitest run

##
# make test-demo: Test the demo.
##
.PHONY: test-demo
test-demo:
	./bin/test-demo

##
# make test-github-discussions: Test GitHub Discussions.
##
.PHONY: test-github-discussions
test-github-discussions:
	./bin/test-github-discussions

##
# make container-policy: Check container supply-chain, pinning, hardening, and offline verification self-tests.
##
.PHONY: container-policy
container-policy:
	python3 scripts/check-container-policy.py --self-test
	python3 scripts/check-container-policy.py
	python3 scripts/evaluate-image-scan.py --self-test
	python3 scripts/check-image-digests.py --self-test
	bash scripts/container-verify.sh --self-test

##
# make container-build: Build all WPM OCI images with rootless Podman.
##
.PHONY: container-build
container-build:
	bash scripts/container-build.sh all

##
# make container-scan: Scan built API and UI images (HIGH/CRITICAL + CISA KEV + package coverage).
##
.PHONY: container-scan
container-scan:
	bash scripts/scan-image.sh localhost/wpm-api:local localhost/wpm-ui:local

##
# make container-smoke: Run hardened smoke checks against built API (FROM scratch) and UI images.
##
.PHONY: container-smoke
container-smoke:
	bash scripts/container-smoke.sh

##
# make container-independence: Run the four-step Podman independence verification.
##
.PHONY: container-independence
container-independence:
	bash scripts/test-container-independence.sh
