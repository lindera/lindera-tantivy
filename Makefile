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

lint: ## Lint the project
	cargo clippy --all-targets --all-features -- -D warnings

test: ## Run tests, one group of features after another
	@set -e; for features in $(TEST_FEATURE_GROUPS); do \
		echo "cargo test --all-targets --features $$features"; \
		cargo test --all-targets --features $$features; \
	done

bench: ## Run benchmarks
	cargo bench --features=embed-ipadic

tag: ## Make a new tag for the current version
	git tag v$(LINDERA_TANTIVY_VERSION)
	git push origin v$(LINDERA_TANTIVY_VERSION)

publish: ## Publish the crate to crates.io
ifeq ($(shell curl -s -XGET -H "User-Agent: $(USER_AGENT) ($(USER)@$(HOSTNAME))" https://crates.io/api/v1/crates/lindera-tantivy | jq -r '.versions[].num' | grep $(LINDERA_TANTIVY_VERSION)),)
	cargo package && cargo publish
endif

help: ## Show help
	@echo "Available targets:"
	@grep -E '^[a-zA-Z0-9_-]+:.*?## .*$$' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  %-15s %s\n", $$1, $$2}'
