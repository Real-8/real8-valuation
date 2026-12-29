<!--
SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
SPDX-FileCopyrightText: Copyright Contributors to the Real8:Valuation
SPDX-License-Identifier: Apache-2.0
-->

# Real8:Valuation - regression model and appraisals

[![License: Apache 2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)

## 1. Summary

The regression model and appraisals. Regression rows per postal prefix are compared at three tiers; an appraisal returns sale and lease estimates with the accuracy tier of the prefix that matched.

## 2. Motivation

Real estate data arrives from many boards in many shapes. The Valuation service owns one piece of that data behind one schema and one PostgreSQL role, so a board is a registry row, a model is a provisioned row, and a place is a shared index rather than something every feature recomputes.

## 3. Architecture & High-Level Design

```mermaid
graph TD
    subgraph platform[\"Sentin8 platform\"]
        AUTH[\"Sentin8:Auth\"]
        SHIELD[\"Shield\"]
        BUS[\"Sentin8:Bus\"]
        SYS[\"Sentin8:Sys\"]
        BFF[\"Sentin8:BFF /proxy/real8-valuation/*\"]
    end
    subgraph real8[\"real8 vertical\"]
        SVC[\"Real8:Valuation\"]
        PEER[\"other real8 services\"]
    end
    PG[(real8 database, schema valuation)]
    BFF -->|\"user token\"| SVC
    SVC <-->|\"FORCE RLS / valuation schema\"| PG
    SVC -->|\"verify token\"| AUTH
    SVC -->|\"step-5 policy\"| SHIELD
    SVC -->|\"outbox relay / POST /v1/produce\"| BUS
    SVC -->|\"M2M / POST /v1/audit\"| SYS
    PEER -->|\"events\"| BUS
    BUS -->|\"events\"| PEER
```

The service runs as the `real8-valuation` binary on the Sentin8 shell. It exposes its public routes and its SDUI operator surface over the `valuation` schema. [DESIGN.md](DESIGN.md) documents the schema, the routes, the registration and the recovery behavior.

## 4. Key Traits and Data Structures

- `valuation.regressions` - keyed by `(env_id, prefix, model_version)`; Coefficients per postal prefix and model version
- `valuation.appraisals` - keyed by `(env_id, id)`; Recorded appraisals
- `valuation.finance_settings` - keyed by `(env_id, person_id)`; Mortgage settings per person

## 5. Rationale, Trade-offs, and Alternatives

- **One schema and one role per service.** Cross-schema writes never happen; a change is a row plus its owner API or the Bus event.
- **Operator-provisioned rows over code constants.** A board, a regression prefix or a detector is a row an operator loads; a new one is data, not a release.
- **Outbox-first events.** The event row commits in the same transaction as the domain change; a Bus outage delays delivery but never loses it.
- **Rejected:** sharing one schema across services, geocoding or recomputing on the request path, storing credentials as values, and treating a missing row as a zero or default answer.

## 6. Internal Implementation & Invariants

- An appraisal matches the full six-character prefix (tier 3), then the five-character prefix (tier 2), then the four-character prefix (tier 1).
- No matching prefix returns zero with accuracy tier zero, never a fabricated value.
- A postal code must be six characters after normalization.
- The tax, area and tax-per-area bands refuse an implausible input with the band.
- Every table carries forced row-level security on `env_id`.

## 7. Unresolved Questions / Future Designs

- See the group [DESIGN.md](../DESIGN.md) section 10 and the vertical [BUSINESS.md](../BUSINESS.md) section 10.

## Full documentation

See [architecture](README.md), [detailed design](DESIGN.md), [business requirements](BUSINESS.md), [product](PRODUCT.md) and the [security model](SECURITY.md).
