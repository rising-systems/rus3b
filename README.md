# rus3b · Rust S3 Browser

Pronounced **Ruseb**. A Linux desktop S3 browser built with Rust, egui and the AWS SDK for Rust.

![rus3b browsing a test bucket](docs/browser.png)

## Run

On an x86-64 Linux desktop, open `dist/rus3b-x86_64.AppImage` or run it from a terminal.

```sh
chmod +x dist/rus3b-x86_64.AppImage
./dist/rus3b-x86_64.AppImage
```

If FUSE is unavailable, run `./dist/rus3b-x86_64.AppImage --appimage-extract-and-run`. The app uses your desktop's X11 or Wayland display, OpenGL drivers, system CA certificates and file chooser portal. The build targets Debian 12 and newer glibc systems. Rust and containers are only needed for development or building.

## Connect

1. Leave the endpoint blank for AWS or enter your provider's HTTPS endpoint. HTTP is allowed on localhost for development.
2. Enter the signing region and access keys. Fill in **Bucket** to open a bucket directly when your credentials cannot list all buckets. Use the bucket's region.
3. Choose **Connect** for a temporary session. To reuse the connection, first enable **Save profile** and give it a name.

Saved profiles keep the secret access key in the desktop's Secret Service keyring. The name, access key ID, region, endpoint and optional bucket go in `$XDG_CONFIG_HOME/rus3b/profiles.json` (normally `~/.config/rus3b/profiles.json`). If the keyring is unavailable, leave saving off. The app does not import or modify pys3b profiles.

## Browse and transfer

- Choose a bucket and click folders to open them. Use the breadcrumbs to go back. Filtering and select-all apply to loaded rows. **Load more** requests another page.
- Drop files onto the browser or choose **Upload files**. Confirm the destination before uploading. Existing S3 keys can be replaced. Files above 16 MiB use multipart uploads. Cancellation takes effect between upload parts, files or download chunks.
- Select files to download or delete them. Downloads use the original filename and never overwrite existing files. Download different versions of the same key into separate folders. A batch stops on the first failure.
- **Show versions** includes delete markers. Deleting a specific version is permanent. Removing a marker may make an older version visible again.
- Select one file for [**Details**](docs/details.png). Use **Copy details** to copy all properties, or select individual values. The toggle beside the logo hides and restores the sidebar.

## Sign a URL

Choose **Sign URL** in any open bucket or right-click a folder or file. Edit the bucket-relative path to target a new file, such as `/some/path/file2.txt`. A folder starts in PUT mode. A file starts in GET mode. A selected version only applies to GET requests for the original key.

Choose minutes, hours or days, up to seven days. **Save as default** remembers the amount and unit across restarts in `expiry.json` beside your profiles. Otherwise the change applies once.

GET links grant download access. PUT links and POST forms grant write access to that key. Treat signed output as a secret until it expires. For POST, send the generated fields and append the file as the last form part.

Page size lasts for the current session. Uploads run sequentially. The app uses path-style requests and static access keys. It does not handle temporary session tokens or automatically switch regions.

## Build in a container

From this repository on Linux x86-64, use either engine.

```sh
docker build --output type=local,dest=dist .
# or
podman build --output type=local,dest=dist .
```

The Dockerfile compiles locked dependencies, runs the unit tests and exports the AppImage. The packaging script verifies the upstream AppImage runtime with SHA-256. If the continuous release changes, verify the new runtime against the upstream release digest before updating the checksum.

## Integration test

Run the S3 round trip against a disposable Moto service. This does not publish ports or use AWS credentials.

```sh
podman build --target build -t localhost/rus3b-build .
server=$(podman run -d --rm docker.io/motoserver/moto:latest)
trap 'podman stop "$server"' EXIT
until podman exec "$server" curl -fsS http://localhost:5000/ >/dev/null; do sleep 1; done
podman run --rm --network "container:$server" localhost/rus3b-build \
  cargo test --locked --release -- --include-ignored
```
