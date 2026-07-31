# api-lmm-best-pay AUR package

This directory is a self-contained, source-built AUR submission pinned to the
reviewed upstream commit recorded in `PKGBUILD`. It builds the two Spring Boot
applications and the two Vite frontends serially.

## Build and install

From an AUR checkout:

```bash
makepkg -si
```

To separate package creation from installation:

```bash
makepkg -s
sudo pacman -U "$(makepkg --packagelist)"
```

`makepkg` downloads Maven and npm dependencies during `build()`. Use a clean,
network-enabled Arch build environment with adequate disk space. Tests run in
`check()` unless makepkg is explicitly invoked with its standard `--nocheck`
option.

## Post-install configuration

The package does not initialize the database, write nginx configuration, open
firewall ports, create secrets, or enable/start services.

1. Initialize a dedicated MariaDB database and account, then import the schema:

   ```bash
   sudo mariadb < /usr/share/api-lmm-best-pay/db/init.sql
   ```

2. Replace every placeholder in:

   ```text
   /etc/api-lmm-best-pay/server.env
   /etc/api-lmm-best-pay/demo.env
   ```

3. Copy `/usr/share/doc/api-lmm-best-pay/nginx.conf.example` into a
   site-managed nginx configuration, replace the host and TLS placeholders,
   validate it with `sudo nginx -t`, and reload nginx through the site's normal
   administration process.
4. Start only the services you intend to expose:

   ```bash
   sudo systemctl enable --now fastpay-server.service
   sudo systemctl enable --now fastpay-demo.service
   ```

The services bind to loopback ports 7001 and 7002 by default. The nginx
template publishes `/fastpay-admin/`, `/fastpay-merchant/`,
`/fastpay-server/`, and `/demo/`.

## Installed layout

```text
/usr/share/api-lmm-best-pay/
├── fastpay-server.jar
├── fastpay-demo.jar
├── db/init.sql
└── web/
    ├── fastpay-admin/
    └── fastpay-merchant/
/usr/share/doc/api-lmm-best-pay/
├── AUR.md
├── README.md
├── project-docs/
├── server.env.example
├── demo.env.example
└── nginx.conf.example
/usr/share/licenses/api-lmm-best-pay/LICENSE
/usr/lib/systemd/system/fastpay-server.service
/usr/lib/systemd/system/fastpay-demo.service
/usr/lib/sysusers.d/api-lmm-best-pay.conf
/usr/lib/tmpfiles.d/api-lmm-best-pay.conf
/etc/api-lmm-best-pay/server.env
/etc/api-lmm-best-pay/demo.env
/var/lib/api-lmm-best-pay/server/
/var/lib/api-lmm-best-pay/demo/
```

The two `/etc` files are pacman backup files. Upgrades preserve local edits and
may install new defaults as `.pacnew`. State and log directories are created
declaratively by tmpfiles and remain after package removal. Pacman may preserve
modified configuration as `.pacsave`; uninstalling the package never deletes
application data.

Site-specific MariaDB users/databases, TLS material, nginx virtual hosts,
firewall policy, DNS, and service enablement are intentionally separate from
package ownership.
