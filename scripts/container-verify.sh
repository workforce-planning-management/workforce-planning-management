#!/usr/bin/env bash
# Offline verification for a signed WPM container release bundle (WPM-R333, WPM-D280).
#
# Verifies with zero Google, Sigstore, GitHub, or registry access:
#   1. OpenSSH Ed25519 signature over release-manifest.json and both provenance files.
#   2. Every SHA-256 blob inside each `.oci.tar` OCI archive and the canonical manifest digest.
#   3. Archive, SBOM, and provenance SHA-256 checksums against the signed release manifest.
#   4. Non-empty CycloneDX 1.5 SBOM components and matching SLSA v1.0 provenance subjects.
#   5. Optional `--load` into rootless Podman without pulling from a registry.
#
# Usage:
#   scripts/container-verify.sh --bundle DIR --allowed-signers FILE --signer-identity ID [--arch amd64|arm64] [--load]
#
# `--arch` reads the files named for that architecture and refuses an archive whose image was built for another.
#   scripts/container-verify.sh --self-test
set -euo pipefail

run_self_test() {
  local tmp
  tmp="$(mktemp -d "${TMPDIR:-/tmp}/wpm-verify-selftest.XXXXXX")"
  trap 'rm -rf "$tmp"' RETURN

  ssh-keygen -q -t ed25519 -N "" -C "selftest@example.org" -f "$tmp/key"
  ssh-keygen -q -t ed25519 -N "" -C "other@example.org" -f "$tmp/other_key"
  printf 'selftest@example.org namespaces="wpm-container-release" %s\n' "$(cat "$tmp/key.pub")" > "$tmp/allowed_signers"
  printf 'other@example.org namespaces="wpm-container-release" %s\n' "$(cat "$tmp/other_key.pub")" > "$tmp/wrong_signers"

  mkdir -p "$tmp/bundle"
  python3 - "$tmp/bundle" <<'PY'
import hashlib, io, json, sys, tarfile
from pathlib import Path

bundle = Path(sys.argv[1])
def sha(b: bytes) -> str:
    return hashlib.sha256(b).hexdigest()

images = {}
for key in ("wpm-api", "wpm-ui"):
    arc = bundle / f"{key}.oci.tar"
    layer_bytes = f"fake-layer-{key}".encode()
    layer_sha = sha(layer_bytes)
    cfg_bytes = json.dumps({"config": {"Labels": {"org.opencontainers.image.version": "0.1.0", "org.opencontainers.image.revision": "abc"}}}).encode()
    cfg_sha = sha(cfg_bytes)
    man_bytes = json.dumps({"schemaVersion": 2, "config": {"digest": f"sha256:{cfg_sha}", "size": len(cfg_bytes)}, "layers": [{"digest": f"sha256:{layer_sha}", "size": len(layer_bytes)}]}).encode()
    man_sha = sha(man_bytes)
    idx_bytes = json.dumps({"schemaVersion": 2, "manifests": [{"digest": f"sha256:{man_sha}", "size": len(man_bytes)}]}).encode()
    with tarfile.open(arc, "w") as tf:
        for name, data in [
            ("oci-layout", b'{"imageLayoutVersion":"1.0.0"}'),
            ("index.json", idx_bytes),
            (f"blobs/sha256/{layer_sha}", layer_bytes),
            (f"blobs/sha256/{cfg_sha}", cfg_bytes),
            (f"blobs/sha256/{man_sha}", man_bytes),
        ]:
            info = tarfile.TarInfo(name)
            info.size = len(data)
            tf.addfile(info, io.BytesIO(data))
    sbom = bundle / f"{key}.sbom.cdx.json"
    sbom.write_text(json.dumps({"bomFormat": "CycloneDX", "specVersion": "1.5", "components": [{"name": "c"}]}))
    arc_sha = sha(arc.read_bytes())
    prov = bundle / f"{key}.provenance.intoto.json"
    prov.write_text(json.dumps({
        "_type": "https://in-toto.io/Statement/v1",
        "predicateType": "https://slsa.dev/provenance/v1",
        "subject": [{"name": key, "digest": {"sha256": man_sha}}, {"name": arc.name, "digest": {"sha256": arc_sha}}],
        "predicate": {"buildDefinition": {"externalParameters": {"version": "0.1.0", "revision": "abc"}}},
    }))
    images[key] = {
        "archive": arc.name, "archive_sha256": arc_sha, "manifest_digest": f"sha256:{man_sha}",
        "sbom": sbom.name, "sbom_sha256": sha(sbom.read_bytes()),
        "provenance": prov.name, "provenance_sha256": sha(prov.read_bytes()),
    }
(bundle / "release-manifest.json").write_text(json.dumps({
    "schema": "wpm-container-release/v1", "version": "0.1.0", "revision": "abc",
    "signer_identity": "selftest@example.org", "signature_namespace": "wpm-container-release",
    "images": images,
}))
PY

  ssh-keygen -Y sign -f "$tmp/key" -n wpm-container-release "$tmp/bundle/release-manifest.json" >/dev/null 2>&1
  ssh-keygen -Y sign -f "$tmp/key" -n wpm-container-release "$tmp/bundle/wpm-api.provenance.intoto.json" >/dev/null 2>&1
  ssh-keygen -Y sign -f "$tmp/key" -n wpm-container-release "$tmp/bundle/wpm-ui.provenance.intoto.json" >/dev/null 2>&1

  # 1. Valid bundle must pass
  bash "$0" --bundle "$tmp/bundle" --allowed-signers "$tmp/allowed_signers" --signer-identity selftest@example.org >/dev/null
  # 2. Wrong public key must fail
  if bash "$0" --bundle "$tmp/bundle" --allowed-signers "$tmp/wrong_signers" --signer-identity other@example.org >/dev/null 2>&1; then
    echo "self-test FAIL: wrong signer key accepted" >&2; exit 1
  fi
  # 3. Tampered SBOM must fail
  cp -a "$tmp/bundle" "$tmp/tampered-sbom"
  echo " " >> "$tmp/tampered-sbom/wpm-api.sbom.cdx.json"
  if bash "$0" --bundle "$tmp/tampered-sbom" --allowed-signers "$tmp/allowed_signers" --signer-identity selftest@example.org >/dev/null 2>&1; then
    echo "self-test FAIL: tampered SBOM accepted" >&2; exit 1
  fi
  # 4. Tampered archive must fail
  cp -a "$tmp/bundle" "$tmp/tampered-arc"
  echo "tamper" >> "$tmp/tampered-arc/wpm-api.oci.tar"
  if bash "$0" --bundle "$tmp/tampered-arc" --allowed-signers "$tmp/allowed_signers" --signer-identity selftest@example.org >/dev/null 2>&1; then
    echo "self-test FAIL: tampered OCI archive accepted" >&2; exit 1
  fi
  # 5. Two valid architectures from different commits, plus an arm64 image labelled amd64.
  local label dest
  for label in arm64 amd64 wrong; do
    dest="$tmp/pair"
    if [ "$label" = wrong ]; then
      dest="$tmp/wrong"
      label=amd64
    fi
    python3 - "$tmp/bundle" "$dest" "$label" <<'PY'
import hashlib, io, json, sys, tarfile
from pathlib import Path

source, out, label = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
out.mkdir(exist_ok=True)
def sha(b: bytes) -> str:
    return hashlib.sha256(b).hexdigest()

manifest = json.loads((source / "release-manifest.json").read_text())
for key, entry in manifest["images"].items():
    cfg = json.dumps({"os": "linux", "architecture": "arm64" if out.name == "wrong" else label}).encode()
    man = json.dumps({"schemaVersion": 2, "config": {"digest": f"sha256:{sha(cfg)}"}, "layers": []}).encode()
    idx = json.dumps({"schemaVersion": 2, "manifests": [{"digest": f"sha256:{sha(man)}"}]}).encode()
    arc = out / f"{key}-{label}.oci.tar"
    with tarfile.open(arc, "w") as tf:
        for name, data in [("index.json", idx), (f"blobs/sha256/{sha(cfg)}", cfg), (f"blobs/sha256/{sha(man)}", man)]:
            info = tarfile.TarInfo(name)
            info.size = len(data)
            tf.addfile(info, io.BytesIO(data))
    sbom = out / f"{key}-{label}.sbom.cdx.json"
    sbom.write_bytes((source / entry["sbom"]).read_bytes())
    prov = out / f"{key}-{label}.provenance.intoto.json"
    statement = json.loads((source / entry["provenance"]).read_text())
    statement["subject"] = [{"name": key, "digest": {"sha256": sha(man)}},
                            {"name": arc.name, "digest": {"sha256": sha(arc.read_bytes())}}]
    prov.write_text(json.dumps(statement))
    entry.update(archive=arc.name, archive_sha256=sha(arc.read_bytes()), manifest_digest=f"sha256:{sha(man)}",
                 sbom=sbom.name, provenance=prov.name, provenance_sha256=sha(prov.read_bytes()))
manifest["architecture"] = label
if label == "arm64":
    manifest["revision"] = "def"
(out / f"release-manifest-{label}.json").write_text(json.dumps(manifest))
PY
  WORKFORCE_PLANNING_MANAGEMENT_RELEASE_SIGNING_KEY_FILE="$tmp/key" \
    bash "$(dirname "$0")/container-sign.sh" --bundle "$dest" --arch "$label" >/dev/null 2>&1
  done
  bash "$0" --bundle "$tmp/pair" --arch arm64 --allowed-signers "$tmp/allowed_signers" --signer-identity selftest@example.org >/dev/null
  if bash "$0" --bundle "$tmp/wrong" --arch amd64 --allowed-signers "$tmp/allowed_signers" --signer-identity selftest@example.org >"$tmp/out" 2>&1; then
    echo "self-test FAIL: an arm64 image accepted as amd64" >&2; exit 1
  fi
  grep -q 'holds a linux/arm64 image, not linux/amd64' "$tmp/out" || { cat "$tmp/out" >&2; exit 1; }
  # A mixed release must fail before loading or pushing anything.
  if CONTAINER_ENGINE=false bash "$(dirname "$0")/container-publish.sh" --bundle "$tmp/pair" \
    --registry localhost:5000/test --arch amd64 --arch arm64 --allowed-signers "$tmp/allowed_signers" \
    --signer-identity selftest@example.org >"$tmp/out" 2>&1; then
    echo "self-test FAIL: mixed revisions accepted" >&2; exit 1
  fi
  grep -q 'is for 0.1.0 def, not 0.1.0 abc' "$tmp/out" || { cat "$tmp/out" >&2; exit 1; }

  # Repackaging one architecture only clears that architecture's outputs.
  touch "$tmp/pair/scan-summary-amd64.txt" "$tmp/pair/keep.sig"
  if CONTAINER_ENGINE=false bash "$(dirname "$0")/container-release.sh" --out "$tmp/pair" \
    --arch amd64 --unsigned --skip-build --skip-scan >/dev/null 2>&1; then
    echo "self-test FAIL: packaged without an engine" >&2; exit 1
  fi
  test -f "$tmp/pair/keep.sig"
  test ! -f "$tmp/pair/scan-summary-amd64.txt"
  bash "$0" --bundle "$tmp/pair" --arch arm64 --allowed-signers "$tmp/allowed_signers" --signer-identity selftest@example.org >/dev/null
  echo "self-test ok: offline verification passed valid bundles and rejected wrong key, tampered SBOM, tampered archive, and wrong architecture"
}

