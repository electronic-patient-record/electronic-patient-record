#!/bin/sh
# Resolve one untagged destination for both images, or log in to its host.
set -eu
case "$1" in
  resolve)
    image="$(printf '%s' "${RELEASE_REGISTRY:-ghcr.io/$GITHUB_REPOSITORY}" | tr '[:upper:]' '[:lower:]')"
    case "$image" in *[!a-z0-9./:_-]*) echo "invalid registry path" >&2; exit 2 ;; esac
    if ! printf '%s\n' "$image" | grep -Eq '^[a-z0-9][a-z0-9.-]*(:[0-9]+)?(/[a-z0-9]+([._-]+[a-z0-9]+)*)+$'; then
      echo "expected registry host and untagged image path" >&2
      exit 2
    fi
    printf 'image=%s\n' "$image"
    ;;
  podman|skopeo)
    host=${RELEASE_IMAGE%%/*}
    if [ "$host" = ghcr.io ]; then
      user=$GITHUB_ACTOR
      password=$GITHUB_TOKEN
    else
      user=${RELEASE_USERNAME:?set EPR_RELEASE_USERNAME}
      password=${RELEASE_PASSWORD:?set EPR_RELEASE_PASSWORD}
    fi
    client=$1
    set -- login
    if [ "$client" = podman ]; then
      # Share the auth file with skopeo and the attestation action.
      mkdir -p "$HOME/.docker"
      set -- login --authfile "$HOME/.docker/config.json"
    fi
    printf '%s' "$password" | "$client" "$@" "$host" -u "$user" --password-stdin
    ;;
  *) exit 2 ;;
esac
