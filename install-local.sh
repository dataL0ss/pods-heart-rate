#!/usr/bin/env bash
# Build and install this Omarchy fork of Superwhisper Pods in user space.
# Works whether stock /usr/bin/pods is installed or not, and never touches system files.
#
# Usage:
#   ./install-local.sh             Build and install (or update) user daemon + Omarchy bar widget
#   ./install-local.sh --uninstall Remove user override (and revert to stock pods if installed)
set -euo pipefail

repo_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
user_bin="${HOME}/.local/bin"
user_icons="${HOME}/.local/share/icons/hicolor/scalable/status"
systemd_user="${HOME}/.config/systemd/user"
user_unit="${systemd_user}/podsd.service"
dropin_dir="${systemd_user}/podsd.service.d"
dropin_file="${dropin_dir}/override.conf"
plugin_link="${HOME}/.config/omarchy/plugins/superwhisper.pods"
stock_unit="/usr/lib/systemd/user/podsd.service"
stock_plugin="/usr/share/pods/plugin"

has_stock_pods() {
  [[ -f "${stock_unit}" ]]
}

if [[ ${1:-} == "--uninstall" ]]; then
  echo "Removing local pods-heart-rate installation..."
  rm -f "${user_bin}/pods" "${user_bin}/pods-ctl" "${dropin_file}"
  rmdir "${dropin_dir}" 2>/dev/null || true

  if has_stock_pods; then
    rm -f "${user_unit}"
    if [[ -d "${stock_plugin}" ]]; then
      mkdir -p "$(dirname -- "${plugin_link}")"
      ln -sfn "${stock_plugin}" "${plugin_link}"
    fi
    systemctl --user daemon-reload
    systemctl --user restart podsd.service || true
    if command -v omarchy-restart-shell >/dev/null 2>&1; then
      omarchy-restart-shell
    fi
    echo "Done. Reverted to stock pods."
  else
    systemctl --user disable --now podsd.service 2>/dev/null || true
    rm -f "${user_unit}"
    rm -f "${user_icons}"/pods-{buds,pro,max}-symbolic.svg
    if [[ -L "${plugin_link}" ]]; then
      if command -v omarchy >/dev/null 2>&1; then
        omarchy plugin disable superwhisper.pods >/dev/null 2>&1 || true
      fi
      rm -f "${plugin_link}"
    fi
    systemctl --user daemon-reload
    if command -v omarchy-restart-shell >/dev/null 2>&1; then
      omarchy-restart-shell
    fi
    echo "Done. Removed local pods-heart-rate installation."
  fi
  exit 0
fi

if ! command -v cargo >/dev/null 2>&1; then
  echo "Error: cargo is required to build pods. Install Rust (e.g. sudo pacman -S rust) and re-run." >&2
  exit 1
fi

echo "Building release pods binary..."
cargo build --release --manifest-path "${repo_dir}/Cargo.toml" -p pods

echo "Installing pods binary to ${user_bin}..."
mkdir -p "${user_bin}" "${systemd_user}" "$(dirname -- "${plugin_link}")"
install -m 755 "${repo_dir}/target/release/pods" "${user_bin}/pods"
ln -sfn pods "${user_bin}/pods-ctl"

if has_stock_pods; then
  # Keep stock package intact and redirect only ExecStart via a drop-in override.
  mkdir -p "${dropin_dir}"
  cat > "${dropin_file}" <<'EOF'
[Service]
ExecStart=
ExecStart=%h/.local/bin/pods daemon
EOF
else
  # Standalone install: install icons and the shipped user unit directly.
  rm -f "${dropin_file}"
  mkdir -p "${user_icons}"
  install -m 644 "${repo_dir}"/packaging/icons/pods-{buds,pro,max}-symbolic.svg "${user_icons}/"
  if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t "${HOME}/.local/share/icons/hicolor" || true
  fi
  install -m 644 "${repo_dir}/packaging/systemd/podsd.service" "${user_unit}"
fi

ln -sfn "${repo_dir}" "${plugin_link}"

echo "Starting podsd.service..."
systemctl --user daemon-reload
systemctl --user enable --now podsd.service
systemctl --user restart podsd.service

if command -v omarchy-shell >/dev/null 2>&1; then
  omarchy-shell -q shell rescanPlugins || true
fi
if command -v omarchy >/dev/null 2>&1; then
  omarchy plugin enable superwhisper.pods >/dev/null 2>&1 || true
fi
if command -v omarchy-restart-shell >/dev/null 2>&1; then
  echo "Restarting Omarchy shell..."
  omarchy-restart-shell
fi

echo ""
echo "Done! AirPods Pro 3 Heart Rate is live."
echo "Make sure ~/.local/bin is on your PATH, then try:"
echo "  pods set heart_rate true           (or press 'h' in the AirPods bar popup)"
echo "  pods set heart_rate_auto_off 5m    (off, 2m, 5m, 15m, or 30m)"
echo "To uninstall or revert to stock pods: ./install-local.sh --uninstall"
