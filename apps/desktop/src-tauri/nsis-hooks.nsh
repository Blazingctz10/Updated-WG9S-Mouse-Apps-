!define MUI_CUSTOMFUNCTION_GUIINIT FK9S_GuiInit

Function FK9S_GuiInit
  ; Force-close any running tray/background instance before uninstall/upgrade
  nsExec::ExecToLog 'taskkill /F /IM wg9s-desktop.exe /T'
  nsExec::ExecToLog 'taskkill /F /IM FK9S-Fantech.exe /T'

  ; Migrate previous install path when Publisher changed from "fk9s" to "Gemini&ZLRFT"
  ReadRegStr $0 HKCU "Software\Gemini&ZLRFT\FK9S Fantech" ""
  StrCmp $0 "" 0 +4
    ReadRegStr $1 HKCU "Software\fk9s\FK9S Fantech" ""
    StrCmp $1 "" +2 0
      WriteRegStr HKCU "Software\Gemini&ZLRFT\FK9S Fantech" "" "$1"
FunctionEnd

!macro NSIS_HOOK_PREINSTALL
  nsExec::ExecToLog 'taskkill /F /IM wg9s-desktop.exe /T'
  nsExec::ExecToLog 'taskkill /F /IM FK9S-Fantech.exe /T'
!macroend
