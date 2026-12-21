; Added to the installer Tauri makes (see "installerHooks" in tauri.conf.json).
; The helper keeps running after Atelier's window closes, and Windows doesn't
; let anyone replace or delete a running program, so it's asked to stop first.

!macro ATELIER_STOP_HELPER
  ${If} ${FileExists} "$INSTDIR\atelier-helper.exe"
    ExecWait '"$INSTDIR\atelier-helper.exe" --stop'
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro ATELIER_STOP_HELPER
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro ATELIER_STOP_HELPER
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; An update keeps the user's choice.
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Atelier"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "Atelier"
  ${EndIf}
!macroend
