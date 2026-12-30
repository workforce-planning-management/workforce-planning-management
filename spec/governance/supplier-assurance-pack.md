# Supplier assurance pack template (WPM-D214, WPM-T589)

A generic template for an organization that hosts, licenses, or supports Workforce Planning
Management (WPM) for a buyer (such as a health board, hospital trust, or public body) under
[supplier-assurance.md](../supplier-assurance.md).

> ⚠️ **Demo software, synthetic data only** ([regulatory.md](../regulatory.md)).
> Per **WPM-D214**, this public repository holds only generic templates and software evidence.
> A supplier's own certificates, cloud account identifiers, staff vetting records, sub-processor
> contracts, and buyer-specific configuration belong strictly in the supplier's private pack —
> never committed to this repository. Nothing here is legal advice.

## 1. Evidence inventory

Each row separates what the **repository** already supplies from what only the **supplier**
can supply in its private pack.

| Area | Buyer question | Source | Repository evidence (generic) | Supplier's private pack (required) |
| --- | --- | --- | --- | --- |
| Licensing | Licence permitting hosted commercial supply without source-disclosure duty | Repository | [LICENSE.md](../../LICENSE.md) (MIT / Apache-2.0 supplier note, WPM-T575); `scripts/check-licenses.py`; `LICENSES/` | Commercial licence / MSA signed with buyer; separate licence if SFIA content is loaded (WPM-D69) |
| No backdoor or shared accounts | Proof that no vendor backdoor or shared local account exists | Repository + Supplier | Sign-in only through configured IdP (PASETO or OIDC/Entra); production refuses to start with sign-in off or no signing keys ([auth.md](../auth.md), WPM-D52, `tests/enforcement/persona_matrix.rs`); `svc` restricted to service accounts; no support role grants default access (`tests/enforcement/field_separation.rs`, WPM-T586); support grant pure core (`support_access.rs`, WPM-T576) | IdP tenant configuration screenshots; quarterly access review log; proof no shared OS/DB/cloud accounts exist |
| Single-tenant isolation | Proof one buyer's data is isolated from every other buyer | Repository + Supplier | Organization allow-list pin (`WORKFORCE_PLANNING_MANAGEMENT_ORGANIZATION_ALLOWLIST`, WPM-R268, `tests/enforcement_tenant_pin.rs`) and database-to-deployment binding (`WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID`, WPM-R277, `tests/requests/deployment.rs`) | Cloud architecture diagram showing dedicated database, service instance, and KMS key per buyer (WPM-D215) |
| Authentication & MFA | SSO with MFA enforced | Repository + Supplier | OIDC/Entra guide ([entra-sign-in.md](../operations/entra-sign-in.md)); `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH_CONTEXT` over `amr`/`acr` on OIDC builds (WPM-R269, WPM-T579) | Buyer's IdP conditional-access / MFA policy confirmation and Entra claim test record |
| Field separation & special-category data | Sickness reason, diagnosis, disciplinary, and pay separation | Repository | [processor-inputs.md](processor-inputs.md) §2; `tests/enforcement/field_separation.rs` (catalogue check: 0 diagnosis/disciplinary columns); [assessment-checklist.md](assessment-checklist.md) §3 | Buyer's DPIA sign-off covering free-text guidance and line-manager sickness visibility decision |
| Encryption in transit & at rest | TLS 1.2/1.3 and AES-256 at rest | Repository + Supplier | Plaintext DB connections refused in production (WPM-T191); HSTS headers (`WPM-R73`); encrypted backup scripts (`scripts/backup.sh`, WPM-T192) | TLS proxy configuration, cipher suite scan, storage/DB encryption attestation, KMS region proof |
| Tamper-evident audit & SIEM | Append-only audit trail exported to buyer's SIEM without IP addresses | Repository + Supplier | Hash-chained `audit_logs` (`GET /api/audits/verify`, `verify_audit_chain`, `tests/requests/audit_chain.rs`); JSON Lines export (`GET /api/audits/export`, `tests/requests/audit_export.rs`); no IP stored (WPM-D218) | Scheduled off-database head-hash anchor log or SIEM ingestion proof; proxy log retention schedule |
| Supply chain, SBOM & patching | Dependency/image scanning, SBOM, provenance, patch SLA | Repository + Supplier | [SECURITY.md](../../SECURITY.md) §5; `cargo deny check`; `scripts/scan-image.sh`; CycloneDX 1.5 SBOM + SLSA v1.0 provenance (`scripts/container-release.sh`, `scripts/container-verify.sh`); weekly rescan workflow | Supplier's contractual patch SLA (e.g. 14 calendar days for critical), vulnerability remediation log |
| Independent security testing | Yearly CHECK / CREST penetration test | Supplier | Scope brief ([penetration-test-scope.md](penetration-test-scope.md), WPM-T587) | Signed CREST/CHECK test report, executive summary, and remediation re-test certificate (WPM-T201) |
| DPIA & Article 28 DPA inputs | Processor's inputs to buyer's DPIA and DPA | Repository + Supplier | [processor-inputs.md](processor-inputs.md) (Article 28(3) table, Article 9 catalogue, breach-scoping SQL); [dpia.md](dpia.md); [record-of-processing.md](record-of-processing.md); [data-flow.md](data-flow.md) | Executed Article 28 DPA with agreed breach-notification hours and signed sub-processor register |
| Backup, restore & exit | Encrypted backups, tested restore, erasure replay, exit destruction | Repository + Supplier | [backup-and-restore.md](../operations/backup-and-restore.md); [upgrade-and-migration.md](../operations/upgrade-and-migration.md); `scripts/restore-drill.sh` (erasure ledger replay + least-privilege roles) | Dated restore-drill logs from buyer-sized environments; signed exit export receipt and destruction record (WPM-D219) |
| Organizational assurance | Cyber Essentials Plus, ISO/IEC 27001, WIGTK, vetting, insurance | Supplier | [assessment-checklist.md](assessment-checklist.md) (honest "Not met" / "Deployer to answer" baseline) | Current certificates (WPM-T591), WIGTK submission (WPM-T592), BPSS/DBS vetting attestation & insurance schedules (WPM-T593) |
| Incident response | 24/7 incident response plan and exercise | Repository + Supplier | [runbook.md](../operations/runbook.md) "A suspected breach" + audit scoping queries in [processor-inputs.md](processor-inputs.md) §3 | 24/7 on-call rota, escalation contacts, and dated tabletop exercise report (WPM-T590) |

