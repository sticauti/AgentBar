# AgentBar

Group app windows into stacks and switch between them from one bar.

| Platform | Download | Requirements |
| --- | --- | --- |
| macOS | [AgentBar 4.0 for Mac](https://github.com/sticauti/AgentBar/releases/tag/v4.0) | Apple silicon, macOS 14 or newer |
| Windows | [AgentBar 0.7.4 for Windows](https://github.com/sticauti/AgentBar/raw/refs/heads/main/windows/downloads/AgentBar-Windows-x64-0.7.4.zip) | 64-bit Windows, x64 |

## Windows

Extract the ZIP, run **AgentBar.exe**, then click **+** to add your first window. The app is a portable, unsigned preview. PowerToys is optional for FancyZones support.

[Windows guide and Rust source](windows/) · [Windows setup prompt](windows/SETUP.md)

Windows ZIP SHA-256

`8c4de1af468a362b91ceb9072707c61b0c0937ca65b85a5bf6d4ca78707db55d`

## Mac

### Assisted setup

> Read "Prompt for AI.md" on this page and set AgentBar up for me.

### Manual setup

You need a Mac with Apple silicon (M1 or newer) and macOS 14 or newer.

1. Download `AgentBar-4.0.dmg` from [Releases](https://github.com/sticauti/AgentBar/releases/tag/v4.0), open it, and drag **AgentBar** onto **Applications**.
2. Open it and choose the apps for your first stack.
3. Choose whether it opens at login, and set a PIN if you want one. The PIN is a privacy screen: it hides windows from people at your Mac. It doesn't encrypt anything.
4. When macOS asks, open **System Settings > Privacy & Security > Accessibility** and switch AgentBar on. It needs this to move other apps' windows.

**Remove it:** AgentBar's Settings > **Remove AgentBar…**

**Good to know:** this is an early version. It hasn't had an independent security review yet, and it has only been tested on macOS 27.
