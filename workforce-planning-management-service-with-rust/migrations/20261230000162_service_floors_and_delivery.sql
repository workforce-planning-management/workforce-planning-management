-- Migration: **critical-service floors, service delivery model, and per-service operations reservations**
-- (WPM-R258, WPM-T561).
--
-- Reference and aggregate records only: NO person or worker columns. Products and services are owned
-- elsewhere; WPM holds `service:` URNs and pool references only (WPM-D134).

CREATE TABLE IF NOT EXISTS service_floors (
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    id SERIAL PRIMARY KEY,
    pid UUID NOT NULL UNIQUE,
    organization_ref VARCHAR NOT NULL,
    service_ref VARCHAR NOT NULL CHECK (char_length(service_ref) BETWEEN 3 AND 200),
    pool_pid UUID NOT NULL REFERENCES skill_pools(pid) ON DELETE CASCADE,
    critical BOOLEAN NOT NULL DEFAULT TRUE,
    minimum_fte_centi BIGINT NOT NULL CHECK (minimum_fte_centi >= 1),
    deleted_at TIMESTAMPTZ NULL
);

CREATE UNIQUE INDEX IF NOT EXISTS service_floors_live_key
    ON service_floors (pool_pid, service_ref)
    WHERE deleted_at IS NULL;

CREATE INDEX IF NOT EXISTS service_floors_org_pool
    ON service_floors (organization_ref, pool_pid)
    WHERE deleted_at IS NULL;

CREATE TABLE IF NOT EXISTS service_delivery (
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    id SERIAL PRIMARY KEY,
    pid UUID NOT NULL UNIQUE,
    organization_ref VARCHAR NOT NULL,
    unit_ref VARCHAR NOT NULL CHECK (char_length(unit_ref) BETWEEN 1 AND 200),
    service_ref VARCHAR NOT NULL CHECK (char_length(service_ref) BETWEEN 3 AND 200),
    pool_pid UUID NOT NULL REFERENCES skill_pools(pid) ON DELETE CASCADE,
    deleted_at TIMESTAMPTZ NULL
);

CREATE UNIQUE INDEX IF NOT EXISTS service_delivery_live_key
    ON service_delivery (organization_ref, unit_ref, service_ref, pool_pid)
    WHERE deleted_at IS NULL;

CREATE INDEX IF NOT EXISTS service_delivery_org_service
    ON service_delivery (organization_ref, service_ref)
    WHERE deleted_at IS NULL;

CREATE TABLE IF NOT EXISTS service_reservations (
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    id SERIAL PRIMARY KEY,
    pid UUID NOT NULL UNIQUE,
    pool_pid UUID NOT NULL REFERENCES skill_pools(pid) ON DELETE CASCADE,
    service_ref VARCHAR NOT NULL CHECK (char_length(service_ref) BETWEEN 3 AND 200),
    reservation_bp INTEGER NOT NULL CHECK (reservation_bp BETWEEN 1 AND 10000),
    UNIQUE (pool_pid, service_ref)
);

CREATE INDEX IF NOT EXISTS service_reservations_pool
    ON service_reservations (pool_pid);
