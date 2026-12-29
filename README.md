<p align="center">
  <img src="Design/Navloom-icon.svg" width="128" alt="Navloom icon" />
</p>

<h1 align="center">Navloom</h1>

<p align="center">
  <a href="https://github.com/Aervorn/MacOS_Navloom/releases/latest"><img src="https://img.shields.io/github/v/release/Aervorn/MacOS_Navloom?label=version&color=A78BFA" alt="Latest version" /></a>
  <img src="https://img.shields.io/badge/macOS-14.6%2B-1C1B33?logo=apple&logoColor=white" alt="macOS 14.6+" />
  <img src="https://img.shields.io/badge/Apple%20Silicon%20%26%20Intel-universal-60A5FA" alt="Universal app" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-2DD4BF" alt="MIT License" /></a>
</p>

<p align="center">
  🇬🇧 English · <a href="README.fr.md">🇫🇷 Français</a>
</p>

---

Navloom is a small toolbox to keep your browser bookmarks and tabs in shape on macOS.

It brings back missing favicons, finds duplicates and dead links, copies bookmarks from one browser to another with their icons, and gathers the open tabs of all your browsers in one place to move them around. Everything happens on your Mac, in a single window, with a backup before every change.

Navloom works with Chromium-based browsers (Chrome, Edge, Brave, Vivaldi, Opera…) and is available in English and French.

> [!NOTE]
> **Built with AI assistance.** Navloom is my first macOS app. It started in Swift and SwiftUI, which I didn't know, and is now built with Tauri, Rust and React. I wrote it together with Claude, Anthropic's AI assistant: I came up with the ideas, made the design and product decisions, tested every feature on my own browsers and reviewed the changes, while a large part of the code was written with Claude's help. I'd rather be upfront about it.

## 📸 Screenshots

<p align="center">
  <img src="docs/screenshots/home.png" width="800" alt="Navloom home screen" />
</p>

| Icons | Duplicates | Dead links |
|:---:|:---:|:---:|
| <img src="docs/screenshots/faviconsync.png" width="260" alt="Icons" /> | <img src="docs/screenshots/twins.png" width="260" alt="Duplicates" /> | <img src="docs/screenshots/ghosts.png" width="260" alt="Dead links" /> |
| **Echo** | **Ferry** | **Backups** |
| <img src="docs/screenshots/echo.png" width="260" alt="Echo" /> | <img src="docs/screenshots/ferry.png" width="260" alt="Ferry" /> | <img src="docs/screenshots/backups.png" width="260" alt="Backups" /> |

## ✨ Features

Choose a browser profile in the sidebar: the first five views all work on its bookmarks.

### 📚 All bookmarks and To fix

Browse and search the bookmarks of the profile, with their folders and icons. Selecting one shows its location and what's wrong with it. **To fix** gathers the bookmarks without an icon, the duplicates and the dead links.

To delete, you **mark** bookmarks from any view (**Mark for deletion**), review the list, then delete them all in one go. Navloom always keeps at least one copy of each address.

### ⭐ Missing icons

After switching browsers, importing bookmarks or a browser glitch, many bookmarks end up without an icon. Navloom fetches them from the websites (`favicon.ico`, then the icons declared in the page) and writes them into the browser's icon database.

- The search changes nothing; you review the results (**found**, **no icon**, **failures**, with the reason) before writing.
- A text report can be exported.
- **Limitations:** the browser must be fully closed (Cmd + Q) to write. Sites that require you to be signed in, or only declare their icon through JavaScript, stay without an icon. Bookmarks pointing to devices on your local network require the *Local Network* permission.

### 🟦 Duplicates

Bookmarks that point to **exactly** the same URL are grouped together. **Keep one of each** marks all the other copies for deletion.

- **Limitations:** URLs that differ only slightly (`http`/`https`, `www`, trailing `/`) are *not* considered duplicates.

### 👻 Dead links