if [ "${1:-}" = "--self-test" ]; then
  run_self_test
  exit 0
fi

bundle=""
allowed_signers=""
signer_identity=""
arch=""
do_load=0
engine="${CONTAINER_ENGINE:-podman}"

while [ $# -gt 0 ]; do
  case "$1" in
    --bundle) bundle="$2"; shift 2 ;;
    --allowed-signers) allowed_signers="$2"; shift 2 ;;
    --signer-identity) signer_identity="$2"; shift 2 ;;
    --arch) arch="$2"; shift 2 ;;
    --load) do_load=1; shift ;;
    *) echo "unknown option: $1" >&2; exit 64 ;;
  esac
done

[ -n "$bundle" ] && [ -d "$bundle" ] || { echo "missing --bundle DIR" >&2; exit 2; }
[ -n "$allowed_signers" ] && [ -f "$allowed_signers" ] || { echo "missing --allowed-signers FILE" >&2; exit 2; }
[ -n "$signer_identity" ] || { echo "missing --signer-identity ID" >&2; exit 2; }

if ! grep -vE '^\s*(#|$)' "$allowed_signers" >/dev/null; then
  echo "refusing: allowed_signers file $allowed_signers contains no active signing keys" >&2
  exit 1
fi

verify_sig() {
  local file="$1"
  ssh-keygen -Y verify -f "$allowed_signers" -I "$signer_identity" -n wpm-container-release -s "${file}.sig" < "$file"
}

