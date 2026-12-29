# SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
# SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
# SPDX-FileCopyrightText: Copyright Contributors to the Real8:Valuation
# SPDX-License-Identifier: Apache-2.0

# Makefile - real8-valuation (service repo).

SHELL := /bin/bash
CARGO ?= cargo
export SENTIN8_BUILD_PROFILE := $(if $(RELEASE),release,debug)
export SENTIN8_GIT_SHA := $(shell git rev-parse --short HEAD 2>/dev/null)
export SQLX_OFFLINE ?= true

.PHONY: help build test lint openapi clean

help: ## Show this help
	@echo "real8-valuation (service: real8:valuation)"
	@grep -E '^[a-z-]+:.*?## .*$$' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-12s\033[0m %s\n", $$1, $$2}'

build: ## cargo build
	@$(CARGO) build $(if $(RELEASE),--release)

test: ## cargo test
	@$(CARGO) test $(if $(RELEASE),--release)

lint: ## cargo fmt -- --check
	@$(CARGO) fmt -- --check

openapi: ## Regenerate docs/openapi.json from the registration printer
	@$(CARGO) build
	@./target/$(SENTIN8_BUILD_PROFILE)/real8-valuation --print-registration --section=openapi > docs/openapi.json

clean: ## cargo clean
	@$(CARGO) clean
