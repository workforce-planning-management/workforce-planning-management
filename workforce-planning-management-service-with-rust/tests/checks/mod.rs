//! Checks that need no running service or need only their own database: the source and schema guards, the route table, the
//! schedule, the `health` command and the adoption of a database `SeaORM` migrated. Each was its own test binary until WPM-T534.

mod cryptography_inventory;
mod golden_outputs;
mod health_command;
mod metrics_catalogue;
mod migration_adoption;
mod mutating_routes_audit;
mod no_union_membership;
mod one_connection;
mod personal_data_inventory;
mod post_quantum_tls;
mod program;
mod route_coverage;
mod scheduler_config;
mod scoring_guards;