suffix="${arch:+-${arch}}"
verify_sig "${bundle}/release-manifest${suffix}.json"
verify_sig "${bundle}/wpm-api${suffix}.provenance.intoto.json"
verify_sig "${bundle}/wpm-ui${suffix}.provenance.intoto.json"

python3 - "$bundle" "$signer_identity" "$arch" <<'PY'
import hashlib, json, sys, tarfile
from pathlib import Path

bundle = Path(sys.argv[1])
expected_signer = sys.argv[2]
arch = sys.argv[3]
suffix = f"-{arch}" if arch else ""
manifest = json.loads((bundle / f"release-manifest{suffix}.json").read_text(encoding="utf-8"))
if manifest.get("schema") != "wpm-container-release/v1":
    sys.exit("invalid release-manifest schema")
if manifest.get("signer_identity") != expected_signer:
    sys.exit(f"signer_identity mismatch: manifest has {manifest.get('signer_identity')!r}, expected {expected_signer!r}")

if arch and manifest.get("architecture") != arch:
    sys.exit(f"architecture mismatch: manifest has {manifest.get('architecture')!r}, expected {arch!r}")

def sha256_file(p: Path) -> str:
    h = hashlib.sha256()
    with p.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()

# The signed manifest must name the very files whose signatures were checked above.
for key in ("wpm-api", "wpm-ui"):
    entry = (manifest.get("images") or {}).get(key)
    if not isinstance(entry, dict):
        sys.exit(f"missing image entry {key!r}")
    if (entry["archive"], entry["sbom"], entry["provenance"]) != (
            f"{key}{suffix}.oci.tar", f"{key}{suffix}.sbom.cdx.json", f"{key}{suffix}.provenance.intoto.json"):
        sys.exit(f"{key}: the release manifest names unexpected files")
    arc = bundle / entry["archive"]
    sbom = bundle / entry["sbom"]
    prov = bundle / entry["provenance"]
    if sha256_file(arc) != entry["archive_sha256"]:
        sys.exit(f"{key}: archive SHA-256 mismatch")
    if sha256_file(sbom) != entry["sbom_sha256"]:
        sys.exit(f"{key}: SBOM SHA-256 mismatch")
    if sha256_file(prov) != entry["provenance_sha256"]:
        sys.exit(f"{key}: provenance SHA-256 mismatch")

    sbom_data = json.loads(sbom.read_text(encoding="utf-8"))
    if sbom_data.get("bomFormat") != "CycloneDX" or not (sbom_data.get("components") or []):
        sys.exit(f"{key}: invalid or empty CycloneDX SBOM")

    # Verify every blob inside the OCI archive matches its filename SHA-256 digest.
    with tarfile.open(arc, "r:*") as tf:
        index = json.load(tf.extractfile("index.json"))
        mdig = index["manifests"][0]["digest"]
        if mdig != entry["manifest_digest"]:
            sys.exit(f"{key}: OCI manifest digest mismatch ({mdig} != {entry['manifest_digest']})")
        for member in tf.getmembers():
            norm = member.name.lstrip("./")
            if member.isfile() and norm.startswith("blobs/sha256/"):
                expected = norm.split("/", 2)[2]
                got = hashlib.sha256(tf.extractfile(member).read()).hexdigest()
                if got != expected:
                    sys.exit(f"{key}: corrupted OCI blob {norm}")

    if arch:
        with tarfile.open(arc, "r:*") as tf:
            def blob(digest):
                return json.load(tf.extractfile("blobs/" + digest.replace(":", "/")))
            config = blob(blob(entry["manifest_digest"])["config"]["digest"])
        if (config.get("os"), config.get("architecture")) != ("linux", arch):
            sys.exit(f"{key}: holds a {config.get('os')}/{config.get('architecture')} image, not linux/{arch}")

    prov_data = json.loads(prov.read_text(encoding="utf-8"))
    if prov_data.get("_type") != "https://in-toto.io/Statement/v1" or prov_data.get("predicateType") != "https://slsa.dev/provenance/v1":
        sys.exit(f"{key}: unexpected provenance statement format")
    subjects = {s["name"]: s["digest"]["sha256"] for s in prov_data.get("subject") or []}
    if subjects.get(key) != entry["manifest_digest"].split(":", 1)[1]:
        sys.exit(f"{key}: provenance subject digest mismatch")
    if subjects.get(arc.name) != entry["archive_sha256"]:
        sys.exit(f"{key}: provenance archive digest mismatch")
    print(f"ok: verified {key} ({entry['manifest_digest']})")
PY

if [ "$do_load" = "1" ]; then
  "$engine" load --input "${bundle}/wpm-api${suffix}.oci.tar"
  "$engine" load --input "${bundle}/wpm-ui${suffix}.oci.tar"
  echo "ok: loaded verified archives into ${engine}"
fi