Navloom asks each page whether it still responds and sorts the problems into **Dead** (404/410, domain that no longer exists), **To check** (timeout, server error, invalid certificate…) and **Redirected** (to another site or to the home page). Open a page from its details to check it, then mark it for deletion. A text report can be exported.

- **Limitations:** some sites answer “not found” to visitors who aren't signed in even though the page exists for you: always check before deleting. Without an Internet connection, or if it drops along the way, Navloom says so and gives no results.

**Deleting or writing** requires the browser to be closed. To delete bookmarks, its **bookmark sync** must also be off, otherwise the browser would bring them back.

### 📡 Echo — copy bookmarks between browsers

Browsers import each other's bookmarks, but often lose or damage their icons. Echo replicates the bookmarks of a **source** browser into a **target** browser, with their icons, without downloading them again.

- **Add missing** mode: the target keeps all its bookmarks; only the ones it's missing are added, in the same folders.
- **Full copy** mode: the target becomes identical to the source (folders, order, names); target bookmarks that aren't in the source are deleted.
- Comparison options: URL missing anywhere in the target or only in the same folder, and URL variants to treat as identical (`http`/`https`, `www`, parameters `?…`).
- **Limitations:** one source and one target at a time. The comparison can run with the browsers open; to write, the target must be closed and its bookmark sync turned off. Non-web bookmarks (`vivaldi://`, `opera://`…) aren't copied.

### ⛴️ Ferry — open tabs

Ferry gathers the open tabs of all your running browsers in a single list, grouped by browser, window, profile and workspace (Opera and Vivaldi), with search and a text export.

- Check tabs, workspaces or whole windows to reopen them in another browser, in the same number of windows or in a single one.
- Optionally, the original tabs are closed afterwards, **only** once their copy has been found in the target.
- Private windows are hidden by default and can be reopened in private browsing.
- **Limitations:** workspaces can't be recreated in the target: each one arrives in its own window. Opera refuses to close tabs that belong to a workspace other than the one shown: they are copied but stay open. The first time, macOS asks you to allow Navloom to control each browser.

### 💾 Backups

Every write is preceded by a backup of the browser file it modifies (the `Bookmarks` file and/or the `Favicons` database). The **Backups** screen lists them and restores any of them (the current state is itself backed up first).

- Default location: `~/Library/Application Support/Navloom/Backups` (can be changed in Settings).
- Old backups can be cleaned up, automatically if you want (by default the last 10 “before write” and 5 “before restore” are kept, per profile and per tool). Extra backups go to the Trash, they aren't deleted permanently.

## 🧩 Compatibility

**macOS 14.6 (Sonoma) or later**, on Apple Silicon and Intel Macs.

| Browser | Icons | Duplicates | Dead links | Echo | Ferry |
|---|:---:|:---:|:---:|:---:|:---:|
| Google Chrome · Beta · Canary | ✅ | ✅ ¹ | ✅ ¹ | ✅ | ✅ |
| Microsoft Edge · Beta · Dev · Canary | ✅ | ✅ | ✅ | ✅ | ✅ |
| Brave · Beta · Nightly | ✅ | ✅ | ✅ | ✅ | ✅ |
| Vivaldi · Snapshot | ✅ | ✅ | ✅ | ✅ | ✅ ² |
| Opera · Developer · GX · Air | ✅ | ✅ | ✅ | ✅ | ✅ ² ³ |
| Chromium | ✅ ⁴ | ✅ ⁴ | ✅ ⁴ | ✅ ⁴ | ✅ |
| Arc | ❌ | ❌ | ❌ | ❌ | ❌ |
| Safari | ❌ | ❌ | ❌ | ❌ | ❌ |
| Firefox (and Zen, LibreWolf…) | ❌ | ❌ | ❌ | ❌ | ❌ |

1. Bookmarks saved **in your Google Account** are shown (marked as account bookmarks) but can't be deleted from Navloom: Chrome would restore them from its servers. Delete them in Chrome itself.
2. Workspaces are read and shown.
3. Tabs from a workspace other than the one shown can be copied but not closed (Opera refuses).
4. Chromium only appears once it has at least one bookmark (before that, it has no bookmarks file).

