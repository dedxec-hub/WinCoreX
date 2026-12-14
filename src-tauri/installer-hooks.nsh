!macro NSIS_HOOK_PREINSTALL
  ; XecDPI: stop and delete the WinDivert kernel driver so files under
  ; $INSTDIR\xecdi\ (WinDivert64.sys etc.) are never locked during upgrade.
  ; Service mode: stop only (leave delete to user/admin after install)
  ExecToLog 'sc stop WinDivert'
  ; If not running as a service, also delete the service so a clean start is forced
  nsExec::ExecToLogIfFlag SKIPSERVICE 'sc delete WinDivert'
  ; Kill any processes still holding the driver in memory
  ExecToLog 'taskkill /F /IM winws2.exe 2>nul'
  ExecToLog 'taskkill /F /IM goodbyedpi.exe 2>nul'
  ExecToLog 'taskkill /F /IM "WinCore X.exe" 2>nul'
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
