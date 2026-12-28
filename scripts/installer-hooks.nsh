; Match src/shell.rs. A portable copy may have taken over individual verbs.
!macro FastZipRemoveVerb Key Action
  ReadRegStr $0 HKCU "${Key}" "FastZipOwner"
  ReadRegStr $1 HKCU "${Key}\command" ""
  ${If} $0 == "${BUNDLEID}"
  ${AndIf} $1 == '"$INSTDIR\${MAINBINARYNAME}.exe" --${Action} "%1"'
    DeleteRegKey HKCU "${Key}"
  ${EndIf}
!macroend

!macro FastZipRemoveArchiveVerbs Ext
  !insertmacro FastZipRemoveVerb "Software\Classes\SystemFileAssociations\${Ext}\shell\FastZip.open" open
  !insertmacro FastZipRemoveVerb "Software\Classes\SystemFileAssociations\${Ext}\shell\FastZip.extract" extract
!macroend

!macro FastZipRemoveMenu Target
  ReadRegStr $0 HKCU "Software\Classes\${Target}\shell\FastZip" "FastZipOwner"
  ReadRegStr $1 HKCU "Software\Classes\${Target}\shell\FastZip" "FastZipExe"
  ${If} $0 == "${BUNDLEID}"
  ${AndIf} $1 == "$INSTDIR\${MAINBINARYNAME}.exe"
    DeleteRegKey HKCU "Software\Classes\${Target}\shell\FastZip"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    Push $0
    Push $1
    !insertmacro FastZipRemoveMenu "*"
    !insertmacro FastZipRemoveMenu "Directory"
    !insertmacro FastZipRemoveArchiveVerbs ".zip"
    !insertmacro FastZipRemoveArchiveVerbs ".7z"
    !insertmacro FastZipRemoveArchiveVerbs ".tgz"
    !insertmacro FastZipRemoveArchiveVerbs ".gz"
    !insertmacro FastZipRemoveVerb "Software\Classes\*\shell\FastZip.zip" zip
    !insertmacro FastZipRemoveVerb "Software\Classes\Directory\shell\FastZip.zip" zip

    ReadRegStr $0 HKCU "Software\Classes\FastZip.Archive" "FastZipOwner"
    ReadRegStr $1 HKCU "Software\Classes\FastZip.Archive\shell\open\command" ""
    ${If} $0 == "${BUNDLEID}"
    ${AndIf} $1 == '"$INSTDIR\${MAINBINARYNAME}.exe" --open "%1"'
      DeleteRegKey HKCU "Software\Classes\FastZip.Archive"
      ReadRegStr $0 HKCU "Software\FastZip\Capabilities" "FastZipOwner"
      ${If} $0 == "${BUNDLEID}"
        ReadRegStr $1 HKCU "Software\RegisteredApplications" "FastZip"
        ${If} $1 == "Software\FastZip\Capabilities"
          DeleteRegValue HKCU "Software\RegisteredApplications" "FastZip"
        ${EndIf}
        DeleteRegKey HKCU "Software\FastZip\Capabilities"
        DeleteRegKey /ifempty HKCU "Software\FastZip"
      ${EndIf}
    ${EndIf}
    Pop $1
    Pop $0
  ${EndIf}
!macroend
