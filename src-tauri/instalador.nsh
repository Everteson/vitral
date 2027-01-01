; O que o instalador do Vitral tem a mais que o padrão do Tauri: a tela "Opções" e fechar o app com calma.
; Este arquivo entra logo depois do MUI2 e antes das páginas.
!include nsDialogs.nsh
!include LogicLib.nsh

!define PARTIDA "Software\Microsoft\Windows\CurrentVersion\Run"
!define APROVADOS "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
Var Junto       ; 1 liga com o Windows, 0 não, vazio é deixar como está
Var JuntoCaixa
Var JaTinha
Var Riva        ; 1 pede ao RivaTuner para ignorar o Vitral. Vazio é não perguntar
Var RivaCaixa

; O modelo não tem lugar para página nossa no meio, então ela entra junto da página que copia os arquivos.
!macroundef MUI_PAGE_INSTFILES
!macro MUI_PAGE_INSTFILES
  Page custom PaginaOpcoes PaginaOpcoesSair
  !verbose push
  !verbose ${MUI_VERBOSE}
  !insertmacro MUI_PAGE_INIT
  !insertmacro MUI_PAGEDECLARATION_INSTFILES
  !verbose pop

  Function PaginaOpcoes
    ${If} $PassiveMode = 1
    ${OrIf} $UpdateMode = 1
      Abort
    ${EndIf}
    ; Instalando por cima, a caixa mostra a escolha de antes.
    ${If} $Junto == ""
      StrCpy $Junto 1
      ReadRegStr $0 HKCU "${UNINSTKEY}" "DisplayVersion"
      ReadRegStr $1 HKCU "${PARTIDA}" "${PRODUCTNAME}"
      ${If} $0 != ""
      ${AndIf} $1 == ""
        StrCpy $Junto 0
      ${EndIf}
    ${EndIf}
    !insertmacro MUI_HEADER_TEXT "Opções" "Dá para mudar depois nas configurações do Vitral."
    nsDialogs::Create 1018
    Pop $0
    ${If} $0 == error
      Abort
    ${EndIf}
    ${NSD_CreateCheckbox} 0 12u 100% 12u "&Iniciar com o Windows"
    Pop $JuntoCaixa
    ${If} $Junto = 1
      ${NSD_Check} $JuntoCaixa
    ${EndIf}
    ${NSD_CreateLabel} 12u 27u 95% 20u "O Vitral abre sozinho quando você entra no PC."
    Pop $0
    ; Só para quem tem o RivaTuner e ainda não escolheu: ele escreveria os números dele em cima do papel de parede em vídeo.
    StrCpy $RivaCaixa ""
    ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Unwinder\RTSS" "InstallDir"
    ${If} $0 != ""
    ${AndIf} ${FileExists} "$0\Profiles\*.*"
    ${AndIfNot} ${FileExists} "$0\Profiles\vitral.exe.cfg"
      ${NSD_CreateCheckbox} 0 58u 100% 12u "Pedir ao &RivaTuner para ignorar o Vitral"
      Pop $RivaCaixa
      ${If} $Riva != "0"
        ${NSD_Check} $RivaCaixa
      ${EndIf}
      ${NSD_CreateLabel} 12u 73u 95% 30u "Sem isso, ele escreve os números dele em cima do papel de parede em vídeo. A pasta do RivaTuner é de administrador, então o Windows vai pedir a sua aprovação."
      Pop $0
    ${EndIf}
    nsDialogs::Show
  FunctionEnd
  Function PaginaOpcoesSair
    ${NSD_GetState} $JuntoCaixa $0
    ${If} $0 = ${BST_CHECKED}
      StrCpy $Junto 1
    ${Else}
      StrCpy $Junto 0
    ${EndIf}
    ${If} $RivaCaixa != ""
      ${NSD_GetState} $RivaCaixa $0
      ${If} $0 = ${BST_CHECKED}
        StrCpy $Riva 1
      ${Else}
        StrCpy $Riva 0
      ${EndIf}
    ${EndIf}
  FunctionEnd
!macroend

; Encerrado à força, o Vitral deixaria a barra de tarefas escondida e os avisos do Windows calados.
!macro FecharComCalma
  ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    DetailPrint "Fechando o Vitral..."
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --sair'
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  ReadRegStr $JaTinha HKCU "${UNINSTKEY}" "DisplayVersion"
  !insertmacro FecharComCalma
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Instalação sem telas: liga na primeira vez e respeita a escolha nas outras.
  ${If} $Junto == ""
  ${AndIf} $JaTinha == ""
    StrCpy $Junto 1
  ${EndIf}
  ${If} $Junto == "1"
    WriteRegStr HKCU "${PARTIDA}" "${PRODUCTNAME}" '"$INSTDIR\${MAINBINARYNAME}.exe" --inicio'
    DeleteRegValue HKCU "${APROVADOS}" "${PRODUCTNAME}"
  ${ElseIf} $Junto == "0"
    DeleteRegValue HKCU "${PARTIDA}" "${PRODUCTNAME}"
  ${EndIf}
  ${If} $Riva == "1"
    DetailPrint "Pedindo ao RivaTuner para ignorar o Vitral..."
    ExecShellWait "runas" "$INSTDIR\${MAINBINARYNAME}.exe" "--riva-ignorar"
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro FecharComCalma
  ${If} $UpdateMode <> 1
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --sem-tarefa'
  ${EndIf}
  ; O serviço do Pulso mora em Program Files: tirar pede a aprovação do Windows. Numa atualização ele fica.
  ${If} $UpdateMode <> 1
    ReadRegStr $0 HKLM "SYSTEM\CurrentControlSet\Services\VitralPulso" "ImagePath"
    ${If} $0 != ""
      DetailPrint "Tirando o serviço do Pulso..."
      ExecShellWait "runas" "$INSTDIR\${MAINBINARYNAME}.exe" "--pulso-servico tirar"
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "${APROVADOS}" "${PRODUCTNAME}"
  ${EndIf}
!macroend
