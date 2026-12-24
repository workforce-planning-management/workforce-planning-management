//! **The schema migrations** (WPM-D193): one plain SQL file per migration in `migrations/`, applied in order by `sqlx`, each in
//! its own transaction. They are the 133 `SeaORM` migrations they replace, statement for statement, under the same names, so a
//! fresh database ends up with the same schema and rows either way.
//!
//! A database a `SeaORM` release migrated is adopted, not migrated again: [`up`] reads `seaql_migrations` once, when `sqlx` has
//! recorded nothing, and records those migrations as applied ([`sqlx::migrate::Migrator::skip`]), so only what is newer runs.
//! `SeaORM` applies its migrations in order, so what it recorded is always every migration up to some point; anything else (an
//! unknown name, or a gap) stops the boot with the name, because guessing would run a migration twice or not at all.

use axa::prelude::*;
use sqlx::PgPool;
use sqlx::migrate::Migrator;

/// Every migration, built into the binary.
pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// The migration that keeps a telephone number three ways (WPM-D152 question 2, WPM-T382), as it runs.
pub const PHONE_FORMS_SQL: &str = include_str!("../migrations/20261031000114_phone_forms.sql");

/// The statements of [`PHONE_FORMS_SQL`] that fill the derived columns from what is stored: the two digit updates and the two
/// E.164 updates. A request test runs them over rows of its own and compares them with `rules::phone`; running them again
/// changes nothing.
#[must_use]
pub fn phone_backfill() -> Vec<&'static str> {
    PHONE_FORMS_SQL
        .split(";\n\n")
        .map(str::trim)
        .map(|s| s.trim_end_matches(';'))
        .filter(|s| s.starts_with("UPDATE ") || s.starts_with("WITH plans"))
        .collect()
}

/// The `sqlx` version of a `SeaORM` migration name: `m20220101_000001_workers` is `20220101000001`, the file
/// `20220101000001_workers.sql`. `None` for a name not of that form. Pure, so the mapping is tested without a database.
#[must_use]
pub fn seaorm_version(name: &str) -> Option<i64> {
    let rest = name.strip_prefix('m')?;
    let (date, rest) = rest.split_once('_')?;
    let (sequence, _) = rest.split_once('_')?;
    if date.len() != 8 || sequence.len() != 6 {
        return None;
    }
    format!("{date}{sequence}").parse().ok()
}

/// The newest migration to record as applied for a `SeaORM` history: the last of `applied`, provided `applied` is exactly the
/// first migrations of `known`, in order. Pure, so a gap or an unknown name is tested without a database.
///
/// # Errors
/// The name that is unknown or out of place.
pub fn adopted_through(
    applied: &[String],
    known: &[i64],
) -> std::result::Result<Option<i64>, String> {
    let mut last = None;
    for (at, name) in applied.iter().enumerate() {
        let version = seaorm_version(name).ok_or_else(|| {
            format!("seaql_migrations names `{name}`, which is not a migration name")
        })?;
        match known.get(at) {
            Some(expected) if *expected == version => last = Some(version),
            Some(_) => {
                return Err(format!(
                    "seaql_migrations records `{name}` out of order or beside a gap; migrate with the release that wrote it first"
                ));
            }
            None => {
                return Err(format!(
                    "seaql_migrations records `{name}`, which this release does not know; it is newer than this binary"
                ));
            }
        }
    }
    Ok(last)
}

/// Record a `SeaORM` release's migrations as applied, once, when `sqlx` has recorded none. A no-op on a new database and on one
/// `sqlx` already migrated.
async fn adopt_seaorm_history(pool: &PgPool) -> Result<()> {
    let has = |table: &'static str| async move {
        sqlx::query_scalar::<_, bool>("SELECT to_regclass($1) IS NOT NULL")
            .bind(table)
            .fetch_one(pool)
            .await
    };
    if !has("seaql_migrations").await? {
        return Ok(());
    }
    if has("_sqlx_migrations").await?
        && sqlx::query_scalar::<_, bool>("SELECT EXISTS (SELECT 1 FROM _sqlx_migrations)")
            .fetch_one(pool)
            .await?
    {
        return Ok(());
    }
    let applied: Vec<String> =
        sqlx::query_scalar("SELECT version FROM seaql_migrations ORDER BY version")
            .fetch_all(pool)
            .await?;
    let known: Vec<i64> = MIGRATOR.iter().map(|m| m.version).collect();
    let Some(through) = adopted_through(&applied, &known).map_err(|e| Error::string(&e))? else {
        return Ok(());
    };
    MIGRATOR
        .skip(pool, Some(through))
        .await
        .map_err(|e| Error::string(&e.to_string()))?;
    tracing::info!(
        adopted = applied.len(),
        through,
        "recorded the SeaORM release's migrations as applied"
    );
    Ok(())
}

