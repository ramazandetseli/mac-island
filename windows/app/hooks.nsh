; If the bar was closed by force, the Windows taskbar comes back before files change.
!macro NSIS_HOOK_PREINSTALL
  IfFileExists "$INSTDIR\kavra.exe" 0 +2
  ExecWait '"$INSTDIR\kavra.exe" --restore'
!macroend
!macro NSIS_HOOK_PREUNINSTALL
  ExecWait '"$INSTDIR\kavra.exe" --restore'
!macroend
!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Kavra"
!macroend
