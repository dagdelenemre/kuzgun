; Kuzgun kurulum kancaları.
; Kurulum/güncelleme sonrası Windows'un simge önbelleğini yeniler: aksi halde masaüstü ve görev çubuğu kısayolları
; logo değişse bile eski simgeyi göstermeye devam eder.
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

!macro NSIS_HOOK_POSTINSTALL
  ExecWait '"$WINDIR\System32\ie4uinit.exe" -show'
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0x1000, p 0, p 0)'
!macroend
