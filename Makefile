LINDERA_TANTIVY_VERSION ?= $(shell cargo metadata --no-deps --format-version=1 | jq -r '.packages[] | select(.name=="lindera-tantivy") | .version')
USER_AGENT ?= $(shell curl --version | head -n1 | awk '{print $1"/"$2}')
USER ?= $(shell whoami)
HOSTNAME ?= $(shell hostname)

# The groups of features that `make test` tests, one after another. One binary
# cannot embed all the dictionaries: they add up to about 4.4 GB, and on x86-64
# Linux the link fails with "relocation R_X86_64_PC32 out of range". IPADIC
# NEologd, UniDic CWJ and UniDic CSJ, the largest ones, are each in a group of
# their own, with the model of the dependency parser for the dictionary.
TEST_FEATURE_GROUPS := \
	embed-ipadic,embed-unidic,embed-ko-dic,embed-cc-cedict,embed-sudachidict,embed-jumandic,embed-jieba,embed-dependency-ipadic,embed-dependency-unidic \
	embed-ipadic-neologd \
	embed-unidic-cwj,embed-dependency-unidic-cwj \
	embed-unidic-csj,embed-dependency-unidic-csj

.DEFAULT_GOAL := help

clean: ## Clean the project
	cargo clean

format: ## Format the code
	cargo fmt

# eval/ and examples/wikinews/ are Cargo projects of their own, which clippy on the
# root does not reach. Each has a target of its own, as CI runs them only with the
# tests of the project.
lint: ## Run clippy on the package, with warnings as errors
	cargo clippy --all-targets --all-features -- -D warnings

lint-eval: ## Run clippy on eval/, with warnings as errors
	cargo clippy --manifest-path eval/Cargo.toml --all-targets -- -D warnings

lint-wikinews: ## Run clippy on examples/wikinews/, with warnings as errors
	cargo clippy --manifest-path examples/wikinews/Cargo.toml --all-targets --features embedded -- -D warnings

# The first pass documents the public items only, and fails on a public item that
# links to a private one. The second adds the private items, whose documentation the
# first does not read.
check-docs: ## Check the API documentation with rustdoc, with warnings as errors
	RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
	RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items

# --all-targets leaves out the examples in the API documentation, which need no
# dictionary to compile.
test: ## Run tests, one group of features after another
	@set -e; for features in $(TEST_FEATURE_GROUPS); do \
		echo "cargo test --all-targets --features $$features"; \
		cargo test --all-targets --features $$features; \
	done
	cargo test --doc

bench: ## Run benchmarks
	cargo bench --features=embed-ipadic

tag: ## Make a new tag for the current version
	git tag v$(LINDERA_TANTIVY_VERSION)
	git push origin v$(LINDERA_TANTIVY_VERSION)

# The request to crates.io is in the recipe, and not in an ifeq, which make evaluates
# for every target.
publish: ## Publish the crate to crates.io
	@if [ -z "$$(curl -s -XGET -H "User-Agent: $(USER_AGENT) ($(USER)@$(HOSTNAME))" https://crates.io/api/v1/crates/lindera-tantivy | jq -r '.versions[].num | select(. == "$(LINDERA_TANTIVY_VERSION)")')" ]; then \
		cargo package && cargo publish; \
	else \
		echo "lindera-tantivy $(LINDERA_TANTIVY_VERSION) is already published."; \
	fi

help: ## Show help
	@echo "Available targets:"
	@grep -E '^[a-zA-Z0-9_-]+:.*?## .*$$' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  %-15s %s\n", $$1, $$2}'
