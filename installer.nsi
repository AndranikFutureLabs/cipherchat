; CipherChat NSIS installer
Name "CipherChat"
OutFile "CipherChat-Setup.exe"
InstallDir "$PROGRAMFILES64\CipherChat"
InstallDirRegKey HKLM "Software\CipherChat" "InstallDir"
Icon "icon.ico"
RequestExecutionLevel admin
Page directory
Page instfiles

Section "CipherChat"
  SetOutPath $INSTDIR
  File "cipherchat-desktop.exe"
  ; Software OpenGL (Mesa llvmpipe) — для машин без GPU/RDP
  File "opengl32.dll"
  File "libgallium_wgl.dll"
  File "dxil.dll"
  WriteRegStr HKLM "Software\CipherChat" "InstallDir" $INSTDIR
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\CipherChat" "DisplayName" "CipherChat"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\CipherChat" "UninstallString" "$INSTDIR\uninstall.exe"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\CipherChat" "DisplayVersion" "0.2.0"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\CipherChat" "DisplayIcon" "$INSTDIR\cipherchat-desktop.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateDirectory "$SMPROGRAMS\CipherChat"
  CreateShortCut "$SMPROGRAMS\CipherChat\CipherChat.lnk" "$INSTDIR\cipherchat-desktop.exe" "" "$INSTDIR\cipherchat-desktop.exe" 0
  CreateShortCut "$DESKTOP\CipherChat.lnk" "$INSTDIR\cipherchat-desktop.exe" "" "$INSTDIR\cipherchat-desktop.exe" 0
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\cipherchat-desktop.exe"
  Delete "$INSTDIR\uninstall.exe"
  Delete "$INSTDIR\opengl32.dll"
  Delete "$INSTDIR\libgallium_wgl.dll"
  Delete "$INSTDIR\dxil.dll"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\CipherChat\CipherChat.lnk"
  RMDir "$SMPROGRAMS\CipherChat"
  Delete "$DESKTOP\CipherChat.lnk"
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\CipherChat"
  DeleteRegKey HKLM "Software\CipherChat"
SectionEnd
