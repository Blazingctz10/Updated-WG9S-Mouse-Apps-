!macro NSIS_HOOK_PREINSTALL
  nsExec::ExecToLog 'taskkill /F /IM wg9s-desktop.exe /T'
  nsExec::ExecToLog 'taskkill /F /IM FK9S-Fantech.exe /T'
!macroend
