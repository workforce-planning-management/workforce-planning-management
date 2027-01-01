//! Application wiring: [`App`] reads the environment, connects, registers routes, the blanket auth
//! guard and the API-version middleware, runs the command line, and holds the truncate lifecycle for
//! `workforce-planning-management`.

use axa::{
    AppContext, Environment, Error, Result,
    boot::{BootResult, TestApp},
    cli::{Cli, Command, DbCommand},
    config::{Config, Defaults, Logger, MB},
    routes::{AppRoutes, Routes},
    server,
    task::Tasks,
};
use axum::{
    Router as AxumRouter,
    extract::Request,
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::{auth, controllers, rules, tasks};

/// Blanket auth-enforcement middleware: reads `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH` per
/// request and delegates to the pure [`auth::enforce`] (public paths
/// and the disabled flag pass through; otherwise a valid bearer token —
/// PASETO or Keycloak JWT, per the `paseto`/`keycloak` Cargo feature —
/// is required (`401`) and its `attrs` must satisfy the ABAC policy
/// for the derived action (`403`)). On by default — see `auth.rs` and
/// `spec/auth.md`.
async fn require_auth_mw(mut req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    let method = req.method().clone();
    // The MCP endpoint (WPM-R149): the caller must be signed in, and each tool call is then decided by the API's own policy,
    // under the same token, so the endpoint adds no access (WPM-D101).
    if auth::require_auth() && method == axum::http::Method::POST && path == "/mcp" {
        return match auth::bearer_claims_refetching(req.headers()).await {
            Ok(claims) if controllers::mcp::token_is_for_this_resource(&claims.aud) => {
                req.extensions_mut().insert(auth::CachedClaims(claims));
                next.run(req).await
            }
            Ok(_) => (
                axum::http::StatusCode::UNAUTHORIZED,
                "the token was not issued for this MCP resource".to_string(),
            )
                .into_response(),
            Err((status, msg)) => (status, msg).into_response(),
        };
    }
    // The directory of concern routes, when the deployer has made it public (WPM-R298): no token, nothing but active routes.
    if controllers::concern_routes::is_public_read(
        &method,
        &path,
        req.headers()
            .contains_key(axum::http::header::AUTHORIZATION),
    ) {
        return next.run(req).await;
    }
    if !auth::require_auth() || auth::is_public_path(&path) {
        return next.run(req).await;
    }
    // Verify once (with shared key-rollover refetch on unknown `kid`, WPM-R300) and cache the
    // verified claims on the request so downstream middleware and extractors never re-verify.
    let claims = match auth::bearer_claims_refetching(req.headers()).await {
        Ok(claims) => claims,
        Err((status, msg)) => return (status, msg).into_response(),
    };
    // A self-service write (WPM-R130, WPM-D76) skips the policy's action check, which lets only HR
    // write; it still needs a valid token, and its handler resolves the person from that token.
    if rules::self_service::is_write(method.as_str(), &path) {
        req.extensions_mut().insert(auth::CachedClaims(claims));
        return next.run(req).await;
    }
    // An attribute-scoped write (an occupational-health role recording a status): the policy cannot
    // name that role, so the token's own attribute lets it past the action check. The handler
    // checks the attribute again; a caller without it is judged by the ordinary policy.
    if let Some(attribute) = rules::self_service::attribute_for_write(method.as_str(), &path)
        && claims
            .attrs
            .get(attribute)
            .is_some_and(|values| values.iter().any(|v| v == "true"))
    {
        req.extensions_mut().insert(auth::CachedClaims(claims));
        return next.run(req).await;
    }
    let policy = auth::policy().current();
    match auth::authorize_request(&claims, &method, &path, &policy) {
        Ok(()) => {
            req.extensions_mut().insert(auth::CachedClaims(claims));
            next.run(req).await
        }
        Err((status, msg)) => (status, msg).into_response(),
    }
}

/// The standing warning while sign-in is not enforced (WPM-D52).
fn warn_auth_off() {
    tracing::warn!(
        "WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH is off: sign-in is NOT enforced. Development only; production refuses to start this way"
    );
}

/// The tables a test boot empties, children before parents.
const TRUNCATED: &[&str] = &[
    "deployment",
    "idempotency_keys",
    "event_outbox",
    "post_fundings",
    "conversion_plans",
    "engagement_decisions",
    "engagement_reminders",
    "worker_health_records",
    "health_requirements",
    "equality_declarations",
    "flexible_working_requests",
    "resignations",
    "worker_contact_details",
    "engagement_status_assessments",
    "worker_contractor_details",
    "engagement_extensions",
    "start_decisions",
    "capacity_settings",
    "partner_commitments",
    "programme_demands",
    "skill_pool_members",
    "skill_pools",
    "audit_logs",
    "entitlement_acknowledgements",
    "wellbeing_entitlements",
    "pulse_responses",
    "pulse_surveys",
    "appraisal_responses",
    "appraisal_nominations",
    "appraisals",
    "notifications",
    "adjustment_requests",
    "ergonomic_items",
    "ergonomic_assessments",
    "program_placements",
    "early_career_programs",
    "pipeline_members",
    "talent_pipelines",
    "development_plan_items",
    "development_plans",
    "assessment_results",
    "assessments",
    "assessment_instruments",
    "benchmarks",
    "payroll_exceptions",
    "payslips",
    "payroll_runs",
    "succession_candidates",
    "succession_plans",
    "training_enrollments",
    "feedback_entries",
    "goals",
    "reviews",
    "review_cycles",
    "benefit_enrollments",
    "benefit_plans",
    "shift_assignments",
    "shifts",
    "leave_requests",
    "leave_entitlements",
    "time_entries",
    "onboarding_items",
    "interviews",
    "applications",
    "candidates",
    "requisitions",
    "workers",
];

/// The `workforce-planning-management` application.
pub struct App;
/// Every route group the service serves. Needs no database, so a test can read the list (`tests/checks/route_coverage.rs`).
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "central route registration table, one line per controller"
)]
pub fn route_groups() -> Vec<Routes> {
    vec![
        axa::health::routes(),
        controllers::hr_core::routes(),
        controllers::acquisition::routes(),
        controllers::assessments::routes(),
        controllers::workforce::routes(),
        controllers::development::routes(),
        controllers::learning::routes(),
        controllers::roles::routes(),
        controllers::cpd::routes(),
        controllers::mobility::routes(),
        controllers::lms::routes(),
        controllers::change::routes(),
        controllers::planning::routes(),
        controllers::capacity::routes(),
        controllers::conversion_plans::routes(),
        controllers::funding::routes(),
        controllers::governance::routes(),
        controllers::key_person::routes(),
        controllers::oversight::routes(),
        controllers::early_warning::routes(),
        controllers::oversight_packs::routes(),
        controllers::cutover::routes(),
        controllers::programmes::routes(),
        controllers::engagements::routes(),
        controllers::me::routes(),
        controllers::resignations::routes(),
        controllers::flexible_working::routes(),
        controllers::equality_monitoring::routes(),
        controllers::pay_transparency::routes(),
        controllers::pay_information::routes(),
        controllers::my_payslips::routes(),
        controllers::training_economics::routes(),
        controllers::individual_goals::routes(),
        controllers::padr::routes(),
        controllers::separation::routes(),
        controllers::injury_records::routes(),
        controllers::pay_assessment::routes(),
        controllers::human_capital::routes(),
        controllers::pay_range::routes(),
        controllers::bargaining::routes(),
        controllers::consultations::routes(),
        controllers::decision_gates::routes(),
        controllers::equipment::routes(),
        controllers::absence_categories::routes(),
        controllers::assignments::routes(),
        controllers::allocations::routes(),
        controllers::mandatory_learning::routes(),
        controllers::coverage_evidence::routes(),
        controllers::qualifications::routes(),
        controllers::bridges::routes(),
        controllers::category_vocabulary::routes(),
        controllers::cost_centres::routes(),
        controllers::financial_planning::routes(),
        controllers::holidays::routes(),
        controllers::policies::routes(),
        controllers::credentials::routes(),
        controllers::skill_mappings::routes(),
        controllers::ai_register::routes(),
        controllers::webhooks::routes(),
        controllers::positions::routes(),
        controllers::concern_routes::routes(),
        controllers::health_requirements::routes(),
        controllers::esco::routes(),
        controllers::sfia::routes(),
        controllers::framework_roles::routes(),
        controllers::career::routes(),
        controllers::reporting::routes(),
        controllers::groups::routes(),
        controllers::announcements::routes(),
        controllers::contacts::routes(),
        controllers::directory::routes(),
        controllers::duplicates::routes(),
        controllers::pay_scales::routes(),
        controllers::job_levels::routes(),
        controllers::grades::routes(),
        controllers::pay_positions::routes(),
        controllers::expenses::routes(),
        controllers::rotas::routes(),
        controllers::handover::routes(),
        controllers::movements::routes(),
        controllers::skill_gaps::routes(),
        controllers::training_plan::routes(),
        controllers::rota_swaps::routes(),
        controllers::transfers::routes(),
        controllers::talent::routes(),
        controllers::intelligence::routes(),
        controllers::workforce_analysis::routes(),
        controllers::payroll::routes(),
        controllers::wellbeing::routes(),
        controllers::appraisals::routes(),
        controllers::privacy::routes(),
        controllers::statutory_defaults::routes(),
        controllers::jurisdictions::routes(),
        controllers::notifications::routes(),
        controllers::ergonomics::routes(),
        controllers::adjustments::routes(),
        controllers::organizations::routes(),
        controllers::audits::routes(),
        controllers::docs::routes(),
        controllers::metrics::routes(),
        crate::security::routes(),
    ]
}

