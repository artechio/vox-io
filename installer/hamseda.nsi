Unicode true
!include MUI2.nsh
Name "Hamseda"
OutFile "..\dist\Hamseda-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Hamseda"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define MUI_ICON "..\src-tauri\icons\icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\Hamseda.exe"
!insertmacro MUI_PAGE_LICENSE "..\LICENSE.txt"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!define UN "Software\Microsoft\Windows\CurrentVersion\Uninstall\Hamseda"
!define WV "Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
Section
  SetOutPath $INSTDIR
  File ..\dist\Hamseda.exe
  File /nonfatal ..\dist\WebView2Loader.dll
  File ..\LICENSES.txt
  File ..\LICENSE.txt
  WriteUninstaller "$INSTDIR\uninstall.exe"
  ; versions up to 0.7.0 had Persian shortcut names
  Delete "$SMPROGRAMS\هم‌صدا.lnk"
  Delete "$DESKTOP\هم‌صدا.lnk"
  CreateShortcut "$SMPROGRAMS\Hamseda.lnk" "$INSTDIR\Hamseda.exe"
  CreateShortcut "$DESKTOP\Hamseda.lnk" "$INSTDIR\Hamseda.exe"
  WriteRegStr HKCU "${UN}" DisplayName "Hamseda"
  WriteRegStr HKCU "${UN}" DisplayIcon "$INSTDIR\Hamseda.exe"
  WriteRegStr HKCU "${UN}" DisplayVersion "0.7.1"
  WriteRegStr HKCU "${UN}" UninstallString '"$INSTDIR\uninstall.exe"'
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\${WV}" pv
  StrCmp $0 "" 0 done
  ReadRegStr $0 HKCU "Software\${WV}" pv
  StrCmp $0 "" 0 done
  MessageBox MB_OK "Hamseda needs Microsoft WebView2. Its download page will open now."
  ExecShell open "https://go.microsoft.com/fwlink/p/?LinkId=2124703"
  done:
SectionEnd
Section Uninstall
  Delete "$INSTDIR\Hamseda.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\LICENSES.txt"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Hamseda.lnk"
  Delete "$DESKTOP\Hamseda.lnk"
  DeleteRegKey HKCU "${UN}"
SectionEnd
