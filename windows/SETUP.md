# Set up AgentBar on Windows

Help the user set up the Windows x64 preview. Explain the steps in plain language.

1. Confirm that the computer runs x64 Windows. If AgentBar is already running, let the user unlock it and quit from the tray. Never ask for their password or force it to close.
2. Download the Windows ZIP from the [AgentBar repository](https://github.com/sticauti/AgentBar). Check its SHA-256 with PowerShell using `Get-FileHash` and compare it with the value in the repository README.
3. Extract AgentBar.exe to a stable folder the user chooses. This preview is unsigned. Keep Windows security settings enabled and run it as a regular user.
4. Click **+** to add an open window. Add a second window and switch between the two using the strip.
5. Leave start at sign-in and privacy settings to the user. They should enter any password privately. A stack lock is a convenience feature. Use **Win + L** to secure the entire Windows session.
