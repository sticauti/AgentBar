# AgentBar for Windows · 0.7.4 preview

Download [AgentBar for Windows](downloads/AgentBar-Windows-x64-0.7.4.zip?raw=true), extract the ZIP and run AgentBar.exe on 64-bit Windows. The portable build is unsigned. Start at sign-in is off by default. Keep the executable in a stable location before enabling it.

## Your first stack

1. Click + and pick a window. Repeat for the next window. You can also drag a window by its title bar and release over the strip.
2. Click an icon to switch, or use Ctrl + Alt + Windows + 1 through 9 on the last active stack. Windows can reserve some combinations.
3. Drag the stack name to move it. Drag the outer top edge of the strip, either side, the bottom, or any corner to resize the whole stack. Drag farther inside the strip to move it. Native maximize must be restored before resizing. Drag icons to reorder or move between stacks.
4. Click the stack name or the gear to create, rename, swap or center stacks, change appearance, and configure sign-in. Right-click an icon to remove, close or lock that window.
5. The padlock controls privacy. Minus minimizes the stack. The cross turns it off and restores its windows. Right-click the tray icon to bring back a stack or quit.

## Switching and snapping

Click a stack name to select any of its windows. The Swap With section lists the other active stacks directly. Click a name there to exchange positions. Use Stacks to access windows in another group, or Settings for appearance, shortcuts and sign-in. Right-click an app icon for window actions.

Hold Shift and drag anywhere on the strip, including an app icon, to show the FancyZones overlay. Release the mouse in a zone, then release Shift. Without Shift, dragging an icon still reorders it. You can also use Windows shortcuts or the app title bar. Shift-drag reserves room for the full strip above the app within the zone. Keyboard snaps also reserve room for the strip. Native maximize uses a hover tab at the top center.

## Windows-key taskbar

In Settings, turn on **Show taskbar only with Windows key** to hide the primary taskbar until you tap the Windows key to open Start. Dismiss Start to hide it again. Stacks aligned to the bottom expand once when you enable this option. The taskbar then overlays them without resizing them.

This optional feature uses a keyboard hook to detect a standalone Windows-key tap. It neither logs nor blocks input. Turning the setting off or quitting AgentBar restores the previous auto-hide setting. Secondary taskbars are unaffected.

## Passwords

Open the gear menu, choose Settings, then Set or change password. Choose 8–128 characters. Letters, numbers, spaces and symbols are supported. Passwords are case-sensitive and preserve spaces. Choose a long, unique passphrase.

AgentBar generates a fresh salt and hashes the password with Argon2id. Windows DPAPI encrypts the verifier for the current Windows user. AgentBar never saves the actual password. Keep the same Windows profile. Old numeric PINs remain valid and their stored hashes are upgraded after successful verification. This protects the saved verifier only. It does not encrypt app windows or files or prevent software running as you from accessing them.

## Window privacy

Click the padlock to hide every window in the stack. Use Unlock stack or the padlock to authenticate. A window separately locked before locking the stack remains locked until you unlock it. Canceling the password dialog leaves the windows hidden. Unlock all requires authentication. Normal desktop windows hidden by AgentBar lose their standard taskbar buttons and Alt+Tab entries, so there is no live thumbnail to blur.

Pinned launcher icons can remain. AgentBar watches for managed windows being shown again and for new top-level windows from the same app while a stack is locked. New instances can briefly appear before Windows sends the event. Separate windows in unlocked stacks are deliberately left alone. Some apps use their own preview tabs, elevated windows or helper processes. If a window cannot be hidden, the bar warns that locking is incomplete.

This is a convenience lock within a running Windows session. It does not secure the account against someone who can terminate AgentBar, change its configuration, access the app elsewhere, or use system tools. The crash helper recovers hidden windows minimized after an unexpected exit. Lock Windows with Win+L when stepping away.

## Differences from Mac 4.0

This Rust build uses Win32 window events and native menus. Only the selected window follows the strip. Inactive windows are parked beyond the desktop and stay available through the taskbar. A second AgentBar process waits for the main process to exit and brings any stranded windows back onto a monitor. Normal exit restores original placements. Maximized apps and apps that resist off-screen placement can fall back to minimizing. Windows already minimized by another program can still animate once when restored. Explicit minimize still minimizes windows. There is no biometric fallback. The app stores a DPAPI-encrypted Argon2id verifier alongside unencrypted executable paths, window titles and display layouts locally in %LOCALAPPDATA%\AgentBar\stacks.json. Avoid sharing that file.

Window matching uses package identity or executable path and title, with a single-candidate fallback. Reopened apps are checked on activation. Store package version changes keep the same slot. Changing titles can cause a different window to attach. Relaunching an executable may open a new default window. Exact document and Explorer folder reopening, Mac-style settings and onboarding, and automatic detection of every relaunched app are incomplete. Elevated, exclusive full-screen, custom frame and minimum-size windows may resist positioning. Multiple physical monitors, session locking, password recovery and sign-in behavior have not been verified end to end.

## Build and verification

Use stable Rust for x86_64-pc-windows-msvc, Visual Studio C++ Build Tools and the Windows SDK. From this directory run `cargo test --locked` and `cargo build --release --locked`. Before distributing builds, remap local compiler paths. In PowerShell, set `$env:RUSTFLAGS = "--remap-path-prefix=$HOME=C:\build -C link-arg=/Brepro"` before building. The executable is in target/release.
