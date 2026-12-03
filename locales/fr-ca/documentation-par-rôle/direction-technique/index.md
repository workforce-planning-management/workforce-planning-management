# Pour la direction technique (CTO)

**Perspective :** est-ce bien construit, mon équipe peut-elle le modifier en sécurité, et comment le savoir ?

## Ce que vous obtenez

| Sujet | Ce qui existe | Lire |
| --- | --- | --- |
| Pile technique | Rust avec Axum (Axa ) et PostgreSQL 18 pour l’API ; SvelteKit 2 avec Svelte 5 et TypeScript pour le client | [architecture.md](../../../../spec/architecture.md) |
| Règle de conception | Un cœur pur : les règles sont sans base de données ni horloge, testées de façon exhaustive, puis branchées aux contrôleurs | [AGENTS/backend-rust.md](../../../../AGENTS/backend-rust.md) |
| La spécification d’abord | Un changement, c’est une exigence, une décision, une tâche, du code et des tests ensemble ; chaque tâche dit ce qui n’a **pas** été vérifié | [AGENTS/spec-driven-delivery.md](../../../../AGENTS/spec-driven-delivery.md) |
| Tests | Tests unitaires des règles, tests de requêtes avec base de données, binaires d’application exécutés avec la connexion activée, tests unitaires et de navigateur du front-end. Contrôles par mutation : casser le code exprès et confirmer qu’un test échoue | [testing.md](../../../../spec/testing.md) |
| Décomptes | Générés à partir des fichiers, jamais recopiés à la main | [implementation-status.md](../../../../spec/implementation-status.md) |
| Chaîne d’approvisionnement | `cargo deny` pour les licences et les interdictions, crates partagés à version figée, une nomenclature logicielle à chaque publication | [production-readiness.md](../../../../spec/production-readiness.md) |
| Contrat d’API | OpenAPI, et un test qui échoue si une route enregistrée n’est pas documentée | [workforce-planning-management-service-with-rust/AGENTS.md](../../../../workforce-planning-management-service-with-rust/AGENTS.md) |
| Contrôle d’accès | La politique décide par action seulement ; les gestionnaires et une table de routes classée décident du besoin d’en connaître, et une analyse du code source échoue devant une route de lecture non classée | [auth.md](../../../../spec/auth.md) |
| Performance | [BENCHMARKS.md](../../../../BENCHMARKS.md) consigne ce qui a été mesuré ; un cadre de tests de charge distribués a été créé | [readiness-assessment.md](../../../../spec/readiness-assessment.md) |

## Comment contribuer

Lisez d’abord [AGENTS.md](../../../../AGENTS.md) : cinq règles, puis une carte par tâche.

<Footer>

> Cette traduction a été écrite par une IA et n’a pas été relue par un locuteur natif. En cas de différence avec la version anglaise (`locales/en-001/for/`), la version anglaise fait foi.
