; Uninstall with "delete the application data" ticked: remove the sign-ins in
; Windows Credential Manager too. Updates and a plain uninstall keep them, like
; the data folders. Names are "{key}.${BUNDLEID}"; keys as in src/lib.rs,
; src/spotify/api.rs and the chunks of src/secrets.rs.

!macro NAKIL_DELETE_CREDENTIAL KEY
  ; 1 = CRED_TYPE_GENERIC; $0 is 0 when there is no such entry.
  System::Call 'advapi32::CredDeleteW(w "${KEY}.${BUNDLEID}", i 1, i 0) i .r0'
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    Push $0
    Push $1
    !insertmacro NAKIL_DELETE_CREDENTIAL "ytm.auth"
    !insertmacro NAKIL_DELETE_CREDENTIAL "ytm.auth.n"
    !insertmacro NAKIL_DELETE_CREDENTIAL "ytm.source"
    !insertmacro NAKIL_DELETE_CREDENTIAL "spotify.client_id"
    !insertmacro NAKIL_DELETE_CREDENTIAL "spotify.token"
    ; The YouTube Music session is stored in numbered chunks.
    ${For} $1 0 999
      !insertmacro NAKIL_DELETE_CREDENTIAL "ytm.auth.$1"
      ${If} $0 = 0
        ${ExitFor}
      ${EndIf}
    ${Next}
    Pop $1
    Pop $0
  ${EndIf}
!macroend