**Not compatible:** Arc (it doesn't store its bookmarks in the same format, and doesn't reload icons set from outside), Safari and Firefox-based browsers (different bookmark formats).

## 🔐 Required permissions

| Permission | Why | When |
|---|---|---|
| **Full Disk Access** | On recent macOS versions, Chrome, Edge and Brave (stable versions) protect their data folder. Without this access, they don't appear in Navloom. Other browsers don't need it. | At first launch, if one of these browsers is installed. Navloom explains how to grant it. |
| **Automation** (control of each browser) | Ferry reads the open tabs and opens new ones through AppleScript. | The first time Ferry reads or opens tabs in a given browser. |
| **Local Network** | The icon search and the dead link check need it to reach bookmarks pointing to devices on your network (router, NAS…). | When such a bookmark is checked. |

To grant Full Disk Access: **System Settings › Privacy & Security › Full Disk Access**, add Navloom with the **+** button, turn it on, then relaunch Navloom.

## 🔒 Privacy

Navloom collects nothing and sends nothing about you. There is no account, no analytics and no tracking. The only network requests are those of the icon search and the dead link check, sent directly to the websites of your own bookmarks to fetch their icons or check that they respond (GitHub is also contacted during that check, to tell whether your connection works), and the update check (each time Navloom opens, then every 24 hours), which only downloads the details of the latest version from GitHub (it can be turned off in **Settings**). Navloom only reads your bookmarks, your icons and a few browser settings (profile names, sync status).

## 📥 Installation

