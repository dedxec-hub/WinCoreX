!macro NSIS_HOOK_PREINSTALL
  ; Kill any running WinCore X process so app binaries are never locked
  ; during install or upgrade.
  nsExec::ExecToLog 'taskkill /F /IM WinCoreX.exe /T'
  Pop $0
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; WinCore X: let the user keep application settings and operation history.
  ; The prompt is bilingual because the installer may run in either language.
  ; Remove the per-user autostart entry so no orphaned startup item remains.
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "WinCore X"
  IfSilent winCoreXSilentUninstall
  MessageBox MB_YESNO|MB_ICONQUESTION "WinCore X ayarlarınızı ve işlem geçmişinizi korumak ister misiniz?$\r$\nKeep your settings and operation history?$\r$\n$\r$\nEvet / Yes: Veriler korunur - data is kept.$\r$\nHayır / No: Veriler kalıcı olarak silinir - data is deleted permanently." IDYES winCoreXKeepData
  RMDir /r "$APPDATA\com.wincorex.app"
  Goto winCoreXSilentUninstall
winCoreXKeepData:
  DetailPrint "WinCore X user data preserved."
winCoreXSilentUninstall:
!macroend
