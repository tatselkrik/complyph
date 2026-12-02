#!/usr/bin/env bash
# Install one hash-pinned public scanner in a build directory, without root.
set -euo pipefail
tool_dir="${1:?Choose a tool directory}"
mkdir -p "$tool_dir"
curl --fail --location --silent --show-error --retry 2 \
  https://github.com/anchore/grype/releases/download/v0.122.1/grype_0.122.1_linux_amd64.tar.gz \
  -o "$tool_dir/grype.tar.gz"
printf '%s  %s\n' f1ba7e2917ee1395618de20a98da0aa7c0fb1788927797651047c50502a37538 "$tool_dir/grype.tar.gz" | sha256sum -c -
tar -xzf "$tool_dir/grype.tar.gz" -C "$tool_dir" grype
"$tool_dir/grype" --config packaging/native/grype.yaml db update
