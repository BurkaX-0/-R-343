VIAddVersionKey "CompanyName" "BurkaX-0"
!macro NSIS_HOOK_POSTINSTALL
  ; 0.9.1 ayarları başka bir yayıncı adı altındaydı
  DeleteRegKey HKCU "Software\burkax\GR-343"
  DeleteRegKey /ifempty HKCU "Software\burkax"
!macroend
