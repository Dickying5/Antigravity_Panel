!macro NSIS_HOOK_POSTINSTALL
  WriteRegDWORD HKCU "Software\Antigravity_Panel" "InstallerLanguage" $LANGUAGE
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "AntigravityPanel"
  StrCmp $0 '$\"$INSTDIR\Antigravity_Panel.exe$\" --autostart' 0 +2
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "AntigravityPanel"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue HKCU "Software\Antigravity_Panel" "InstallerLanguage"
  DeleteRegKey /ifempty HKCU "Software\Antigravity_Panel"
!macroend