1. Download `Navloom-x.y.z.dmg` from the [latest release](https://github.com/Aervorn/MacOS_Navloom/releases/latest).
2. Open it and drag **Navloom** onto the **Applications** folder.
3. Launch Navloom from your Applications folder.

> [!WARNING]
> **Navloom isn't notarized by Apple.** It's signed with the author's own certificate, not with a paid Apple Developer account, so macOS blocks it the first time it's opened. This is expected; you only need to allow it once:
>
> 1. Open Navloom: macOS says it can't verify it. Click **Done**.
> 2. Open **System Settings › Privacy & Security** and scroll down to the **Security** section.
> 3. Next to the message about Navloom, click **Open Anyway**, then confirm with your password.
>
> On macOS 14 (Sonoma) you can instead Control-click the app and choose **Open**.
>
> If you prefer the Terminal: `xattr -dr com.apple.quarantine /Applications/Navloom.app`
>
> You can check that the download is genuine by comparing its SHA-256 checksum (`shasum -a 256 Navloom-x.y.z.dmg`) with the one given in the release notes.

## 🔄 Updating

Navloom checks for a new version each time it opens, then every 24 hours. No window opens by itself: the **Updates** row at the bottom of the sidebar shows a dot and the new version number. Click it to read what's new, then **Install and restart**.

To check yourself, click that row, use the Navloom menu › **Check for Updates…**, or **Check now** in Settings › Updates, where you can also turn off the automatic check.

Navloom never restarts while it is writing to a browser, or while bookmarks are marked for deletion: in that case, the row becomes **Restart Navloom**, and nothing is downloaded again.

> [!NOTE]
> Nothing is installed without your consent. Updates are signed, and Navloom refuses any file that wasn't signed by the author.

Coming from 0.2.0? Accept the update offered by the app. Coming from 0.1.x? Download the new DMG from the [releases page](https://github.com/Aervorn/MacOS_Navloom/releases) and replace the app in your Applications folder.

Your permissions and backups are kept from one version to the next.

## 📝 Changelog

### 0.3.2
- **Dead links**: without an Internet connection, or if it drops during the check, Navloom tells you instead of sorting every link as “Dead”.
- A device on your network that can't be found (`nas.local`, for example) is now sorted as “To check”, no longer as “Dead”.
- **Updates**: the sidebar shows the download progress, and Settings the date of the last check.
- Navloom doesn't restart during a write, or while bookmarks are still marked for deletion: it tells you, then **Restart Navloom** finishes the update without downloading anything again.
- The **Backups** screen uses the current names: Missing icons, Duplicates and Dead links.
- **Full Disk Access** is no longer requested for a browser that isn't installed.
- Limitation: this version is still installed with the old update window. The new one will be used from the next version on.

### 0.3.1
- The “basket” is gone: you now **mark** bookmarks for deletion, then delete them in one go.
- New update window, the same as in my other apps: offered version, installed version and what's new. The result of a check appears as a brief message.
- Error messages are translated and clearer. In Ferry, a window that doesn't open is no longer reported as a reading problem.
- **Keep one of each** takes into account the copies you already marked, and a link that responds again is no longer marked for deletion.
- Local network: devices with a short name (`http://nas:5000`) or an IPv6 address are recognized, for icons and for links.
- **Stop** interrupts a check right away, even between the two passes.
- “Bookmark sync is on” opens the explanation directly, Esc always closes windows, and several small display glitches are fixed.

### 0.3.0
- Navloom has been rebuilt with Tauri, Rust and React, with a new interface, light or dark.
- The bookmark tools are now views of a single library: **All bookmarks**, **To fix**, **No icon**, **Duplicates** and **Dead links**, with details for each bookmark.
- Deletions from any view are collected in a basket and done in one go.
- The browser profile is chosen once, in the sidebar, with browser icons in the lists.
- **After updating, check your Settings:** they start from the defaults again. If you used your own backup folder, choose it again.

### 0.2.0
- Automatic updates with [Sparkle](https://sparkle-project.org): Navloom checks for a new version once a day and offers to install it (**Navloom › Check for Updates…**, options in **Settings › Updates**).
- **⌘,** now opens the Settings.

### 0.1.1
- New signing certificate and bundle identifier. **After updating, grant Full Disk Access and Automation again** (System Settings › Privacy & Security; remove the old Navloom entry first if it's still listed). Settings are reset; backups are kept.

### 0.1.0
- First public version: FaviconSync, Twins, Ghosts, Echo and Ferry, backups and restore, English and French.

## 🛠️ Building from source

Requirements: macOS 14.6 or later, the Xcode command line tools, [Rust](https://rustup.rs), [Node.js](https://nodejs.org) and [pnpm](https://pnpm.io).

```bash
git clone https://github.com/Aervorn/MacOS_Navloom.git
cd MacOS_Navloom
pnpm install
pnpm tauri dev      # run the app
pnpm tauri build    # build it
cargo test --workspace
```

The engine lives in `crates/navloom-core` (no interface code), the app in `src-tauri` and the interface in `src`.

`scripts/make-dmg.sh` builds the published releases. It needs the author's signing certificate and update keys, so it only works on the author's Mac.

## 🤝 Contributing & issues

Bug reports, ideas and pull requests are welcome!

- **Found a bug?** [Open an issue](https://github.com/Aervorn/MacOS_Navloom/issues/new) with your macOS version, the browser concerned, what you did and what happened. An exported report or a screenshot helps a lot.
- **An idea or a browser to support?** Open an issue to discuss it first.
- **A pull request?** Keep it focused on one change, make sure the tests pass (`cargo test --workspace`), and add any new text to both `src/locales/en.json` and `fr.json`.

## ⚠️ Disclaimer

Navloom modifies your browsers' files. It always creates a backup before writing, and it was built and tested with care, but it's provided **“as is”, without any warranty**. The author can't be held responsible for any data loss or other damage. Use it at your own risk, and keep your own backups of what matters to you.

Navloom isn't affiliated with Google, Microsoft, Brave, Vivaldi, Opera or any other browser vendor. Their names are used only to describe compatibility.

## 📄 License

Navloom is released under the [MIT License](LICENSE).
