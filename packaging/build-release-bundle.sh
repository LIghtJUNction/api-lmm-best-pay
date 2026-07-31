#!/usr/bin/env bash
set -euo pipefail

if [[ $# -lt 2 || $# -gt 3 ]]; then
    printf 'usage: %s VERSION ARCH [OUTPUT_DIR]\n' "$0" >&2
    exit 2
fi

version=$1
architecture=$2
output_directory=${3:-dist}
script_directory=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
repository_root=$(cd -- "${script_directory}/.." && pwd)
bundle_name="api-lmm-best-pay-${version}-${architecture}"
temporary_directory=$(mktemp -d)
bundle_root="${temporary_directory}/${bundle_name}"

cleanup() {
    rm -rf -- "${temporary_directory}"
}
trap cleanup EXIT

required_paths=(
    "${repository_root}/target/release/fastpay-server"
    "${repository_root}/fastpay-admin/dist"
    "${repository_root}/fastpay-merchant/dist"
    "${repository_root}/crates/fastpay-server/tools/migrate_mysql_to_sqlite.py"
)

for path in "${required_paths[@]}"; do
    if [[ ! -e "${path}" ]]; then
        printf 'required release input is missing: %s\n' "${path}" >&2
        exit 1
    fi
done

install -Dm755 "${repository_root}/target/release/fastpay-server" \
    "${bundle_root}/usr/bin/fastpay-server"
install -Dm755 "${repository_root}/crates/fastpay-server/tools/migrate_mysql_to_sqlite.py" \
    "${bundle_root}/usr/share/api-lmm-best-pay/tools/migrate_mysql_to_sqlite.py"

install -d \
    "${bundle_root}/usr/share/api-lmm-best-pay/web/fastpay-admin" \
    "${bundle_root}/usr/share/api-lmm-best-pay/web/fastpay-merchant"
cp -a "${repository_root}/fastpay-admin/dist/." \
    "${bundle_root}/usr/share/api-lmm-best-pay/web/fastpay-admin/"
cp -a "${repository_root}/fastpay-merchant/dist/." \
    "${bundle_root}/usr/share/api-lmm-best-pay/web/fastpay-merchant/"

install -Dm644 "${repository_root}/packaging/aur/fastpay-server.service" \
    "${bundle_root}/usr/lib/systemd/system/fastpay-server.service"
install -Dm644 "${repository_root}/packaging/aur/api-lmm-best-pay.sysusers" \
    "${bundle_root}/usr/lib/sysusers.d/api-lmm-best-pay.conf"
install -Dm644 "${repository_root}/packaging/aur/api-lmm-best-pay.tmpfiles" \
    "${bundle_root}/usr/lib/tmpfiles.d/api-lmm-best-pay.conf"
install -Dm640 "${repository_root}/packaging/aur/server.env" \
    "${bundle_root}/etc/api-lmm-best-pay/server.env"

documentation_root="${bundle_root}/usr/share/doc/api-lmm-best-pay"
install -Dm644 "${repository_root}/packaging/aur/server.env" \
    "${documentation_root}/server.env.example"
install -Dm644 "${repository_root}/packaging/aur/nginx.conf.example" \
    "${documentation_root}/nginx.conf.example"
install -Dm644 "${repository_root}/packaging/aur/README.md" \
    "${documentation_root}/AUR.md"
install -Dm644 "${repository_root}/README.md" "${documentation_root}/README.md"
install -d "${documentation_root}/project-docs"
cp -a "${repository_root}/docs/." "${documentation_root}/project-docs/"
install -Dm644 "${repository_root}/LICENSE" \
    "${bundle_root}/usr/share/licenses/api-lmm-best-pay-bin/LICENSE"

mkdir -p -- "${output_directory}"
tar --create --zstd --file "${output_directory}/${bundle_name}.tar.zst" \
    --directory "${temporary_directory}" "${bundle_name}"
(
    cd -- "${output_directory}"
    sha256sum "${bundle_name}.tar.zst" > "${bundle_name}.tar.zst.sha256"
)
