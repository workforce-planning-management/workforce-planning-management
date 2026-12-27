# Independent container release signing (`deploy/signing/`)

WPM signs container image digests, SLSA v1.0 / in-toto Statement v1 provenance,
and release manifests with an independently controlled Ed25519 key using
OpenSSH (`ssh-keygen -Y sign` / `ssh-keygen -Y verify`, namespace
`wpm-container-release`). No Google, Sigstore (Fulcio/Rekor), or GitHub OIDC
service is required to sign or verify a release
([WPM-R333](../../spec/containerization-in-wpm.md),
[WPM-D280](../../spec/design.md)).

## Generate a release key pair (maintainer, offline)

```sh
umask 077
ssh-keygen -t ed25519 -a 100 -C "release@workforce-planning-management.example" -f ./wpm-release-ed25519
printf 'release@workforce-planning-management.example namespaces="wpm-container-release" %s\n' \
  "$(cat ./wpm-release-ed25519.pub)" >> deploy/signing/allowed_signers
```

Keep `wpm-release-ed25519` out of the repository. Store it in a hardware token,
offline vault, or protected release-environment secret
(`WORKFORCE_PLANNING_MANAGEMENT_RELEASE_SIGNING_KEY`). Distribute
`deploy/signing/allowed_signers` separately from the release archive so
consumers verify against an independently trusted public key.

## Verify a release bundle offline

A release holds a bundle for `amd64` and one for `arm64` in one folder; name the one you downloaded with
`--arch`. A bundle from a release before arm64, or from a local build, has no architecture in its file names: leave
`--arch` off.

```sh
bash scripts/container-verify.sh \
  --bundle ./release-bundle \
  --arch amd64 \
  --allowed-signers deploy/signing/allowed_signers \
  --signer-identity release@workforce-planning-management.example \
  --load
```

## Key rotation

Add the new public key line to `deploy/signing/allowed_signers` ahead of the
first release signed with it. Retain the old line until every release signed by
it is retired, then remove it in a committed change.
