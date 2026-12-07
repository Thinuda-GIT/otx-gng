; OTX.GNG installer hooks (Tauri 2 NSIS `installerHooks`).
; The installer is per-machine and elevated, so it can register the Core service.
;
; Uninstall policy (Step 1, D-v3-30): tweaks and session changes are always undone; repairs and
; startup choices are kept unless the user says otherwise; a silent uninstall (/S) keeps them and
; keeps the user's data. Every OTX.GNG firewall rule and QoS policy is removed even if the journal
; was lost (`otx-core cleanup`). OTX.GNG creates no scheduled tasks of its own.
;
; Upgrades (D-v3-31, checked against Tauri 2's NSIS template):
; - Tauri's updater runs the new installer with /UPDATE, which never runs the old uninstaller.
; - A silent install over an old version (/S, winget) overwrites files and never runs it either.
; - An interactive upgrade runs the old uninstaller *in place* (`uninstall.exe _?=<install dir>`),
;   so $EXEDIR is the install folder. A normal uninstall copies itself to %TEMP% first. In place
;   means "an installer is replacing us": only stop the Core, keep every change and all data.
;
; Order: Tauri checks that the app is closed *after* PREUNINSTALL, and a cancelled "close the app"
; prompt aborts there. So PREUNINSTALL only stops the Core (its files must be free) and keeps a copy
; of otx-core.exe; the reverting happens in POSTUNINSTALL, once the uninstall is really going ahead.

Var OtxCore ; copy of otx-core.exe for POSTUNINSTALL ("" = upgrade or nothing to do)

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
  StrCpy $OtxCore ""
  ; Stop the service either way: its stop handler saves its in-memory journal, and its exe must
  ; not be locked when the files are removed. If the uninstall is cancelled after this, Windows
  ; starts the Core again at the next sign-in (automatic start), or use Restart in the app.
  ${If} ${FileExists} "$INSTDIR\otx-core.exe"
    nsExec::ExecToLog '"$INSTDIR\otx-core.exe" stop'
    Pop $0
    ${If} $UpdateMode <> 1
    ${AndIf} $EXEDIR != $INSTDIR
      ; A real uninstall: keep a copy to run after the app check and file removal.
      InitPluginsDir
      CopyFiles /SILENT "$INSTDIR\otx-core.exe" "$PLUGINSDIR"
      ${If} ${FileExists} "$PLUGINSDIR\otx-core.exe"
        StrCpy $OtxCore "$PLUGINSDIR\otx-core.exe"
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $OtxCore != ""
    ; Repairs and startup choices are kept by default; ask (default No) when there are any.
    StrCpy $2 ""
    nsExec::ExecToStack '"$OtxCore" kept'
    Pop $0
    Pop $1
    ${If} $0 == 0
    ${AndIf} $1 != ""
      MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Uninstalling undoes every OTX.GNG tweak.$\r$\n$\r$\nThese repairs and choices are kept, because they are Windows defaults or your own decisions:$\r$\n$1$\r$\nUndo these too?" /SD IDNO IDNO otx_keep_repairs
        StrCpy $2 " --include-kept"
      otx_keep_repairs:
    ${EndIf}
    nsExec::ExecToLog '"$OtxCore" revert-all$2'
    Pop $0
    ${If} $0 != 0
      MessageBox MB_ICONEXCLAMATION|MB_OK "Some OTX.GNG changes could not be undone (exit code $0). The log in %ProgramData%\OTX.GNG\logs lists them; you can reinstall OTX.GNG and use Revert everything." /SD IDOK
    ${EndIf}
    ; Firewall rules and QoS policies OTX.GNG made, journaled or not; then the service itself.
    nsExec::ExecToLog '"$OtxCore" cleanup'
    Pop $0
    nsExec::ExecToLog '"$OtxCore" uninstall'
    Pop $0
    ; Sessions, settings, logs and the journal follow Tauri's own "Delete the application data"
    ; checkbox (unticked by default and in a silent uninstall), so there is one data question.
    ${If} $DeleteAppDataCheckboxState = 1
      SetShellVarContext current
      ${If} $LOCALAPPDATA != ""
        RMDir /r "$LOCALAPPDATA\OTX.GNG"
      ${EndIf}
      ReadEnvStr $3 "ProgramData"
      ${If} $3 != ""
        RMDir /r "$3\OTX.GNG"
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend
