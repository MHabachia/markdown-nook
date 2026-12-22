; Dateien einer älteren Version dürfen sich nicht mit denen der neuen mischen.
!macro NSIS_HOOK_PREINSTALL
  RMDir /r "$INSTDIR\converter"
!macroend
