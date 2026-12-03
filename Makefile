.PHONY: lint build clean install fmt clippy check-loc test sync-packaging check-packaging release bump-homebrew

CARGO ?= cargo
HOMEBREW_TAP ?= $(abspath ../homebrew-tap)
VERSION ?= $(shell sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
TAG ?= v$(VERSION)

lint: fmt clippy check-loc

fmt:
	$(CARGO) fmt --all -- --check

clippy:
	$(CARGO) clippy --workspace --all-targets -- -D warnings

check-loc:
	$(CARGO) run -p release --bin check-loc

build:
	$(CARGO) build --workspace

clean:
	$(CARGO) clean

test:
	$(CARGO) test --workspace

install:
	$(CARGO) install --path scout --locked

sync-packaging:
	$(CARGO) run -p release --bin sync-packaging

check-packaging:
	$(CARGO) run -p release --bin sync-packaging -- --check

# After a successful publish, wipe target/ so release and tooling artifacts do not accumulate.
# `cargo run -p release` alone does not clean.
release:
	$(CARGO) run -p release
	$(MAKE) clean

# Requires the GitHub tag to exist. Updates sibling homebrew-tap and packaging formula.
bump-homebrew:
	@test -n "$(VERSION)" || (echo "could not read version from Cargo.toml" >&2; exit 2)
	$(HOMEBREW_TAP)/scripts/bump-formula.sh \
		--formula scout-cli \
		--tag "$(TAG)" \
		--repository amkisko/scout-cli.rs \
		--mirror "$(CURDIR)/packaging/homebrew/scout-cli.rb" \
		--commit

.PHONY: pressure-bench
pressure-bench:
	ruby benchmarks/pressure.rb --calibrate
	PRESSURE_LOADS=10,50,200 PRESSURE_SAMPLES=3 ruby benchmarks/pressure.rb --gate


.PHONY: delivery-budget
delivery-budget:
	CARGO="$(CARGO)" ruby usr/scripts/check-delivery-budget.rb
