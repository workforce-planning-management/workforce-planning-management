//! API documentation endpoints: the `OpenAPI` spec + a Swagger UI page.
//!
//! Swagger UI assets are loaded from a CDN (swagger-ui-dist) to keep
//! the crate dependency-light, at one exact release with the hash of each
//! file, so the browser refuses anything else; the spec itself is served
//! from this service. To move to a newer release, take one at least two
//! weeks old and recompute both hashes (`openssl dgst -sha384 -binary`).

use axa::prelude::*;

/// The `OpenAPI` 3 document.
#[debug_handler]
async fn openapi_json() -> Result<Response> {
    format::json(crate::openapi::spec())
}

const SWAGGER_PAGE: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>Workforce Planning Management Service API</title>
  <link rel="stylesheet" href="https://unpkg.com/swagger-ui-dist@5.36.0/swagger-ui.css" integrity="sha384-z/AtSaOHGn5MJ5auAHXUypohywlIWLBZo1jeGmhdpVIbCnFhxAH92cwdV41oyINc" crossorigin="anonymous" />
</head>
<body>
  <div id="swagger-ui"></div>
  <script src="https://unpkg.com/swagger-ui-dist@5.36.0/swagger-ui-bundle.js" integrity="sha384-fUpRgC19yPykTqzdrUbdAg8NTiu16NEKf9U12J+IJWCg8/1mEI8f2+PEIz60Wyd+" crossorigin="anonymous"></script>
  <script>
    window.ui = SwaggerUIBundle({ url: '/api-docs/openapi.json', dom_id: '#swagger-ui' });
  </script>
</body>
</html>"#;

/// A Swagger UI page wired to `/api-docs/openapi.json`.
///
/// Disabled in production unless `WORKFORCE_PLANNING_MANAGEMENT_ENABLE_SWAGGER_UI=1` is set, so
/// production deployments do not serve third-party CDN scripts from the API origin.
#[debug_handler]
async fn swagger_ui(State(ctx): State<AppContext>) -> Result<Response> {
    let production = ctx.environment.is_production_like() && ctx.environment.to_string() != "demo";
    let enabled = crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_ENABLE_SWAGGER_UI")
        .is_some_and(|v| crate::auth::parse_bool(&v));
    if production && !enabled {
        return Err(Error::NotFound);
    }
    format::html(SWAGGER_PAGE)
}

/// Routes for the API documentation.
pub fn routes() -> Routes {
    Routes::new()
        .add("/api-docs/openapi.json", get(openapi_json))
        .add("/swagger-ui", get(swagger_ui))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every script and style the page takes from a CDN names one exact release and the hash of its bytes, so the page
    /// runs what was checked and nothing published since.
    #[test]
    fn the_swagger_page_pins_what_it_loads() {
        let assets: Vec<&str> = SWAGGER_PAGE
            .lines()
            .filter(|line| line.contains("https://"))
            .collect();
        assert_eq!(assets.len(), 2, "{assets:?}");
        for line in assets {
            let version = line
                .split("swagger-ui-dist@")
                .nth(1)
                .and_then(|rest| rest.split('/').next())
                .unwrap_or("");
            assert_eq!(version.split('.').count(), 3, "an exact version: {line}");
            assert!(line.contains(r#"integrity="sha384-"#), "a hash: {line}");
            assert!(line.contains(r#"crossorigin="anonymous""#), "{line}");
        }
    }
}
