# The test database with `plpgsql_check` (WPM-T690, WPM-R307): the same digest-pinned `postgres:18` image CI uses, plus the one
# extension that statically checks every PL/pgSQL routine the migrations define. The package is held to an exact version, so the build
# fails loudly when PGDG moves on, and the pin is bumped on purpose (the PGDG release date is 2026-11, checked 2026-12-02).
FROM docker.io/library/postgres:18@sha256:979bccfde35445db618c65107d27d08c6c21339d8dc3ad4c830c6633947be0e4
ARG PLPGSQL_CHECK_VERSION=2.11.1-1.pgdg13+1
RUN apt-get update \
 && apt-get install -y --no-install-recommends "postgresql-18-plpgsql-check=${PLPGSQL_CHECK_VERSION}" \
 && rm -rf /var/lib/apt/lists/*
# The build fails unless the pinned version is the one installed.
RUN test "$(dpkg-query -W -f='${Version}' postgresql-18-plpgsql-check)" = "${PLPGSQL_CHECK_VERSION}"