/// The migrations whose files changed after v0.1.4 had shipped them (the settings rename, WPM-T604), each with the SHA-384 of the
/// file v0.1.4 ran. Four changed only a comment; the fifth, the webhook table, changed a `CHECK` that migration 000146 brings
/// into line on every database. The list is closed: a released migration is never edited again, which a test holds.
pub const REWORDED_AFTER_V0_1_4: [(i64, &str); 5] = [
    (
        20_261_011_000_059,
        "e768ef8020d9096b6a76d44797bf3e9d103c894f2c42b826e062967fa7cb2df13e1de8b55d8651298c062edcc67c5807",
    ),
    (
        20_261_011_000_060,
        "c4b1cc1677ec6cabe2a11644717c6ef921ab07e82d29f6947b4b35ed6a2da6fd437f92d64b0d06f0a4cffb0b96221c54",
    ),
    (
        20_261_024_000_085,
        "00e4baef2c3ad6e134916461d893ab7658bdc8ed7a142baff58192f932295fb0f19db5670b171e4bfa58f13201e065ce",
    ),
    (
        20_261_031_000_115,
        "0ce639b98b78475d22c5538cbe3538329df11af26223d7333aa1761dc2c917521e9e16924b28c1a114a938f8d3b9c91d",
    ),
    (
        20_261_103_000_121,
        "7d493e128f1c798716ae71663e9626c883ebd40889fad02173fcfe20a886c6397e4c7462a7a70e94c2c5ffbeb16c6b1d",
    ),
];

/// Record the current checksum for a migration that v0.1.4 applied from its earlier wording, so a v0.1.4 database can be upgraded.
/// Only that exact earlier checksum is replaced: any other difference still stops the boot. A no-op everywhere else.
async fn accept_v0_1_4_wording(pool: &PgPool) -> Result<()> {
    let recorded: bool = sqlx::query_scalar("SELECT to_regclass('_sqlx_migrations') IS NOT NULL")
        .fetch_one(pool)
        .await?;
    if !recorded {
        return Ok(());
    }
    for (version, earlier) in REWORDED_AFTER_V0_1_4 {
        let Some(current) = MIGRATOR.iter().find(|m| m.version == version) else {
            continue;
        };
        let updated = sqlx::query(
            "UPDATE _sqlx_migrations SET checksum = $1 WHERE version = $2 AND checksum = decode($3, 'hex')",
        )
        .bind(current.checksum.as_ref())
        .bind(version)
        .bind(earlier)
        .execute(pool)
        .await?
        .rows_affected();
        if updated > 0 {
            tracing::info!(version, "accepted the wording v0.1.4 applied");
        }
    }
    Ok(())
}

/// Apply what is pending, after adopting a `SeaORM` history. `sqlx` holds a lock while it migrates, so instances booting together
/// take turns.
///
/// It runs on a connection of its own to the same database, with no limit on a statement or on a wait for a lock: those that `pool`
/// carries are for a request (WPM-R307), and an index on a large table takes longer (WPM-T791).
///
/// # Errors
/// An unknown or broken `SeaORM` history, a failed migration, or an applied migration whose file has changed.
pub async fn up(pool: &PgPool) -> Result<()> {
    let unlimited = pool
        .connect_options()
        .as_ref()
        .clone()
        .options([("statement_timeout", "0"), ("lock_timeout", "0")]);
    let own = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect_with(unlimited)
        .await?;
    let outcome = apply_pending(&own).await;
    own.close().await;
    outcome
}

async fn apply_pending(pool: &PgPool) -> Result<()> {
    adopt_seaorm_history(pool).await?;
    accept_v0_1_4_wording(pool).await?;
    MIGRATOR
        .run(pool)
        .await
        .map_err(|e| Error::string(&e.to_string()))
}

