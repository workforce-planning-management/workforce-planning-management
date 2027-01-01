#!/usr/bin/env bash
# Build, scan, export portable OCI archives, generate CycloneDX 1.5 SBOMs and SLSA v1.0 /
# in-toto Statement v1 provenance, and sign with an independently controlled Ed25519 key
# via OpenSSH (`ssh-keygen -Y sign`, namespace `wpm-container-release`) (WPM-R333, WPM-D280).
#
# Usage:
#   WORKFORCE_PLANNING_MANAGEMENT_RELEASE_SIGNING_KEY_FILE=/path/to/ed25519 \
#     scripts/container-release.sh [--out DIR] [--tag TAG] [--arch amd64|arm64] [--unsigned]
#                                  [--skip-build] [--skip-scan] [--signer-identity ID] [--allow-dirty]
#
# `--arch` names every file for that architecture (`wpm-api-arm64.oci.tar`, `release-manifest-arm64.json`), so
# one release can hold both, and refuses an image built for another. It does not cross-build: run it on a
# machine of that architecture (WPM-R336). `--unsigned` leaves signing to `scripts/container-sign.sh`.
# The provenance names a commit, so a checkout with uncommitted changes is refused; `--allow-dirty` marks the
# revision `-dirty` instead. An image whose version or revision label says otherwise is refused too.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
engine="${CONTAINER_ENGINE:-podman}"
out_dir="${root}/target/container-release"
tag="local"
skip_build=0
skip_scan=0
arch=""
unsigned=0
signer_identity="${WORKFORCE_PLANNING_MANAGEMENT_RELEASE_SIGNER_IDENTITY:-release@workforce-planning-management.example}"
allow_dirty=0

while [ $# -gt 0 ]; do
  case "$1" in
    --out) out_dir="$2"; shift 2 ;;
    --tag) tag="$2"; shift 2 ;;
    --arch) arch="$2"; shift 2 ;;
    --unsigned) unsigned=1; shift ;;
    --skip-build) skip_build=1; shift ;;
    --skip-scan) skip_scan=1; shift ;;
    --signer-identity) signer_identity="$2"; shift 2 ;;
    --allow-dirty) allow_dirty=1; shift ;;
    *) echo "unknown option: $1" >&2; exit 64 ;;
  esac
done

case "$arch" in
  ""|amd64|arm64) ;;
  *) echo "--arch must be amd64 or arm64, not $arch" >&2; exit 64 ;;
esac
suffix="${arch:+-${arch}}"

key_file="${WORKFORCE_PLANNING_MANAGEMENT_RELEASE_SIGNING_KEY_FILE:-}"
if [ "$unsigned" != "1" ] && ! { [ -n "$key_file" ] && [ -f "$key_file" ]; }; then
  echo "set WORKFORCE_PLANNING_MANAGEMENT_RELEASE_SIGNING_KEY_FILE to an Ed25519 private key file" >&2
  exit 2
fi

api_image="localhost/wpm-api:${tag}"
ui_image="localhost/wpm-ui:${tag}"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "${root}/workforce-planning-management-service-with-rust/Cargo.toml" | head -n 1)"
revision="$(git -C "$root" rev-parse HEAD 2>/dev/null || echo unknown)"
built_at="$(date -u +%Y-%m-%dT%H:%M:%SZ)"

mkdir -p "$out_dir"
# Only retire outputs of this build. The other architecture can share this directory.
rm -f "$out_dir/release-manifest${suffix}.json" "$out_dir/release-manifest${suffix}.json.sig" \
  "$out_dir/scan-summary${suffix}.txt"
for key in wpm-api wpm-ui; do
  base="$out_dir/${key}${suffix}"
  rm -f "$base.oci.tar" "$base.sbom.cdx.json" "$base.provenance.intoto.json" "$base.provenance.intoto.json.sig"
done

if [ -n "$(git -C "$root" status --porcelain 2>/dev/null)" ]; then
  if [ "$allow_dirty" != "1" ]; then
    echo "refusing: the checkout has uncommitted changes, so no commit describes what would be signed (--allow-dirty marks it)" >&2
    exit 1
  fi
  revision="${revision}-dirty"
fi

if [ "$skip_build" != "1" ]; then
  IMAGE_TAG="$tag" VERSION="$version" REVISION="$revision" bash "${root}/scripts/container-build.sh" api
  IMAGE_TAG="$tag" VERSION="$version" REVISION="$revision" bash "${root}/scripts/container-build.sh" ui
fi

if [ -n "$arch" ]; then
  for image in "$api_image" "$ui_image"; do
    built="$("$engine" image inspect "$image" --format '{{ .Architecture }}')"
    [ "$built" = "$arch" ] || { echo "$image is a $built image, not $arch" >&2; exit 1; }
  done
fi

