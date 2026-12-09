; Kuzgun kurulum kancaları.
; Kaldırırken Kuzgun'un "tarayıcı" kaydını (Ayarlar → Varsayılan uygulamalar) temizler.
; Güncelleme sırasında da kaldırıcı çalıştığı için ($UpdateMode = 1) o durumda dokunulmaz,
; yoksa her güncellemede varsayılan tarayıcı ayarı kaybolurdu.

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\RegisteredApplications" "Kuzgun"
    DeleteRegKey HKCU "Software\Clients\StartMenuInternet\Kuzgun"
    DeleteRegKey HKCU "Software\Classes\KuzgunURL"
    DeleteRegKey HKCU "Software\Classes\KuzgunHTML"
  ${EndIf}
!macroend