/// The routes, as `axa` serves them.
#[must_use]
pub fn app_routes() -> AppRoutes {
    route_groups()
        .into_iter()
        .fold(AppRoutes::empty(), AppRoutes::add_route)
}

/// A setting `axa` reads, as WPM finds it: `DB_URL`, else `DATABASE_URL`. axa 0.11 reads only `DB_URL`, but `sqlx`'s own tools
/// (`cargo sqlx`, and the query macros' build-time check) read `DATABASE_URL`, and every WPM deployment, script and guide set it, so
/// one variable still does both (WPM-T482). A blank value counts as unset. Pure over `get`, so it is tested without the process
/// environment.
fn setting(name: &str, get: impl Fn(&str) -> Option<String>) -> Option<String> {
    let nonblank = |name: &str| get(name).filter(|value| !value.trim().is_empty());
    match name {
        "DB_URL" => nonblank("DB_URL").or_else(|| nonblank("DATABASE_URL")),
        // axa 0.21 refuses a set `DATABASE_URL` in production as a renamed setting. WPM reads it above, so axa is not shown it.
        "DATABASE_URL" => None,
        _ => get(name),
    }
}

/// How long one statement may run on the server's connections before the database cancels it, in milliseconds (WPM-R307).
const DEFAULT_STATEMENT_TIMEOUT_MS: u64 = 10_000;
/// How long a statement may wait for a lock before the database gives up, in milliseconds (WPM-R307).
const DEFAULT_LOCK_TIMEOUT_MS: u64 = 5_000;

