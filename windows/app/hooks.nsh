; If the bar was closed by force, the Windows taskbar comes back before files change.
!macro NSIS_HOOK_PREINSTALL
  IfFileExists "$INSTDIR\kavra.exe" 0 +2
  ExecWait '"$INSTDIR\kavra.exe" --restore'
!macroend
!macro NSIS_HOOK_PREUNINSTALL
  ExecWait '"$INSTDIR\kavra.exe" --restore'
  ; Takes the line out of Claude Code's settings. After an update Kavra puts it back.
  ExecWait '"$INSTDIR\kavra.exe" --leave'
!macroend
!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Kavra"
!macroend
