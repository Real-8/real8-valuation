<!--
SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
SPDX-FileCopyrightText: Copyright Contributors to the Real8:Valuation
SPDX-License-Identifier: Apache-2.0
-->

# Real8:Valuation - Business Requirements & Functionality

> Audience: product owners and business analysts. See [architecture](README.md)
> and [detailed design](DESIGN.md).

## 1. Business Purpose

The regression model and appraisals. Regression rows per postal prefix are compared at three tiers; an appraisal returns sale and lease estimates with the accuracy tier of the prefix that matched.

## 2. Business Scope (What the service Provides)

- An appraisal matches the full six-character prefix (tier 3), then the five-character prefix (tier 2), then the four-character prefix (tier 1).
- No matching prefix returns zero with accuracy tier zero, never a fabricated value.
- A postal code must be six characters after normalization.
- The tax, area and tax-per-area bands refuse an implausible input with the band.
- Every table carries forced row-level security on `env_id`.

## 3. Business Capabilities

| Capability | Business rule |
|---|---|
| An appraisal matches the full six-character prefix (tier 3) | An appraisal matches the full six-character prefix (tier 3), then the five-character prefix (tier 2), then the four-character prefix (tier 1). |
| No matching prefix returns zero with accuracy tier zero | No matching prefix returns zero with accuracy tier zero, never a fabricated value. |
| A postal code must be six characters after normalization | A postal code must be six characters after normalization. |
| The tax | The tax, area and tax-per-area bands refuse an implausible input with the band. |
| Every table carries forced row-level security on `env_id` | Every table carries forced row-level security on `env_id`. |

## 4. Business Events (Outbound)

| Event | Fires when |
|---|---|
| `real8:valuation:model:updated` | Regression rows are loaded or replaced |
| `real8:valuation:appraisal:recorded` | An appraisal is recorded |

## 5. Business Rules & Invariants

- An appraisal matches the full six-character prefix (tier 3), then the five-character prefix (tier 2), then the four-character prefix (tier 1).
- No matching prefix returns zero with accuracy tier zero, never a fabricated value.
- A postal code must be six characters after normalization.
- The tax, area and tax-per-area bands refuse an implausible input with the band.
- Every table carries forced row-level security on `env_id`.

## 6. Target-User Roles & Use Cases

| Role | Use case |
|---|---|
| Real estate agent | Reads and updates the records this service owns |
| Operator | Reviews the service's operator page in the console |
| Model operator | Loads the provisioned rows this service reads |

## 7. KPIs / Success Criteria

- A write commits in one transaction with its outbox and audit rows.
- A repeated request with the same key does not create a duplicate.
- Every operator page resolves and reads a served data endpoint.

## 8. Dependencies & Reliance on Other Services

| Dependency | Purpose |
|---|---|
| Sentin8:Auth | Token verification and workload identity |
| Shield | Authorization decisions |
| Sentin8:Bus | Domain events |
| Sentin8:Sys | Audit journal ingest |
| Sentin8:BFF | Ingress for the app and console |

## 9. Acceptance Criteria

- The unit tests pass.
- The router and the OpenAPI document stay in parity.
- Every registered SDUI page resolves and its data endpoint is served.

## 10. Open Business Questions

- See the group [BUSINESS.md](../BUSINESS.md) section 10.