/// The deadlines on every wait a request's query can meet (WPM-R307, WPM-D246): a statement limit, a lock limit, and the pool wait that
/// `DB_CONNECT_TIMEOUT` already sets (5000 ms unless said). They are set on each connection as it opens, so every query inherits them.
/// **Only for the process that serves requests**: a task, an import and a migration are meant to run long, and keep none of the caps.
/// `DB_STATEMENT_TIMEOUT_MS` and `DB_LOCK_TIMEOUT_MS` set them, and `0` turns one off.
fn apply_database_deadlines(
    config: &mut Config,
    serves: bool,
    get: impl Fn(&str) -> Option<String> + Copy,
) -> Result<()> {
    if !serves {
        return Ok(());
    }
    let parse = |name: &str, default: u64| -> Result<u64> {
        get(name)
            .filter(|v| !v.trim().is_empty())
            .map_or(Ok(default), |value| {
                value.trim().parse::<u64>().map_err(|_| {
                    Error::string(&format!(
                        "{name} must be a whole number of milliseconds (0 turns it off)"
                    ))
                })
            })
    };
    let statement = parse("DB_STATEMENT_TIMEOUT_MS", DEFAULT_STATEMENT_TIMEOUT_MS)?;
    let lock = parse("DB_LOCK_TIMEOUT_MS", DEFAULT_LOCK_TIMEOUT_MS)?;
    // `axa` sets a statement limit through the URL's `options` and refuses a URL that has them already, so WPM writes both limits
    // into one `options` itself and leaves `axa`'s own setting at 0. A URL that sets `options` is the operator's to own: it is left alone.
    let uri = &mut config.database.uri;
    let query = uri.split_once('?').map_or("", |(_, query)| query);
    let operator_owns_options = query
        .split('&')
        .any(|pair| pair.starts_with("options=") || pair.starts_with("options%5B"));
    config.database.statement_timeout_ms = 0;
    if operator_owns_options {
        return Ok(());
    }
    let mut options = Vec::new();
    if statement > 0 {
        options.push(format!("-c%20statement_timeout%3D{statement}"));
    }
    if lock > 0 {
        options.push(format!("-c%20lock_timeout%3D{lock}"));
    }
    if !options.is_empty() {
        uri.push(if uri.contains('?') { '&' } else { '?' });
        uri.push_str("options=");
        uri.push_str(&options.join("%20"));
    }
    Ok(())
}

/// What the service falls back to when the environment does not say.
fn defaults() -> Defaults {
    Defaults {
        database: "workforce_planning_management",
        port: 1241,
        production_port: Some(1241),
        body_limit: 2 * MB,
        max_connections: 20,
        ..Defaults::default()
    }
}

/// The modules logged. `tower_http` stays at warnings: its request spans hold the whole URI with its query string, which WPM never
/// logs (WPM-R122); `src/request_log.rs` writes the request line instead.
fn log_filter(level: axa::logger::LogLevel) -> String {
    format!(
        "{}={level},axa={level},tower_http=warn",
        env!("CARGO_CRATE_NAME")
    )
}

/// A request that runs longer than this is answered `408` (WPM-R116), so a slow caller cannot hold a worker and a connection. Whole
/// seconds, rounded up.
fn request_timeout_seconds(milliseconds: Option<&str>) -> Result<u64> {
    let milliseconds = milliseconds.unwrap_or("30000");
    milliseconds
        .parse::<u64>()
        .map(|ms| ms.div_ceil(1000))
        .map_err(|_| Error::string("WORKFORCE_PLANNING_MANAGEMENT_REQUEST_TIMEOUT_MS must be a whole number of milliseconds"))
}

/// The browser origin(s) that may call the API directly. Production requires at least one and never
/// takes `*`, so a forgotten setting stops the service and does not open it to every origin.
fn cors_origins(origin: Option<&str>, required: bool) -> Result<Vec<String>> {
    let entries: Vec<String> = origin
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|o| !o.is_empty())
        .map(str::to_string)
        .collect();
    if entries.iter().any(|o| o == "*") {
        return Err(Error::string(
            "WORKFORCE_PLANNING_MANAGEMENT_CORS_ORIGIN is one origin, never `*`",
        ));
    }
    if entries.is_empty() {
        if required {
            return Err(Error::string(
                "environment variable `WORKFORCE_PLANNING_MANAGEMENT_CORS_ORIGIN` not found",
            ));
        }
        return Ok(Vec::new());
    }
    Ok(entries)
}

/// Whether `environment` carries production boot guards: `production` and any custom staging/pre-prod
/// environment (`is_production_like()`), excluding the deliberate local `demo` container profile.
fn is_hardened_env(environment: &Environment) -> bool {
    environment.is_production_like() && environment.to_string() != "demo"
}

/// The settings for `environment`. A process that serves reads every setting. One that does not (`db`, `task`) leaves out the settings only
/// a server reads (axa 0.23, `Config::for_task_from_lookup`), and production does not ask it for the browser origin, so a migration or a
/// task is not refused for a setting it never uses.
fn config_from(
    environment: &Environment,
    serves: bool,
    get: impl Fn(&str) -> Option<String> + Copy,
) -> Result<Config> {
    let lookup = |name: &str| setting(name, get);
    let mut config = if serves {
        Config::from_lookup(environment, &defaults(), lookup)?
    } else {
        Config::for_task_from_lookup(environment, &defaults(), lookup)?
    };
    if is_hardened_env(environment) {
        config.http.timeout_seconds = request_timeout_seconds(
            crate::compat::env_var_from("WORKFORCE_PLANNING_MANAGEMENT_REQUEST_TIMEOUT_MS", get)
                .as_deref(),
        )?;
        config.http.compression = true;
        let cors_raw =
            crate::compat::env_var_from("WORKFORCE_PLANNING_MANAGEMENT_CORS_ORIGIN", get)
                .filter(|v| !v.trim().is_empty())
                .or_else(|| get("CORS_ALLOWED_ORIGINS"));
        config.http.cors_origins = cors_origins(cors_raw.as_deref(), serves)?;
    } else {
        // Only production lets a browser call the API directly: the UI calls it through its own server.
        config.http.cors_origins = Vec::new();
    }
    apply_database_deadlines(&mut config, serves, get)?;
    if environment.to_string() == "demo" {
        // `axa` reads any other name as production-like. The container demo runs in the clear, on a database it migrates itself.
        config.http.timeout_seconds = 0;
        config.http.compression = false;
        config.http.hsts = false;
        config.database.auto_migrate = crate::compat::env_var_from("DB_AUTO_MIGRATE", get)
            .is_none_or(|value| crate::auth::parse_bool(&value));
    }
    if config.logger.override_filter.is_none() {
        config.logger.override_filter = Some(log_filter(config.logger.level));
    }
    Ok(config)
}

