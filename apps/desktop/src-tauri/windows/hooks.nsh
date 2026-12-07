; OTX.GNG installer hooks (Tauri 2 NSIS `installerHooks`).
; The installer is per-machine and elevated, so it can register the Core service.
;
; Uninstall policy (Step 1, D-v3-30): tweaks and session changes are always undone; repairs and
; startup choices are kept unless the user says otherwise; a silent uninstall (/S) keeps them and
; keeps the user's data. Every OTX.GNG firewall rule and QoS policy is removed even if the journal
; was lost (`otx-core cleanup`). OTX.GNG creates no scheduled tasks of its own.
;
; UNVERIFIED until the MANUAL_CHECKS installer run: the exact command line Tauri passes to the old
; uninstaller during an upgrade. We look for "/UPDATE" and, if present, only stop the service
; instead of reverting the user's changes; the CI installer job checks that data survives.

!macro NSIS_HOOK_PREINSTALL
  ; Upgrade: stop the running Core so otx-core.exe can be replaced. Settings, profiles, the
  ; journal and sessions live outside $INSTDIR (%ProgramData% and %LOCALAPPDATA%), so they stay.
  ${If} ${FileExists} "$INSTDIR\otx-core.exe"
    nsExec::ExecToLog '"$INSTDIR\otx-core.exe" stop'
    Pop $0
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Re-register so the service always points at this install's exe, then start it.
  nsExec::ExecToLog '"$INSTDIR\otx-core.exe" uninstall'
  Pop $0
  nsExec::ExecToLog '"$INSTDIR\otx-core.exe" install'
  Pop $0
  ${If} $0 != 0
    MessageBox MB_ICONEXCLAMATION|MB_OK "The OTX.GNG Core service could not be installed (exit code $0).$\r$\nOTX.GNG will still open and show your hardware, but it cannot change Windows settings.$\r$\nReinstalling usually fixes this." /SD IDOK
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ClearErrors
  ${GetOptions} $CMDLINE "/UPDATE" $1
  ${IfNot} ${Errors}
    ; Update: keep the user's changes and data, just stop the Core.
    nsExec::ExecToLog '"$INSTDIR\otx-core.exe" stop'
    Pop $0
  ${Else}
    ; Real uninstall. Stop the service first (its stop handler saves its in-memory journal).
    nsExec::ExecToLog '"$INSTDIR\otx-core.exe" stop'
    Pop $0
    ; Repairs and startup choices are kept by default; ask (default No) when there are any.
    StrCpy $2 ""
    nsExec::ExecToStack '"$INSTDIR\otx-core.exe" kept'
    Pop $0
    Pop $1
    ${If} $0 == 0
    ${AndIf} $1 != ""
      MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Uninstalling undoes every OTX.GNG tweak.$\r$\n$\r$\nThese repairs and choices are kept, because they are Windows defaults or your own decisions:$\r$\n$1$\r$\nUndo these too?" /SD IDNO IDNO otx_keep_repairs
        StrCpy $2 " --include-kept"
      otx_keep_repairs:
    ${EndIf}
    nsExec::ExecToLog '"$INSTDIR\otx-core.exe" revert-all$2'
    Pop $0
    ${If} $0 != 0
      MessageBox MB_ICONEXCLAMATION|MB_OK "Some OTX.GNG changes could not be undone (exit code $0). The log in %ProgramData%\OTX.GNG\logs lists them; you can reinstall OTX.GNG and use Revert everything." /SD IDOK
    ${EndIf}
    ; Firewall rules and QoS policies OTX.GNG made, journaled or not.
    nsExec::ExecToLog '"$INSTDIR\otx-core.exe" cleanup'
    Pop $0
    nsExec::ExecToLog '"$INSTDIR\otx-core.exe" uninstall'
    Pop $0
    ; Sessions, settings, logs and the journal: kept by default (and in a silent uninstall).
    MessageBox MB_YESNO|MB_ICONQUESTION "Keep your OTX.GNG game sessions, settings and logs on this PC?$\r$\n$\r$\nYes keeps them for a later reinstall. No deletes them now." /SD IDYES IDYES otx_keep_data
      ReadEnvStr $3 "LOCALAPPDATA"
      ${If} $3 != ""
        RMDir /r "$3\OTX.GNG"
      ${EndIf}
      ReadEnvStr $3 "ProgramData"
      ${If} $3 != ""
        RMDir /r "$3\OTX.GNG"
      ${EndIf}
    otx_keep_data:
  ${EndIf}
!macroend
