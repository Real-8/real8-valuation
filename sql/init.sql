-- SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
-- SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
-- SPDX-FileCopyrightText: Copyright Contributors to the Real8:Valuation
-- SPDX-License-Identifier: Apache-2.0

-- Real8:Valuation - schema `valuation`: the regression model rows, recorded
-- appraisals and the user finance settings.

CREATE SCHEMA IF NOT EXISTS valuation;

CREATE TABLE IF NOT EXISTS valuation.regressions (
    env_id          UUID NOT NULL,
    prefix          TEXT NOT NULL,
    model_version   INTEGER NOT NULL DEFAULT 1 CHECK (model_version > 0),
    sale_slope      DOUBLE PRECISION NOT NULL,
    sale_intercept  DOUBLE PRECISION NOT NULL,
    lease_slope     DOUBLE PRECISION NOT NULL,
    lease_intercept DOUBLE PRECISION NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (env_id, prefix, model_version)
);
CREATE INDEX IF NOT EXISTS idx_regressions_prefix
    ON valuation.regressions (env_id, prefix);

CREATE TABLE IF NOT EXISTS valuation.appraisals (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id          UUID NOT NULL,
    postal_code     TEXT NOT NULL,
    tax             DOUBLE PRECISION NOT NULL,
    square_feet     DOUBLE PRECISION NOT NULL,
    sale            DOUBLE PRECISION NOT NULL DEFAULT 0,
    lease           DOUBLE PRECISION NOT NULL DEFAULT 0,
    sale_accuracy   INTEGER NOT NULL DEFAULT 0 CHECK (sale_accuracy BETWEEN 0 AND 3),
    lease_accuracy  INTEGER NOT NULL DEFAULT 0 CHECK (lease_accuracy BETWEEN 0 AND 3),
    matched_prefix  TEXT,
    model_version   INTEGER NOT NULL DEFAULT 1,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_appraisals_created
    ON valuation.appraisals (env_id, created_at DESC);

CREATE TABLE IF NOT EXISTS valuation.finance_settings (
    env_id          UUID NOT NULL,
    person_id       UUID NOT NULL,
    upfront         DOUBLE PRECISION NOT NULL DEFAULT 0,
    monthly         DOUBLE PRECISION,
    rate            DOUBLE PRECISION NOT NULL DEFAULT 0,
    term            INTEGER NOT NULL DEFAULT 300,
    minimum         DOUBLE PRECISION NOT NULL DEFAULT 10,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (env_id, person_id)
);

ALTER TABLE valuation.regressions ENABLE ROW LEVEL SECURITY;
ALTER TABLE valuation.regressions FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS valuation_regressions_tenant ON valuation.regressions;
CREATE POLICY valuation_regressions_tenant ON valuation.regressions
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id())
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());
ALTER TABLE valuation.appraisals ENABLE ROW LEVEL SECURITY;
ALTER TABLE valuation.appraisals FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS valuation_appraisals_tenant ON valuation.appraisals;
CREATE POLICY valuation_appraisals_tenant ON valuation.appraisals
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id())
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());
ALTER TABLE valuation.finance_settings ENABLE ROW LEVEL SECURITY;
ALTER TABLE valuation.finance_settings FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS valuation_finance_settings_tenant ON valuation.finance_settings;
CREATE POLICY valuation_finance_settings_tenant ON valuation.finance_settings
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id())
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());


-- Local outbox (DBX producer path: written in the same transaction as the
-- domain change; the shell's relay drains it to Sentin8:Bus).
CREATE TABLE IF NOT EXISTS valuation.outbox (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id              UUID NOT NULL,
    event_type          TEXT NOT NULL,
    stream_family       TEXT NOT NULL,
    payload             JSONB NOT NULL,
    publisher_id_token  TEXT,
    publisher_subject   TEXT,
    relayed             BOOLEAN NOT NULL DEFAULT false,
    relayed_at          TIMESTAMPTZ,
    relay_attempts      INTEGER NOT NULL DEFAULT 0,
    next_retry_at       TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_valuation_outbox_unrelayed
    ON valuation.outbox (created_at) WHERE relayed = false;
ALTER TABLE valuation.outbox ENABLE ROW LEVEL SECURITY;
ALTER TABLE valuation.outbox FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS valuation_outbox_select ON valuation.outbox;
CREATE POLICY valuation_outbox_select ON valuation.outbox FOR SELECT
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id());
DROP POLICY IF EXISTS valuation_outbox_insert ON valuation.outbox;
CREATE POLICY valuation_outbox_insert ON valuation.outbox FOR INSERT
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());
DROP POLICY IF EXISTS valuation_outbox_update ON valuation.outbox;
CREATE POLICY valuation_outbox_update ON valuation.outbox FOR UPDATE
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id());

CREATE OR REPLACE FUNCTION valuation.valuation_notify_outbox() RETURNS TRIGGER
LANGUAGE plpgsql AS $fn$
BEGIN
    PERFORM pg_notify('valuation_outbox_changed', '');
    RETURN NEW;
END;
$fn$;
DROP TRIGGER IF EXISTS valuation_outbox_notify ON valuation.outbox;
CREATE TRIGGER valuation_outbox_notify AFTER INSERT ON valuation.outbox
    FOR EACH ROW EXECUTE FUNCTION valuation.valuation_notify_outbox();

-- Local audit spill journal (pushed to Sentin8:Sys by the shell).
CREATE TABLE IF NOT EXISTS valuation.audit_journal (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id          UUID NOT NULL,
    action          TEXT NOT NULL,
    target_resource_type TEXT,
    target_resource_id    TEXT,
    actor_user_id   TEXT,
    actor_subject_type TEXT,
    severity        TEXT NOT NULL DEFAULT 'info',
    correlation_id  TEXT,
    before_state    JSONB,
    after_state     JSONB,
    details         JSONB,
    pushed          BOOLEAN NOT NULL DEFAULT false,
    pushed_at       TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_valuation_audit_journal_unpushed
    ON valuation.audit_journal (created_at) WHERE pushed = false;
ALTER TABLE valuation.audit_journal ENABLE ROW LEVEL SECURITY;
ALTER TABLE valuation.audit_journal FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS valuation_audit_journal_dml ON valuation.audit_journal;
CREATE POLICY valuation_audit_journal_dml ON valuation.audit_journal
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id())
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'real8_valuation_service') THEN
        ALTER ROLE real8_valuation_service SET search_path = valuation, public;
        GRANT USAGE ON SCHEMA valuation TO real8_valuation_service;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA valuation TO real8_valuation_service;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA valuation TO real8_valuation_service;
    END IF;
END $$;