/// The application.
impl App {
    /// The service's version, with the build it came from.
    #[must_use]
    pub fn version() -> String {
        format!(
            "{} ({})",
            env!("CARGO_PKG_VERSION"),
            option_env!("BUILD_SHA")
                .or(option_env!("GITHUB_SHA"))
                .unwrap_or("dev")
        )
    }

    /// The configuration for `environment`: `axa`'s from the environment, with what WPM decides for itself.
    ///
    /// # Errors
    /// A setting is missing or does not parse.
    pub fn config(environment: &Environment) -> Result<Config> {
        config_from(environment, true, |name| std::env::var(name).ok())
    }

    /// The settings for a process that serves nothing: `db` and `task`.
    ///
    /// # Errors
    /// A setting a task reads is missing or does not parse.
    pub fn task_config(environment: &Environment) -> Result<Config> {
        config_from(environment, false, |name| std::env::var(name).ok())
    }

    /// How the service logs, for a process that serves nothing.
    ///
    /// # Panics
    /// Never in practice: the development defaults need no settings.
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "the development defaults need no settings; this runs once at start-up"
    )]
    pub fn logging() -> Logger {
        let environment = Environment::from_env();
        Self::task_config(&environment).map_or_else(
            |_| {
                let mut logger =
                    Config::from_lookup(&Environment::Development, &defaults(), |_| None)
                        .map(|config| config.logger)
                        .expect("the development defaults need no settings");
                logger.override_filter = Some(log_filter(logger.level));
                logger
            },
            |config| config.logger,
        )
    }

    /// Connect, and build the context handlers receive.
    ///
    /// # Errors
    /// The database cannot be reached.
    pub async fn context(environment: Environment, config: Config) -> Result<AppContext> {
        // Before anything opens a connection that may be `rediss://`.
        crate::shared_cache::install_tls_provider();
        let db = axa::db::connect(&config.database).await?;
        Ok(AppContext::new(environment, db, config))
    }

    /// The full router: `axa`'s standard middleware inside WPM's own layers.
    ///
    /// Errors become problems here as well as in [`Self::after_routes`], because `axa` compresses and a compressed body cannot be
    /// read after it: this pass has what a handler refused, that one what `axa` and WPM's own layers refused (WPM-D186).
    ///
    /// # Errors
    /// A boot check refuses to start.
    pub async fn router(ctx: &AppContext) -> Result<AxumRouter> {
        let router = app_routes()
            .into_router(ctx.clone())
            .layer(axum::middleware::from_fn(
                crate::money_boundary::exact_minor_mw,
            ))
            .layer(axum::middleware::from_fn(crate::problem::problem_mw));
        let router = axa::middleware::apply(router, &ctx.config.http)?;
        Self::after_routes(router, ctx).await
    }

    async fn db(ctx: &AppContext, command: DbCommand) -> Result<()> {
        match command {
            DbCommand::Migrate => crate::migrations::up(crate::db::pool(ctx)).await?,
            // The migrations are forward only (WPM-D193): a step back is a new migration, or a restore.
            DbCommand::Down { steps } => {
                return Err(Error::string(&format!(
                    "db down {steps}: the migrations have no down steps; write a new migration, or restore a backup"
                )));
            }
            DbCommand::Reset => crate::migrations::fresh(crate::db::pool(ctx)).await?,
            DbCommand::Status => {
                for m in crate::migrations::status(crate::db::pool(ctx)).await? {
                    let state = if m.applied { "applied" } else { "pending" };
                    println!("{}\t{state}\t{}", m.version, m.description);
                }
            }
            DbCommand::Truncate => Self::truncate(ctx).await?,
        }
        Ok(())
    }

    /// Run the command line.
    ///
    /// # Errors
    /// The command failed.
    pub async fn run(cli: Cli) -> Result<()> {
        let environment = cli.environment();
        // WPM builds its own config, not `cli.config` (axa 0.24): it reads WPM's prefixed settings and old names (WPM-D221), and a
        // task or a migration leaves out what only a server needs (`task_config`), so `check` and `health` below answer from it.
        let mut config = if matches!(cli.command, Command::Db { .. } | Command::Task { .. }) {
            Self::task_config(&environment)?
        } else {
            Self::config(&environment)?
        };
        if matches!(cli.command, Command::Check) {
            // WPM's own config, not `axa::cli::check`, which re-reads the environment and so reports `axa`'s timeout and CORS, not these.
            for (name, value) in config.settings() {
                println!("{name}={value}");
            }
            return Ok(());
        }
        if let Command::Health { ready, port } = cli.command {
            // `service health` (axa 0.16) on WPM's own config, as `check` is, so it asks the port WPM listens on.
            let port = port
                .or(config.server.internal_port)
                .unwrap_or(config.server.port);
            let path = if ready {
                axa::health::READY
            } else {
                axa::health::LIVE
            };
            axa::cli::probe(&config.server.binding, port, path, axa::cli::HEALTH_TIMEOUT).await?;
            println!("{path}: ok");
            return Ok(());
        }
        config.apply_cli(&cli);
        let ctx = Self::context(environment, config).await?;
        axa::logger::init(env!("CARGO_CRATE_NAME"), &ctx.config.logger);
        // One deployment, one database (WPM-R277): before any migration and before the port opens, the service's name is
        // compared with the name the database holds, so another deployment's database is neither changed nor served. Every
        // command is held to it but the rename, which is run exactly when the two are about to differ.
        let renaming = matches!(&cli.command, Command::Task { name: Some(name), .. } if name == tasks::deployment_rename::NAME);
        let binds = if renaming {
            None
        } else {
            let configured =
                crate::deployment::configured().map_err(|message| Error::string(&message))?;
            let decision = crate::deployment::check(
                crate::db::pool(&ctx),
                configured.as_deref(),
                is_hardened_env(&ctx.environment),
            )
            .await
            .map_err(|message| Error::string(&message))?;
            configured.filter(|_| decision == crate::deployment::Decision::Bind)
        };
        if ctx.config.database.auto_migrate && !matches!(cli.command, Command::Db { .. }) {
            crate::migrations::up(crate::db::pool(&ctx)).await?;
        }
        match cli.command {
            Command::Start { .. } => {
                // The first start with a name binds the database to it. Only a start binds: a migration or a task does not.
                if let Some(name) = &binds {
                    crate::deployment::bind(crate::db::pool(&ctx), name)
                        .await
                        .map_err(|message| Error::string(&message))?;
                }
                let router = Self::router(&ctx).await?;
                server::serve(router, &ctx.config.server).await
            }
            Command::Db { command } => Self::db(&ctx, command).await,
            Command::Task { name, params } => {
                let mut tasks = Tasks::default();
                Self::register_tasks(&mut tasks);
                // With no name, the task list (axa 0.24).
                tasks.run_or_list(name.as_deref(), &ctx, &params).await
            }
            Command::Check | Command::Health { .. } => Ok(()), // answered above
        }
    }

    #[expect(clippy::too_many_lines, reason = "boot checks first, then the layers")]
    /// The boot checks, then WPM's layers around the router.
    ///
    /// # Errors
    /// A boot check refuses to start.
    pub async fn after_routes(router: AxumRouter, ctx: &AppContext) -> Result<AxumRouter> {
        // Seed the active backend's verifier (boot-time key/JWKS fetch;
        // env fallback — the service always boots), then keep keys +
        // policy fresh.
        let production = is_hardened_env(&ctx.environment);
        // The shared cache: Redis in production, non-personal lookups only (WPM-D78).
        crate::compat::validate_secret_files().map_err(|message| Error::string(&message))?;
        let cache =
            crate::shared_cache::Cache::from_env().map_err(|cause| Error::string(&cause))?;
        crate::shared_cache::install(std::sync::Arc::new(cache));
        let redis = crate::compat::secret_var("REDIS_URL")
            .map_err(|message| Error::string(&message))?
            .filter(|uri| !uri.is_empty());
        if production && redis.is_none() {
            tracing::warn!(
                "REDIS_URL is not set, so each instance keeps its own in-memory cache; set it to share one"
            );
        }
        if let Some(uri) = &redis {
            let allow =
                crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_ALLOW_PLAINTEXT_REDIS")
                    .is_some_and(|v| auth::parse_bool(&v));
            match crate::hardening::redis_check(production, uri, allow) {
                Ok(Some(warning)) => tracing::warn!("{warning}"),
                Ok(None) => {}
                Err(message) => return Err(Error::string(&message)),
            }
        }
        crate::streaming::EventTransport::from_env().map_err(|message| Error::string(&message))?;
        auth::startup_check(
            auth::require_auth(),
            production,
            auth::key_source_configured(),
        )
        .map_err(|message| Error::string(&message))?;
        auth::validate_policy_setting(production).map_err(|message| Error::string(&message))?;
        auth::validate_keycloak_setting(production).map_err(|message| Error::string(&message))?;
        if auth::require_auth() {
            if !auth::key_source_configured() {
                tracing::warn!(
                    "sign-in is enforced but no token key source is configured: every request will be refused"
                );
            }
        } else {
            warn_auth_off();
            tokio::spawn(async {
                loop {
                    #[expect(
                        clippy::disallowed_methods,
                        reason = "WPM-D240: a production reminder interval, not a test wait"
                    )]
                    let nap = tokio::time::sleep(std::time::Duration::from_secs(600));
                    nap.await;
                    warn_auth_off();
                }
            });
        }
        // Production refuses a plaintext connection to the database (WPM-R116).
        let allow_plaintext =
            crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_ALLOW_PLAINTEXT_DATABASE")
                .is_some_and(|v| auth::parse_bool(&v));
        match crate::hardening::database_check(
            production,
            &ctx.config.database.uri,
            allow_plaintext,
        ) {
            Ok(Some(warning)) => tracing::warn!("{warning}"),
            Ok(None) => {}
            Err(message) => return Err(Error::string(&message)),
        }
        // Equality monitoring is special-category data and off unless a lawful basis is recorded
        // (WPM-R125, WPM-D74). A half-configured deployment does not start.
        match controllers::equality_monitoring::gate_from_env() {
            Ok(crate::rules::equality_monitoring::Gate::On {
                basis,
                config,
                floor,
            }) => {
                tracing::warn!(
                    categories = config.offered().len(),
                    floor,
                    "equality monitoring is ENABLED on the lawful basis recorded as: {basis}"
                );
            }
            Ok(crate::rules::equality_monitoring::Gate::Off) => {}
            Err(message) => return Err(Error::string(&message)),
        }
        // Workplace health requirements hold health data and are off unless the deployer records a
        // lawful basis (WPM-R128, WPM-D75).
        if let Some(basis) = rules::health_requirements::gate(
            crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_HEALTH_REQUIREMENTS_BASIS")
                .as_deref(),
        ) {
            tracing::warn!(
                "workplace health requirements are ENABLED on the lawful basis recorded as: {basis}"
            );
        }
        // The key that signs list cursors (WPM-D189). A value that is set but unusable stops the start; none is a key for
        // this process, which is enough for one instance and refuses another instance's cursors with a `422`.
        let cursor_key = controllers::cursor_key_from(
            crate::compat::secret_var("WORKFORCE_PLANNING_MANAGEMENT_CURSOR_KEY")
                .map_err(|message| Error::string(&message))?
                .as_deref(),
        )
        .map_err(|message| Error::string(&message))?;
        if cursor_key.is_none() && ctx.environment.is_production_like() {
            tracing::warn!(
                "WORKFORCE_PLANNING_MANAGEMENT_CURSOR_KEY is not set, so each instance signs list cursors with its own key; set it when more than one runs"
            );
        }
        controllers::install_cursor_key(cursor_key);
        // Every setting that has a range is checked once, here: a supplied but invalid one stops the start (RCA-IN-4).
        crate::settings::validate().map_err(|message| Error::string(&message))?;
        // The failed sign-in lockout (WPM-R242, WPM-D190). A count that is set but unreadable stops the start.
        let lockout = crate::security::lockout_from(
            crate::compat::env_var("LOCKOUT_CLIENT_ADDRESS_AFTER_COUNT").as_deref(),
        )
        .map_err(|message| Error::string(&message))?;
        if lockout.is_some() {
            tracing::info!(
                "a client address is locked out for up to 15 minutes after LOCKOUT_CLIENT_ADDRESS_AFTER_COUNT 401s"
            );
        }
        // The variable no longer does anything (WPM-D187). Refusing to start would take a running service down over it.
        if let Some(warning) = crate::security::trust_forwarded_warning(
            crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_TRUST_FORWARDED").as_deref(),
        ) {
            tracing::warn!("{warning}");
        }
        // A requirement on how people sign in that cannot be read, or cannot be checked by this build, stops the start (WPM-R269).
        auth::check_auth_context().map_err(|message| Error::string(&message))?;
        // A pinned deployment serves its own organizations only (WPM-R268): a list that does not read, or a database that
        // holds another's rows, stops the start.
        let pin = crate::tenant_pin::from_env().map_err(|message| Error::string(&message))?;
        if let Some(pin) = &pin {
            crate::tenant_pin::check_database(crate::db::pool(ctx), pin)
                .await
                .map_err(|message| Error::string(&message))?;
        }
        let pin = pin.map(std::sync::Arc::new);
        let pinned = |router: AxumRouter| match &pin {
            Some(pin) => router.layer(axum::middleware::from_fn_with_state(
                pin.clone(),
                crate::tenant_pin::tenant_pin_mw,
            )),
            None => router,
        };
        auth::init().await;
        auth::spawn_key_refresh().map_err(|message| Error::string(&message))?;
        auth::init_key_refetch().map_err(|message| Error::string(&message))?;
        auth::spawn_policy_watcher();
        // Later layers are outer: headers wrap everything (so a 401 or 429
        // carries them), the rate limit runs before the token is checked.
        // Need-to-know (WPM-R114) sits inside the sign-in guard: a token is verified first.
        // The idempotency check (WPM-R132) is innermost: by then the caller is signed in and allowed
        // past need-to-know, so a replay is only ever of the caller's own earlier success.
        // The MCP endpoint calls the API through a copy of it that has the sign-in and need-to-know layers, so a tool is
        // refused exactly as the route is.
        let api = pinned(router.clone().layer(axum::middleware::from_fn_with_state(
            ctx.clone(),
            crate::need_to_know::need_to_know_mw,
        )))
        .layer(axum::middleware::from_fn(require_auth_mw))
        .layer(axum::middleware::from_fn(crate::problem::problem_mw));
        let router = controllers::mcp::mount(router, api, ctx.clone());
        // The organization pin (WPM-R268) sits just inside the sign-in guard: it reads a verified token, and refuses before
        // need-to-know or a handler reads anything.
        let router = pinned(
            router
                .layer(axum::middleware::from_fn_with_state(
                    ctx.clone(),
                    crate::idempotency::idempotency_mw,
                ))
                .layer(axum::middleware::from_fn_with_state(
                    ctx.clone(),
                    crate::need_to_know::need_to_know_mw,
                )),
        )
        .layer(axum::middleware::from_fn(require_auth_mw))
        // A 401 says it wants a bearer token (RFC 6750) and, on /mcp, where the OAuth metadata is (WPM-T304).
        .layer(axum::middleware::from_fn(controllers::mcp::challenge_mw))
        .layer(axum::middleware::from_fn(
            crate::version::require_version_mw,
        ));
        // Outside sign-in, so it sees every 401, and inside the rate limit, which puts the address on the request
        // (WPM-R242, WPM-D190). Off unless a count is set.
        let router = match lockout {
            Some(limiter) => router.layer(axum::middleware::from_fn_with_state(
                limiter,
                axa::ratelimit::lock_out_failures,
            )),
            None => router,
        };
        Ok(router
            // Outside `axa`'s layers, so it resolves the address itself, from the same list (WPM-D187).
            .layer(axum::middleware::from_fn_with_state(
                std::sync::Arc::new(
                    crate::security::RateLimits::from_env(ctx.config.http.trusted_proxies.clone())
                        .map_err(|message| Error::string(&message))?,
                ),
                crate::security::rate_limit_mw,
            ))
            // Outside everything that refuses a request, so a 401, 406, 408, 429 or panic is a problem too (WPM-R238).
            .layer(axum::middleware::from_fn(crate::problem::problem_mw))
            .layer(axum::middleware::from_fn(
                crate::security::security_headers_mw,
            ))
            // Outermost: every response, a 401 or 429 included, carries the request id, and every
            // request leaves one line with no query string or identifier (WPM-R122).
            .layer(axum::middleware::from_fn(
                crate::request_log::request_log_mw,
            )))
    }

    /// Every task, for `task <name>` and the schedule.
    pub fn register_tasks(tasks: &mut Tasks) {
        tasks.register(tasks::seed::Seed);
        tasks.register(tasks::scim_push::ScimPush);
        tasks.register(tasks::webhook_deliver::WebhookDeliver);
        tasks.register(tasks::rota_reminders::RotaReminders);
        tasks.register(tasks::pay_progression_reminders::PayProgressionReminders);
        tasks.register(tasks::policy_reminders::PolicyReminders);
        tasks.register(tasks::snapshot::SnapshotHeadcount);
        tasks.register(tasks::replay_erasures::ReplayErasures);
        tasks.register(tasks::import_framework::ImportFramework);
        tasks.register(tasks::engagement_end_reminders::EngagementEndReminders);
        tasks.register(tasks::qualification_expiry_reminders::QualificationExpiryReminders);
        tasks.register(tasks::coverage_expiry_reminders::CoverageExpiryReminders);
        tasks.register(tasks::early_warning_sweep::EarlyWarningSweep);
        tasks.register(tasks::oversight_pack_freeze::OversightPackFreeze);
        tasks.register(tasks::import_esco::ImportEsco);
        tasks.register(tasks::import_sfia::ImportSfia);
        tasks.register(tasks::import_sfiaplus::ImportSfiaplus);
        tasks.register(tasks::verify_audit_chain::VerifyAuditChain);
        tasks.register(tasks::idempotency_purge::IdempotencyPurge);
        tasks.register(tasks::link_token_purge::LinkTokenPurge);
        tasks.register(tasks::webhook_log_purge::WebhookLogPurge);
        tasks.register(tasks::deployment_rename::DeploymentRename);
        // tasks-inject (do not remove)
    }

    /// Empty the tables tests depend on.
    ///
    /// # Errors
    /// Propagates a database failure.
    pub async fn truncate(ctx: &AppContext) -> Result<()> {
        // One `DELETE` per table, in this order (children first); a `TRUNCATE` would need a
        // privilege the runtime role does not hold.
        for table in TRUNCATED {
            sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM {table}")))
                .execute(crate::db::pool(ctx))
                .await?;
        }
        Ok(())
    }
}