## 2. Shared responsibility summary

| Domain | Supplier (processor) | Buyer (controller) | WPM software |
| --- | --- | --- | --- |
| Identity & access | Configures OIDC/Entra integration; holds no shared or local accounts | Owns user lifecycle, MFA, group/role assignment, and support-grant approval | Offline token verification, ABAC policy, `require_auth` boot guard, `amr`/`acr` check |
| Isolation & residency | Provisions dedicated deployment, DB, and KMS per buyer in approved region | Approves hosting region and sub-processors | Organization allow-list pin (WPM-R268) and deployment-to-DB binding (WPM-R277) |
| Confidentiality & minimization | Restricts host/DB access; vets and trains support engineers | Completes DPIA, sets lawful bases, trains staff on free-text fields | Need-to-know reads, salary masking, zero diagnosis/disciplinary columns, audited reads |
| Availability, backups & upgrades | Operates backups, monitoring, restore drills, and maintenance windows | Agrees RPO/RTO and maintenance windows | Encrypted backup/restore scripts, erasure replay, rollback runbook |
| Security monitoring & incidents | Monitors alerts 24/7, contains incidents, notifies buyer within DPA hours | Decides regulator (e.g. ICO) and staff notifications | Hash-chained audit trail, SIEM JSONL export, breach-scoping SQL |
| Retention & exit | Runs scheduled sweeps, executes exit export and crypto/backup expiry | Sets retention schedule, confirms exit export receipt | Configurable retention schedule, erasure ledger, subject-access export |

## 3. Refresh cadence for the supplier's pack

Before sharing the pack with a buyer, the supplier confirms:

1. Every certificate (Cyber Essentials Plus, ISO/IEC 27001, insurance) is in date and covers hosting and support.
2. The latest release's SBOM, SLSA provenance, and image scan (`scripts/container-verify.sh`) match the deployed image digest.
3. The most recent restore drill and incident tabletop exercise dates are recorded.
4. No buyer-specific identifiers, keys, or secrets appear anywhere in any public repository.