if [ "$skip_scan" != "1" ]; then
  SCAN_COUNTS_FILE="${out_dir}/scan-summary${suffix}.txt" bash "${root}/scripts/scan-image.sh" "$api_image" "$ui_image"
  # A release is not made from a scan that could not look for known exploited vulnerabilities (WPM-R333).
  if grep -q 'kev not checked' "${out_dir}/scan-summary${suffix}.txt"; then
    echo "refusing: the CISA KEV list was not checked; scan with the list before a release" >&2
    exit 1
  fi
fi

echo "== exporting portable OCI archives"
"$engine" save --format oci-archive --output "${out_dir}/wpm-api${suffix}.oci.tar" "$api_image"
"$engine" save --format oci-archive --output "${out_dir}/wpm-ui${suffix}.oci.tar" "$ui_image"

echo "== generating CycloneDX 1.5 SBOMs"
if command -v cargo-cyclonedx >/dev/null 2>&1; then
  (cd "${root}/workforce-planning-management-service-with-rust" && cargo cyclonedx --format json --spec-version 1.5 >/dev/null)
  mv "${root}/workforce-planning-management-service-with-rust/workforce-planning-management.cdx.json" "${out_dir}/wpm-api${suffix}.sbom.cdx.json"
  rm -f "${root}/workforce-planning-management-service-with-rust/crates/entity-ref/entity-ref.cdx.json" \
    "${root}/workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/workforce-planning-management-domain.cdx.json"
else
  echo "cargo-cyclonedx is required to generate wpm-api${suffix}.sbom.cdx.json" >&2
  exit 2
fi

# Enrich API SBOM with exact ca-certificates/tzdata versions recorded inside the FROM scratch image.
api_os_pkgs="$(python3 - "$out_dir/wpm-api${suffix}.oci.tar" <<'PY'
import io, json, sys, tarfile
with tarfile.open(sys.argv[1], "r:*") as tf:
    index = json.load(tf.extractfile("index.json"))
    mdig = index["manifests"][0]["digest"].split(":", 1)[1]
    manifest = json.load(tf.extractfile(f"blobs/sha256/{mdig}"))
    for layer in manifest.get("layers", []):
        ldig = layer["digest"].split(":", 1)[1]
        data = tf.extractfile(f"blobs/sha256/{ldig}").read()
        try:
            with tarfile.open(fileobj=io.BytesIO(data), mode="r:*") as lf:
                for member in lf.getmembers():
                    if member.isfile() and member.name.removeprefix("./") == "app/os-data-packages.tsv":
                        print(lf.extractfile(member).read().decode("utf-8"))
                        sys.exit(0)
        except tarfile.TarError:
            continue
sys.exit("API image lacks a readable app/os-data-packages.tsv")
PY
)"
# WPM-T725. Check both inventories before writing the release manifest.
# shellcheck disable=SC2016 # dpkg-query expands these fields inside the image.
ui_dpkg="$("$engine" run --rm --entrypoint dpkg-query "$ui_image" -W -f='${Package}\t${Version}\n')"
# Every package installed in the image, direct or not, read from its own node_modules.
ui_npm="$("$engine" run --rm --entrypoint node "$ui_image" -e '
const fs = require("fs"), path = require("path");
const found = new Set();
const dirs = (dir) => fs.readdirSync(dir, { withFileTypes: true }).filter((e) => e.isDirectory()).map((e) => e.name);
function pkg(at) {
  const file = path.join(at, "package.json");
  if (fs.existsSync(file)) {
    const { name, version } = JSON.parse(fs.readFileSync(file));
    if (name && version) found.add(name + "\t" + version);
  }
  const nested = path.join(at, "node_modules");
  if (fs.existsSync(nested)) walk(nested);
}
function walk(modules) {
  for (const name of dirs(modules)) {
    const at = path.join(modules, name);
    if (name === ".pnpm") {
      for (const store of dirs(at)) {
        const inner = path.join(at, store, "node_modules");
        if (fs.existsSync(inner)) walk(inner);
      }
    } else if (name.startsWith("@")) {
      for (const scoped of dirs(at)) pkg(path.join(at, scoped));
    } else if (!name.startsWith(".")) {
      pkg(at);
    }
  }
}
walk("/app/node_modules");
console.log([...found].sort().join("\n"));
')"
python3 - "${root}/workforce-planning-management-ui-with-svelte/package.json" "$ui_dpkg" "$ui_npm" \
  "${out_dir}/wpm-ui${suffix}.sbom.cdx.json" "$version" \
  "${out_dir}/wpm-api${suffix}.sbom.cdx.json" "$api_os_pkgs" <<'PY'
import json, re, sys
from pathlib import Path

package_json, ui_dpkg, ui_npm, ui_path, version, api_path, api_os_pkgs = sys.argv[1:]

def system_packages(image, inventory, required=()):
    components = []
    for number, line in enumerate(inventory.splitlines(), 1):
        row = re.fullmatch(r"(\S+)\t(\S+)", line)
        if not row:
            sys.exit(f"{image}: invalid system package name or version on line {number}")
        name, ver = row.groups()
        components.append({"type": "operating-system", "name": name, "version": ver,
                           "purl": f"pkg:deb/debian/{name}@{ver}"})
    if not components:
        sys.exit(f"{image}: empty system package inventory")
    missing = set(required) - {c["name"] for c in components}
    if missing:
        sys.exit(f"{image}: missing system packages: {', '.join(sorted(missing))}")
    return components