impl TestApp for App {
    /// Boot under `test`: a fresh schema unless `WORKFORCE_PLANNING_MANAGEMENT_TEST_FRESH_SCHEMA=false`, then emptied unless `WORKFORCE_PLANNING_MANAGEMENT_TEST_TRUNCATE=false`. With
    /// `false` nothing touches the schema, because the role drill runs as a role that may not (`scripts/verify-db-roles.sh`).
    async fn boot_test() -> Result<BootResult> {
        let flag = |name: &str| crate::compat::env_var(name).is_none_or(|v| v != "false");
        let environment = Environment::Test;
        let config = Self::config(&environment)?;
        let app_context = Self::context(environment, config).await?;
        if flag("WORKFORCE_PLANNING_MANAGEMENT_TEST_FRESH_SCHEMA") {
            crate::migrations::fresh(crate::db::pool(&app_context)).await?;
        }
        if flag("WORKFORCE_PLANNING_MANAGEMENT_TEST_TRUNCATE") {
            Self::truncate(&app_context).await?;
        }
        let router = Self::router(&app_context).await?;
        Ok(BootResult {
            app_context,
            router: Some(router),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `axa::cli::parse` refuses `db down`, `db reset` and `db truncate` (WPM-R237, WPM-D185). `Cli::parse()` would not.
    #[test]
    fn the_binary_reads_its_arguments_through_the_guard() {
        let main = include_str!("bin/main.rs");
        assert!(main.contains("axa::cli::parse("));
        assert!(!main.contains("Cli::parse("));
    }

    #[test]
    fn the_database_is_db_url_else_database_url() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map(|(_, v)| (*v).to_string())
            }
        };
        let both = env(&[
            ("DB_URL", "postgres://a/x"),
            ("DATABASE_URL", "postgres://b/x"),
        ]);
        assert_eq!(setting("DB_URL", both).as_deref(), Some("postgres://a/x"));
        let old = env(&[("DATABASE_URL", "postgres://b/x")]);
        assert_eq!(setting("DB_URL", old).as_deref(), Some("postgres://b/x"));
        let blank = env(&[("DB_URL", " "), ("DATABASE_URL", "postgres://b/x")]);
        assert_eq!(setting("DB_URL", blank).as_deref(), Some("postgres://b/x"));
        assert_eq!(setting("DB_URL", env(&[])), None);
        // axa refuses a `DATABASE_URL` it is shown in production, so it is never shown (axa 0.21).
        assert_eq!(
            setting("DATABASE_URL", env(&[("DATABASE_URL", "postgres://b/x")])),
            None
        );
        // Only the database name falls back: another setting is read as it is.
        assert_eq!(
            setting("PORT", env(&[("DATABASE_URL", "postgres://b/x")])),
            None
        );
        assert_eq!(setting("PORT", env(&[("PORT", "1")])).as_deref(), Some("1"));
    }

