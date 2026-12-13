# Installing Better ClickUp

Every release on the [Releases page](https://github.com/Popoch39/better_clickup/releases) comes
with a package per platform, and a `SHA256SUMS` file to check them against.

## Quick install

Linux and macOS, from a terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/Popoch39/better_clickup/main/install.sh | sh
```

Windows, from PowerShell:

```powershell
irm https://raw.githubusercontent.com/Popoch39/better_clickup/main/install.ps1 | iex
```

Both install the latest release (`BETTER_CLICKUP_VERSION=0.1.0` picks another) after checking it
against the `SHA256SUMS` of the release, and running them again updates the app. They install
what the sections below install by hand: on Linux the executable in `~/.local/bin` and a launcher
entry, on macOS the app in `/Applications`, on Windows the executable in
`%LOCALAPPDATA%\Programs\Better ClickUp` with a Start menu shortcut. Downloaded this way, the app
opens without the Gatekeeper or SmartScreen warning that a download from the browser brings.

To remove it: `~/.local/bin`'s copy with `install.sh --uninstall` from the package (Linux), the app
to the Bin (macOS), or on Windows:

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/Popoch39/better_clickup/main/install.ps1))) -Uninstall
```

## Packages

| Platform | Package |
| --- | --- |
| Linux, x86-64 | `better-clickup-<version>-x86_64-unknown-linux-gnu.tar.gz` |
| Linux, ARM64 | `better-clickup-<version>-aarch64-unknown-linux-gnu.tar.gz` |
| macOS 11 or later, Apple silicon and Intel | `better-clickup-<version>-macos-universal.dmg` |
| Windows 10 or later, x86-64 | `better-clickup-<version>-x86_64-pc-windows-msvc.zip` |

> Better ClickUp is an early preview. It is used and tested on Linux; the macOS and Windows
> packages are built the same way but have seen little use. Reports are welcome in the
> [issues](https://github.com/Popoch39/better_clickup/issues).

## Linux

Needs glibc 2.35 or later (Ubuntu 22.04, Debian 12, Fedora 36 and anything newer), a Wayland or X11
session and a Vulkan driver, plus these libraries, installed on most desktops already:

```sh
# Debian, Ubuntu
sudo apt install libvulkan1 libxkbcommon-x11-0 libwayland-client0 libfontconfig1
# Fedora
sudo dnf install vulkan-loader libxkbcommon-x11 libwayland-client fontconfig
# Arch
sudo pacman -S --needed vulkan-icd-loader libxkbcommon-x11 wayland fontconfig
```

Download and unpack the package for your machine (`uname -m` prints `x86_64` or `aarch64`),
then run its `install.sh`:

```sh
version=0.1.0   # the release to install
target=x86_64-unknown-linux-gnu
curl -fLO "https://github.com/Popoch39/better_clickup/releases/download/v$version/better-clickup-$version-$target.tar.gz"
tar -xzf "better-clickup-$version-$target.tar.gz"
"./better-clickup-$version-$target/install.sh"
```

`install.sh` copies the executable to `~/.local/bin/better-clickup` and adds Better ClickUp to the
application launcher. `PREFIX=/usr/local sudo ./install.sh` installs it for every user instead.
To update, install the new release the same way; to remove it, run `install.sh --uninstall`
(with the same `PREFIX`).

The credential is kept by the Secret Service (GNOME Keyring, KWallet…). Without one running, the
app still works but asks to sign in at every launch.

## macOS

1. Download the `.dmg`, open it and drag **Better ClickUp** to **Applications**.
2. The app is not signed with an Apple Developer ID yet, so macOS refuses to open it the first
   time ("Apple could not verify…"). Either open **System Settings → Privacy & Security** and
   choose **Open Anyway** under the message about Better ClickUp, or run once:

   ```sh
   xattr -dr com.apple.quarantine "/Applications/Better ClickUp.app"
   ```

The credential is kept in the Keychain. To update, replace the app in Applications with the one
of the new release; to remove it, move it to the Bin.

## Windows

1. Download the `.zip`, then right-click it → **Extract All…**, to a folder of your choice
   (such as `%LOCALAPPDATA%\Programs\Better ClickUp`).
2. Start **Better ClickUp.exe**. The executable is not signed yet, so SmartScreen may warn
   that it "protected your PC": choose **More info → Run anyway**.
3. To find it in the Start menu, right-click **Better ClickUp.exe** → **Pin to Start**.

The credential is kept in the Windows Credential Manager. To update, replace the executable with
the one of the new release; to remove it, delete the folder.

## Updating

The app updates itself: it checks for a newer release at launch and every few hours, downloads it
in the background and installs it over itself. A toast then offers to restart into it; otherwise
it runs from the next launch. *Preferences → Updates → Check for updates* checks at once.

When the app can't write where it is installed (`PREFIX=/usr/local sudo ./install.sh`, say), the
Preferences offer the page of the release instead: install it over the one you have, as written
above for your platform. The credential and the Preferences stay either way.

## Check a download

```sh
sha256sum --check --ignore-missing SHA256SUMS      # Linux
shasum -a 256 --check --ignore-missing SHA256SUMS  # macOS
```

On Windows, `Get-FileHash .\better-clickup-<version>-x86_64-pc-windows-msvc.zip` in PowerShell
prints the hash to compare with the line of `SHA256SUMS`.

## Sign in

The quickest way is a **Personal API Token**: in ClickUp, open *Settings → Apps*, copy your API
token (it starts with `pk_`), then choose *Use a Personal API Token* on the sign-in screen.
Signing in with ClickUp (OAuth) needs an OAuth App of your own, given through environment
variables: see [Sign in](../README.md#sign-in) in the README.

## Build from source

Every platform can also build the app itself: see [Getting started](../README.md#getting-started).
