Unicode true
!include MUI2.nsh
!include FileFunc.nsh
Name "Vox I/O"
OutFile "..\dist\VoxIO-Setup.exe"
; Who made this and what it is, in the properties of the file. Virus scanners distrust an installer that says nothing.
!define VER "0.28.1"
VIProductVersion "${VER}.0"
VIFileVersion "${VER}.0"
VIAddVersionKey "ProductName" "Vox I/O"
VIAddVersionKey "CompanyName" "Artech I/O Studio"
VIAddVersionKey "FileDescription" "Vox I/O Setup"
VIAddVersionKey "LegalCopyright" "(C) Sajjad Taghizade, Artech I/O. See LICENSE"
VIAddVersionKey "FileVersion" "${VER}"
VIAddVersionKey "ProductVersion" "${VER}"
InstallDir "$LOCALAPPDATA\Programs\VoxIO"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define MUI_ICON "..\src-tauri\icons\icon.ico"
BrandingText "Sponsored by Artech I/O Studio  -  artechio.com"
!define MUI_FINISHPAGE_RUN "$INSTDIR\VoxIO.exe"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!define MUI_UNCONFIRMPAGE_TEXT_TOP "Your settings, chats and identities stay in $APPDATA\com.artechio.voxio for the next time. If you do not want them any more, or give this computer away, delete that folder too."
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!define UN "Software\Microsoft\Windows\CurrentVersion\Uninstall\VoxIO"
!define LINK "Software\Classes\voxio"
!define WV "Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
!define OLD "$LOCALAPPDATA\Programs\Hamseda"
Section
  ; Started by the app itself: wait until it has closed, then open the new one at the end.
  StrCpy $2 0
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  IfErrors ready
  StrCpy $2 1
  StrCpy $3 0
  wait:
    IfFileExists "$INSTDIR\VoxIO.exe" 0 ready
    ClearErrors
    Delete "$INSTDIR\VoxIO.exe"
    IfErrors 0 ready
    IntOp $3 $3 + 1
    Sleep 250
    IntCmp $3 80 0 wait 0
  ; Still in use after 20 seconds. Leave the old version as it is.
  Quit
  ready:
  ; It may sit next to the clock without a window.
  again:
    ClearErrors
    IfFileExists "$INSTDIR\VoxIO.exe" 0 free
    Delete "$INSTDIR\VoxIO.exe"
    IfErrors 0 free
    MessageBox MB_RETRYCANCEL "Vox I/O is still running. Quit it from its icon next to the clock, then press Retry." /SD IDCANCEL IDRETRY again
    Quit
  free:
  ; Up to 0.7 the app was called Hamseda. Its uninstaller leaves the settings, which the app picks up itself.
  ; $4 is 1 when the shortcuts are left alone: after an update they still point to the right place, and one the user removed stays away.
  StrCpy $4 $2
  IfFileExists "${OLD}\uninstall.exe" 0 +3
  ExecWait '"${OLD}\uninstall.exe" /S _?=${OLD}'
  StrCpy $4 0
  Delete "${OLD}\uninstall.exe"
  RMDir "${OLD}"
  SetOutPath $INSTDIR
  File ..\dist\VoxIO.exe
  File /nonfatal ..\dist\WebView2Loader.dll
  File ..\LICENSES.txt
  File ..\LICENSE
  WriteUninstaller "$INSTDIR\uninstall.exe"
  StrCmp $4 1 linked
  CreateShortcut "$SMPROGRAMS\Vox IO.lnk" "$INSTDIR\VoxIO.exe"
  CreateShortcut "$DESKTOP\Vox IO.lnk" "$INSTDIR\VoxIO.exe"
  linked:
  ; Invite links: voxio://join?...
  WriteRegStr HKCU "${LINK}" "" "URL:Vox I/O invitation"
  WriteRegStr HKCU "${LINK}" "URL Protocol" ""
  WriteRegStr HKCU "${LINK}\DefaultIcon" "" "$INSTDIR\VoxIO.exe,0"
  WriteRegStr HKCU "${LINK}\shell\open\command" "" '"$INSTDIR\VoxIO.exe" "%1"'
  WriteRegStr HKCU "${UN}" DisplayName "Vox I/O"
  WriteRegStr HKCU "${UN}" Publisher "Artech I/O Studio"
  WriteRegStr HKCU "${UN}" DisplayIcon "$INSTDIR\VoxIO.exe"
  WriteRegStr HKCU "${UN}" DisplayVersion "${VER}"
  WriteRegStr HKCU "${UN}" UninstallString '"$INSTDIR\uninstall.exe"'
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\${WV}" pv
  StrCmp $0 "" 0 done
  ReadRegStr $0 HKCU "Software\${WV}" pv
  StrCmp $0 "" 0 done
  MessageBox MB_OK "Vox I/O needs Microsoft WebView2. Its download page will open now."
  ExecShell open "https://go.microsoft.com/fwlink/p/?LinkId=2124703"
  done:
  StrCmp $2 1 0 +2
  Exec '"$INSTDIR\VoxIO.exe"'
SectionEnd
Section Uninstall
  again:
    ClearErrors
    IfFileExists "$INSTDIR\VoxIO.exe" 0 free
    Delete "$INSTDIR\VoxIO.exe"
    IfErrors 0 free
    MessageBox MB_RETRYCANCEL "Vox I/O is still running. Quit it from its icon next to the clock, then press Retry." /SD IDCANCEL IDRETRY again
    Quit
  free:
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\LICENSES.txt"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Vox IO.lnk"
  Delete "$DESKTOP\Vox IO.lnk"
  DeleteRegKey HKCU "${UN}"
  DeleteRegKey HKCU "${LINK}"
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\ArtechIO.VoxIO"
SectionEnd