api = json.loads(Path(api_path).read_text(encoding="utf-8"))
api.setdefault("components", []).extend(system_packages("API", api_os_pkgs, ("ca-certificates", "tzdata")))

pkg = json.loads(Path(package_json).read_text(encoding="utf-8"))
comps = []
for row in ui_npm.splitlines():
    name, _, ver = row.partition("\t")
    if not name or not ver:
        sys.exit(f"UI: invalid npm package row {row!r}")
    comps.append({"type": "library", "name": name, "version": ver, "purl": f"pkg:npm/{name.replace('@', '%40')}@{ver}"})
absent = set(pkg.get("dependencies") or {}) - {c["name"] for c in comps}
if absent:
    sys.exit(f"UI: the image's node_modules lack: {', '.join(sorted(absent))}")
comps.extend(system_packages("UI", ui_dpkg))
ui = {
    "bomFormat": "CycloneDX",
    "specVersion": "1.5",
    "version": 1,
    "metadata": {
        "component": {"type": "application", "name": "workforce-planning-management-ui", "version": version}
    },
    "components": comps,
}
for path, sbom in ((api_path, api), (ui_path, ui)):
    Path(path).write_text(json.dumps(sbom, indent=2) + "\n", encoding="utf-8")
PY

echo "== computing OCI manifest digests, SLSA v1.0 provenance, and release manifest"
python3 - "$out_dir" "$version" "$revision" "$built_at" "$signer_identity" "$arch" <<'PY'
import hashlib, json, sys, tarfile
from pathlib import Path

out = Path(sys.argv[1])
version, revision, built_at, signer, arch = sys.argv[2:7]
suffix = f"-{arch}" if arch else ""

def sha256_file(p: Path) -> str:
    h = hashlib.sha256()
    with p.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()

def oci_digest(archive: Path) -> str:
    with tarfile.open(archive, "r:*") as tf:
        index = json.load(tf.extractfile("index.json"))
        return index["manifests"][0]["digest"]

def check_labels(key: str, archive: Path) -> None:
    """The image was built from the version and commit about to be signed, not an earlier build of the tag."""
    with tarfile.open(archive, "r:*") as tf:
        def blob(digest):
            return json.load(tf.extractfile("blobs/" + digest.replace(":", "/")))
        config = blob(blob(oci_digest(archive))["config"]["digest"])
    labels = (config.get("config") or {}).get("Labels") or {}
    for label, want in (("version", version), ("revision", revision)):
        found = labels.get(f"org.opencontainers.image.{label}")
        if found != want:
            sys.exit(f"{key}: image label {label} is {found!r}, not {want!r}; build the image from this checkout")

images = {}
for key in ("wpm-api", "wpm-ui"):
    arc = out / f"{key}{suffix}.oci.tar"
    sbom = out / f"{key}{suffix}.sbom.cdx.json"
    prov = out / f"{key}{suffix}.provenance.intoto.json"
    check_labels(key, arc)
    mdig = oci_digest(arc)
    arc_sha = sha256_file(arc)
    sbom_sha = sha256_file(sbom)
    statement = {
        "_type": "https://in-toto.io/Statement/v1",
        "subject": [
            {"name": key, "digest": {"sha256": mdig.split(":", 1)[1]}},
            {"name": arc.name, "digest": {"sha256": arc_sha}},
        ],
        "predicateType": "https://slsa.dev/provenance/v1",
        "predicate": {
            "buildDefinition": {
                "buildType": "https://workforce-planning-management.github.io/build/podman/v1",
                "externalParameters": {"source": "workforce-planning-management", "version": version, "revision": revision},
            },
            "runDetails": {
                "builder": {"id": "rootless-podman"},
                "metadata": {"finishedOn": built_at},
            },
        },
    }
    prov.write_text(json.dumps(statement, indent=2) + "\n", encoding="utf-8")
    images[key] = {
        "archive": arc.name,
        "archive_sha256": arc_sha,
        "manifest_digest": mdig,
        "sbom": sbom.name,
        "sbom_sha256": sbom_sha,
        "provenance": prov.name,
        "provenance_sha256": sha256_file(prov),
    }

manifest = {
    "schema": "wpm-container-release/v1",
    "version": version,
    "revision": revision,
    "built_at": built_at,
    "signer_identity": signer,
    "signature_namespace": "wpm-container-release",
    "images": images,
}
if arch:
    manifest["architecture"] = arch
(out / f"release-manifest{suffix}.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
PY

if [ "$unsigned" = "1" ]; then
  echo "ok: unsigned release bundle created in ${out_dir}; sign it with scripts/container-sign.sh"
  exit 0
fi

bash "${root}/scripts/container-sign.sh" --bundle "$out_dir" ${arch:+--arch "$arch"}

echo "ok: signed release bundle created in ${out_dir}"
