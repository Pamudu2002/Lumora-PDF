; Additions to Tauri's NSIS installer (bundle > windows > nsis > installerHooks in tauri.conf.json).
;
; Tauri's installer always registers Lumora PDF for .pdf files. This asks whether to, and remembers
; the answer for updates and silent installs. Windows lets only the user choose which app opens PDFs
; by default: registering puts Lumora PDF on the list to choose from.

; Takes back what APP_UNASSOCIATE leaves behind when no other app was registered before: an empty
; entry, or one that points to the file type it has just removed.
!macro LumoraForgetPdfFiles
  ReadRegStr $R8 SHCTX "Software\Classes\.pdf" ""
  ${If} $R8 == ""
  ${OrIf} $R8 == "PDF document"
    DeleteRegValue SHCTX "Software\Classes\.pdf" ""
  ${EndIf}
  DeleteRegValue SHCTX "Software\Classes\.pdf" "PDF document_backup"
  DeleteRegKey /ifempty SHCTX "Software\Classes\.pdf"
  !insertmacro UPDATEFILEASSOC
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ReadRegStr $R7 SHCTX "${MANUPRODUCTKEY}" "OpenPdfFiles"
  ${If} $PassiveMode <> 1
  ${AndIf} $UpdateMode <> 1
  ${AndIfNot} ${Silent}
    StrCpy $R7 "yes"
    MessageBox MB_YESNO|MB_ICONQUESTION \
      "Add ${PRODUCTNAME} to the apps that can open PDF files?" \
      /SD IDYES IDYES +2
    StrCpy $R7 "no"
    WriteRegStr SHCTX "${MANUPRODUCTKEY}" "OpenPdfFiles" "$R7"
  ${EndIf}
  ${If} $R7 == "no"
    !insertmacro APP_UNASSOCIATE "pdf" "PDF document"
    !insertmacro LumoraForgetPdfFiles
  ${Else}
    !insertmacro UPDATEFILEASSOC
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro LumoraForgetPdfFiles
  ${If} $UpdateMode <> 1
    DeleteRegValue SHCTX "${MANUPRODUCTKEY}" "OpenPdfFiles"
  ${EndIf}
!macroend
