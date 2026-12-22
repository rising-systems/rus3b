# rus3b · Rust S3 Browser

Pronounced **Ruseb**. Browse Amazon S3 and compatible storage on Windows, macOS and Linux. Built with Rust, egui and the AWS SDK for Rust.

> **Experimental project**
>
> rus3b is a side experiment developed outside rising systems’ internal controls. It comes with no guarantees of support, security, reliability or fitness for any purpose. Use it at your own risk. This open-source software is provided as is under the [MIT License](LICENSE). To the extent permitted by law, the authors and copyright holders disclaim all warranties and liability, including for data loss.

![rus3b browsing a test bucket](docs/browser.png)

## Run

Choose the package for your computer from [GitHub Releases](https://github.com/rising-systems/rus3b/releases). No Rust installation is needed to run it.

| Platform | Package | How to run |
| --- | --- | --- |
| Windows x86-64 | `rus3b-windows-x86_64.exe` | Open the portable executable. |
| macOS Apple Silicon | `rus3b-macos-arm64.dmg` | Open the disk image and drag rus3b to Applications. |
| macOS Intel | `rus3b-macos-x86_64.dmg` | Open the disk image and drag rus3b to Applications. |
| Linux x86-64 | `rus3b-x86_64.AppImage` | Run `chmod +x rus3b-x86_64.AppImage`, then open the file. |

Windows builds are unsigned. macOS builds use an ad hoc signature unless Apple signing and notarization credentials are configured. Your operating system may block unverified downloads. Release assets include `SHA256SUMS` to check download integrity.

The AppImage targets Debian 12 and newer glibc systems with X11 or Wayland, OpenGL and a file chooser portal. Without FUSE, use `./rus3b-x86_64.AppImage --appimage-extract-and-run`.

## Connect

1. Leave the endpoint blank for AWS or enter your provider's HTTPS endpoint. HTTP is allowed on localhost for development.
2. Enter the signing region and access keys. Fill in **Bucket** to open a bucket directly when your credentials cannot list all buckets. Use the bucket's region.
3. Choose **Connect** for a temporary session. To reuse the connection, first enable **Save profile** and give it a name.

Saved profiles keep the secret access key in the system credential store. The profile name, access key ID, region, endpoint and optional bucket go in `profiles.json`. If the credential store is unavailable, leave saving off.

| Platform | Secret storage | Configuration directory |
| --- | --- | --- |
| Windows | Credential Manager | `%APPDATA%\rus3b` |
| macOS | Keychain | `~/Library/Application Support/rus3b` |
| Linux | Secret Service | `$XDG_CONFIG_HOME/rus3b` or `~/.config/rus3b` |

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

## Build from source

Use Rust 1.90 and the native build tools for your platform. Run `cargo test --locked --release` and `cargo build --locked --release` from the repository root.

- On Windows, use the MSVC Rust toolchain and Visual Studio C++ Build Tools. The executable is `target/release/rus3b.exe`.
- On macOS, install the Xcode command line tools. Run `bash packaging/macos.sh` after building to package the native architecture as a DMG.

### Linux AppImage

From this repository on Linux x86-64, use either engine.

```sh
docker build --output type=local,dest=dist .
# or
podman build --output type=local,dest=dist .
```

The Dockerfile compiles locked dependencies, runs the unit tests and exports the AppImage. The packaging script verifies the upstream AppImage runtime with SHA-256. If the continuous release changes, verify the new runtime against the upstream release digest before updating the checksum.

## Releases

The [desktop release workflow](.github/workflows/release.yml) builds and tests all four targets. Run it manually to download build artifacts without publishing. To publish, push a version tag such as `v0.1.0` matching the version in `Cargo.toml`. The workflow creates the release or updates its assets after every target succeeds. Publishing a GitHub Release also triggers the workflow. For a manual rebuild, select the version tag and enable `publish_to_release`.

For signed and notarized macOS packages, configure all five repository secrets. Use `MAC_CSC_LINK` for the base64-encoded Developer ID Application certificate and private key in PKCS#12 format, `MAC_CSC_KEY_PASSWORD` for the certificate password, and `APPLE_ID`, `APPLE_APP_SPECIFIC_PASSWORD` and `APPLE_TEAM_ID` for notarization. With no secrets, the build uses ad hoc signing. Partial configuration fails the build.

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
