<!--
SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
SPDX-FileCopyrightText: Copyright Contributors to the Real8:Valuation
SPDX-License-Identifier: Apache-2.0
-->

# Real8:Valuation - Detailed Design Document

## 1. Scope & Context

The service owns the `valuation` schema of the `real8` database and the `real8:valuation` service identity. It owns no platform infrastructure and no other service's tables.

```mermaid
graph TD
    Caller -->|\"user token via BFF\"| Svc[Real8:Valuation]
    Svc -->|\"FORCE RLS / valuation schema\"| PG[(real8 database)]
    Svc -->|\"outbox / POST /v1/produce\"| Bus[Sentin8:Bus]
    Svc -->|\"POST /v1/audit\"| Sys[Sentin8:Sys]
    Svc -->|\"verify token\"| Auth[Sentin8:Auth]
    Svc -->|\"step-5 policy\"| Shield[Shield]
```

## 2. Runtime Architecture

```mermaid
graph TD
    subgraph Service
        Handle[HTTP handlers] --> State[AppState: config, pool, policy, workload map]
        Handle --> Store[(valuation schema)]
        Store --> Outbox[outbox row]
        Store --> Audit[audit journal]
        Admin[SDUI admin surface] --> Store
    end
```

The service boots on `sentin8::shell` and loads the workload registry map for the certificate-fallback identity path. The shield policy engine is the one the shell booted; every handler verifies the identity then evaluates the action.

## 3. Data Model

- `valuation.regressions` - keyed by `(env_id, prefix, model_version)`; Coefficients per postal prefix and model version
- `valuation.appraisals` - keyed by `(env_id, id)`; Recorded appraisals
- `valuation.finance_settings` - keyed by `(env_id, person_id)`; Mortgage settings per person

Every table enables and forces row-level security on `env_id`; the handler sets the tenant context on the connection before any statement. The `valuation.outbox` and `valuation.audit_journal` tables are created by the same `init.sql` and drained by the shell.

## 4. API Surface

| Route | Gate | Notes |
|---|---|---|
| `GET /v1/health` | none | Liveness |
| `POST /v1/appraisals` | `real8:valuation:appraisals:write` | Record an appraisal |
| `GET /v1/appraisals` | `real8:valuation:appraisals:read` | List appraisals |
| `GET /v1/regressions` | `real8:valuation:models:read` | List regression rows |
| `POST /v1/regressions` | `real8:valuation:models:write` | Upsert a regression row |
| `GET /v1/finance-settings` | `real8:valuation:appraisals:read` | Read finance settings |
| `POST /v1/finance-settings` | `real8:valuation:appraisals:write` | Save finance settings |
| `POST /v1/internal/schedules/run` | `real8:valuation:models:write` | Internal schedule entry point |

The operator surface (`/v1/admin/ui/{*page}` and the admin data routes) reads the same schema; the page path is a wildcard so a two-segment page (`regressions/new`) resolves. Emitted events:

| Event | When |
|---|---|
| `real8:valuation:model:updated` | Regression rows are loaded or replaced |
| `real8:valuation:appraisal:recorded` | An appraisal is recorded |

## 5. Cross-Cutting Concerns

### Authentication and authorization

Every handler verifies the bearer token (or the certificate workload identity) then evaluates the Shield action. The scope names are `real8:valuation:*`.

### Tenant resolution and RLS

The handler resolves `env_id` from the verified identity, opens a transaction, and calls `sentin8_set_tenant_context` before any statement.

### Idempotency

A write is keyed by the entity's natural key; a repeated request with the same facts returns the existing row. The outbox writes in the same transaction.

### Audit journaling

A mutation writes an audit event in the same transaction. The shell pushes pending journal rows to `Sentin8:Sys` and retries on failure.

### Health and readiness

`/v1/health` returns status, service name, version and build hash.

## 6. Failure Modes & Recovery

| Situation | Behavior |
|---|---|
| Bus outage | The outbox row persists and the relay retries |
| Sys audit outage | Journal rows persist and the push loop retries |
| Database outage | The transaction rolls back; the handler returns 500 |
| Missing registry row | The handler refuses or reports the absence, never a fabricated value |

## 7. Concurrency & Performance Model

Reads are bounded by a limit on the list routes; writes are single-transaction. No handler calls another service on the request path.

## 8. Invariants, Insecure-Defaults Rejected, Unsafe Rationale

- An appraisal matches the full six-character prefix (tier 3), then the five-character prefix (tier 2), then the four-character prefix (tier 1).
- No matching prefix returns zero with accuracy tier zero, never a fabricated value.
- A postal code must be six characters after normalization.
- The tax, area and tax-per-area bands refuse an implausible input with the band.
- Every table carries forced row-level security on `env_id`.

No `unsafe` code exists; the build forbids it.

## 9. Testing Strategy

- Unit tests pin the pure validation rules.
- Contract tests pin the SDUI surface and router-spec parity.
- The end-to-end suite drives the BFF proxy only.

## 10. Open Questions

- See the group [DESIGN.md](../DESIGN.md) section 10.
