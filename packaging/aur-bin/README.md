# api-lmm-best-pay-bin Arch package

This package installs the prebuilt Rust server and both compiled Vue frontends
from the matching signed GitHub release. `makepkg` only downloads, verifies and
packs files; it does not run Cargo, npm or frontend builds.

## Build and install

```bash
makepkg -s
sudo pacman -U "$(makepkg --packagelist)"
```

The release archive checksum is published beside the archive and checked again
in `prepare()`. Review the `PKGBUILD` and release provenance before installation.

After installation, configure `/etc/api-lmm-best-pay/server.env`, adapt the nginx
example under `/usr/share/doc/api-lmm-best-pay/`, then enable
`fastpay-server.service`. The service retains `CPUQuota=20%` so the co-located API
relay has CPU headroom.
