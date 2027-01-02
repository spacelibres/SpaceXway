# SpaceXway.com deployment

Public address [www.spacexway.com](https://www.spacexway.com). Caddy serves HTTPS and redirects the apex domain to www. The app binds only to loopback. Public mode and the Caddy template block both /api/state and /api/slos. A local SLOS direct session publishes only counters to the local globe. Do not proxy the native receiver on port 8080. A desktop receiver still works with the local viewer.

## GitHub push

Configure the GitHub repository webhook for JSON push events at `https://www.spacexway.com/hooks/github` with certificate verification enabled. Keep the random secret in GitHub and a root-only file at `/etc/spacexway/hook`. Systemd supplies it to the listener via LoadCredential. Rotate it on both ends and restart spacexway-hook if changing the secret.

The receiver verifies HMAC-SHA256 against the exact request bytes, checks the numeric repository ID, owner and branch, then queues a fixed marker. The deploy worker fetches the tip independently, checks SHA256SUMS, tests the Rust viewer and builds the locked release. It never interpolates webhook input into shell commands. Repeated deliveries converge on the same main tip. A failed build leaves the last binary in place. Compare /version.json with GitHub main after deployment and verify the page separately.

## Host layout

- Root installs these systemd units, the deploy script and the hook binary under /opt/spacexway. The builder uses a private toolchain configured in /opt/spacexway/build-env. Maintain the receiver and deployment scripts separately from web releases.
- sxhook writes to /var/lib/sxhook/queue, a mode 2770 directory shared with group sxbuild. sxbuild owns the isolated checkout at /var/lib/sxbuild/repo and writes releases under /var/lib/spacexway. sxweb runs only the viewer.
- The Caddyfile imports spacexway.caddy. Review and validate before a reload. Enable spacexway.service, spacexway-hook.service and spacexway-deploy.path.
- To recover, stop the path unit, restore previous and previous.json as obs-listen and version.json, restart the app, then fix main and re-enable the path. Inspect the deployment unit journal before retrying. A manual deployment can be triggered with systemctl start spacexway-deploy.service.

推送到 main 后，验签成功才会触发独立构建。公开站点不读取本地接收机。通过 /version.json 核对已部署提交。

main への署名付きプッシュを確認した後にビルドします。公開サイトではローカル受信機の読み取りを無効にしています。