/// Each migration and whether it has run, oldest first.
///
/// # Errors
/// A database error.
pub async fn status(pool: &PgPool) -> Result<Vec<axa::postgres_sqlx::MigrationStatus>> {
    Ok(axa::postgres_sqlx::status(pool, &MIGRATOR).await?)
}

/// Drop every table and enum type, then migrate from nothing: a test's empty schema. **This destroys all data.**
///
/// # Errors
/// A database error or a failed migration.
pub async fn fresh(pool: &PgPool) -> Result<()> {
    axa::postgres_sqlx::dangerously_recreate(pool, &MIGRATOR)
        .await
        .map_err(|e| Error::string(&e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seaorm_name_maps_to_its_file_version() {
        assert_eq!(
            seaorm_version("m20220101_000001_workers"),
            Some(20_220_101_000_001)
        );
        assert_eq!(
            seaorm_version("m20261105_000133_course_requests"),
            Some(20_261_105_000_133)
        );
        for bad in [
            "20220101_000001_workers",
            "m2022010_000001_x",
            "m20220101_00001_x",
            "mxxxxxxxx_000001_x",
            "m",
        ] {
            assert_eq!(seaorm_version(bad), None, "{bad}");
        }
    }

    #[test]
    fn every_migration_file_has_a_seaorm_shaped_version() {
        assert_eq!(MIGRATOR.iter().count(), 154);
        for m in MIGRATOR.iter() {
            let name = format!(
                "m{}_{}_x",
                &m.version.to_string()[..8],
                &m.version.to_string()[8..]
            );
            assert_eq!(seaorm_version(&name), Some(m.version));
        }
    }

    /// A database that ran a migration refuses to start when its file changes, so a released file is never edited: a change is a new
    /// migration. After a release, move `RELEASED` to its last migration and take the new digest from the failure.
    #[test]
    fn a_released_migration_is_never_edited() {
        use sha2::{Digest, Sha384};
        const RELEASED: i64 = 20_261_224_000_150; // v0.2.4
        const DIGEST: &str = "959810b251aa524aa00a152d9e68521179e798c091425908377ed6f8a7a54a2f29dabd709c494cc70615eceb14d6a324";
        let mut all = Sha384::new();
        for m in MIGRATOR.iter().filter(|m| m.version <= RELEASED) {
            all.update(m.version.to_be_bytes());
            all.update(&m.checksum);
        }
        let digest = all.finalize().iter().fold(String::new(), |mut hex, byte| {
            use std::fmt::Write as _;
            write!(hex, "{byte:02x}").expect("a string takes every write");
            hex
        });
        assert_eq!(digest, DIGEST, "a released migration was edited");
    }

    #[test]
    fn the_phone_backfill_is_its_four_updates() {
        let backfill = phone_backfill();
        assert_eq!(backfill.len(), 4);
        assert!(backfill[0].starts_with("UPDATE worker_contact_details SET phone_mobile_digits"));
        assert!(backfill[3].starts_with("UPDATE emergency_contacts c SET phone_e164"));
    }

    #[test]
    fn only_an_unbroken_prefix_is_adopted() {
        let known = [20_220_101_000_001, 20_220_101_000_002, 20_220_101_000_003];
        let names = |v: &[&str]| v.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(adopted_through(&[], &known), Ok(None));
        assert_eq!(
            adopted_through(
                &names(&["m20220101_000001_a", "m20220101_000002_b"]),
                &known
            ),
            Ok(Some(20_220_101_000_002))
        );
        // A gap, an unknown name, and one newer than the binary are each refused, never guessed at.
        assert!(
            adopted_through(
                &names(&["m20220101_000001_a", "m20220101_000003_c"]),
                &known
            )
            .is_err()
        );
        assert!(adopted_through(&names(&["not_a_migration"]), &known).is_err());
        let all = names(&[
            "m20220101_000001_a",
            "m20220101_000002_b",
            "m20220101_000003_c",
            "m20991231_000001_z",
        ]);
        assert!(
            adopted_through(&all, &known)
                .unwrap_err()
                .contains("does not know")
        );
    }
}