    #[test]
    fn a_request_timeout_rounds_up_to_whole_seconds() {
        assert_eq!(request_timeout_seconds(None).unwrap(), 30);
        assert_eq!(request_timeout_seconds(Some("0")).unwrap(), 0);
        assert_eq!(request_timeout_seconds(Some("1001")).unwrap(), 2);
        assert_eq!(request_timeout_seconds(Some("1500")).unwrap(), 2);
        assert!(request_timeout_seconds(Some("soon")).is_err());
    }

    #[test]
    fn production_needs_one_origin_and_never_every_origin() {
        assert!(cors_origins(None, true).is_err());
        assert!(cors_origins(Some(" "), true).is_err());
        assert!(cors_origins(Some("*"), true).is_err());
        assert_eq!(
            cors_origins(Some("https://hr.example"), true).unwrap(),
            ["https://hr.example"]
        );
        assert_eq!(cors_origins(None, false).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn the_server_has_deadlines_on_its_database_waits_and_a_task_has_none() {
        let read = |extra: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                extra
                    .iter()
                    .chain([("DB_URL", "postgres://example/wpm?sslmode=require")].iter())
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| (*value).to_string())
            }
        };
        let server = config_from(&Environment::Development, true, read(&[])).unwrap();
        assert_eq!(
            server.database.statement_timeout_ms, 0,
            "axa's own setting stays off: WPM writes both limits"
        );
        assert!(
            server
                .database
                .uri
                .ends_with("&options=-c%20statement_timeout%3D10000%20-c%20lock_timeout%3D5000"),
            "{}",
            server.database.uri
        );
        // A task, an import and a migration are not capped.
        let task = config_from(&Environment::Development, false, read(&[])).unwrap();
        assert_eq!(task.database.statement_timeout_ms, 0);
        assert!(!task.database.uri.contains("lock_timeout"));
        // The operator can move each, and 0 turns one off.
        let tuned = config_from(
            &Environment::Development,
            true,
            read(&[
                ("DB_STATEMENT_TIMEOUT_MS", "2500"),
                ("DB_LOCK_TIMEOUT_MS", "0"),
            ]),
        )
        .unwrap();
        assert!(
            tuned
                .database
                .uri
                .ends_with("&options=-c%20statement_timeout%3D2500"),
            "{}",
            tuned.database.uri
        );
        assert!(!tuned.database.uri.contains("lock_timeout"));
        // A value that is not a number stops the service instead of silently running with none.
        assert!(
            config_from(
                &Environment::Development,
                true,
                read(&[("DB_LOCK_TIMEOUT_MS", "soon")])
            )
            .is_err()
        );
        // A URL with no query string gets one; one that already sets a lock limit is left alone.
        let bare = |name: &str| (name == "DB_URL").then(|| "postgres://example/wpm".to_string());
        assert!(
            config_from(&Environment::Development, true, bare)
                .unwrap()
                .database
                .uri
                .ends_with("wpm?options=-c%20statement_timeout%3D10000%20-c%20lock_timeout%3D5000")
        );
        let own = |name: &str| {
            (name == "DB_URL")
                .then(|| "postgres://example/wpm?options=-c%20lock_timeout%3D100".to_string())
        };
        assert_eq!(
            config_from(&Environment::Development, true, own)
                .unwrap()
                .database
                .uri,
            "postgres://example/wpm?options=-c%20lock_timeout%3D100"
        );
    }

    #[test]
    fn the_request_tracing_never_logs_a_uri() {
        assert!(log_filter(axa::logger::LogLevel::Debug).ends_with("tower_http=warn"));
    }

    #[test]
    fn development_and_demo_startup_defaults_are_deliberate() {
        let fallback = defaults();
        assert_eq!(fallback.database, "workforce_planning_management");
        assert_eq!(fallback.port, 1241);
        assert_eq!(fallback.production_port, Some(1241));
        assert_eq!(fallback.max_connections, 20);

        let read = |name: &str| {
            [("DB_URL", "postgres://example/wpm?sslmode=require")]
                .into_iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        };
        let development = config_from(&Environment::Development, true, read).unwrap();
        assert_eq!(development.http.cors_origins, Vec::<String>::new());
        assert!(development.logger.override_filter.is_some());

        let demo = config_from(&Environment::Other("demo".to_string()), true, read).unwrap();
        assert_eq!(demo.http.timeout_seconds, 0);
        assert!(!demo.http.compression);
        assert!(!demo.http.hsts);
        assert_eq!(demo.http.cors_origins, Vec::<String>::new());
        assert!(demo.database.auto_migrate);

        let production = config_from(&Environment::Production, true, |name| {
            [
                ("DB_URL", "postgres://example/wpm?sslmode=require"),
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_CORS_ORIGIN",
                    "https://hr.example",
                ),
                ("WORKFORCE_PLANNING_MANAGEMENT_REQUEST_TIMEOUT_MS", "1500"),
            ]
            .into_iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_string())
        })
        .unwrap();
        assert_eq!(production.http.timeout_seconds, 2);
        assert!(production.http.compression);
        assert_eq!(production.http.cors_origins, ["https://hr.example"]);

        // A migration or a task in production needs no browser origin; a server does.
        let database_only = |name: &str| {
            (name == "DB_URL").then(|| "postgres://example/wpm?sslmode=require".to_string())
        };
        assert!(config_from(&Environment::Production, true, database_only).is_err());
        assert!(
            config_from(
                &Environment::Other("staging".to_string()),
                true,
                database_only
            )
            .is_err()
        );
        let staging = config_from(&Environment::Other("staging".to_string()), true, |name| {
            [
                ("DB_URL", "postgres://example/wpm?sslmode=require"),
                (
                    "CORS_ALLOWED_ORIGINS",
                    "https://staging.example, https://admin.example",
                ),
            ]
            .into_iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_string())
        })
        .unwrap();
        assert_eq!(
            staging.http.cors_origins,
            ["https://staging.example", "https://admin.example"]
        );
        // Both set: the service's own setting is used and the general one is not read (WPM-T726).
        let both = config_from(&Environment::Production, true, |name| {
            [
                ("DB_URL", "postgres://example/wpm?sslmode=require"),
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_CORS_ORIGIN",
                    "https://hr.example",
                ),
                ("CORS_ALLOWED_ORIGINS", "https://other.example"),
            ]
            .into_iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_string())
        })
        .unwrap();
        assert_eq!(both.http.cors_origins, ["https://hr.example"]);
        let task = config_from(&Environment::Production, false, database_only).unwrap();
        assert_eq!(task.http.cors_origins, Vec::<String>::new());

        assert!(App::version().starts_with(env!("CARGO_PKG_VERSION")));
    }
}
