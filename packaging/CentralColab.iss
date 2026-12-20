; Instalador por usuário da Central Colab. Compile com gerar-instalador.ps1.
#ifndef Versao
  #error Informe /DVersao
#endif
#ifndef Origem
  #error Informe /DOrigem
#endif
#ifndef Saida
  #error Informe /DSaida
#endif

[Setup]
AppId={{6B0B4C1E-7C2F-4A52-9B43-2D0B6C0E5A71}
AppName=Central Colab
AppVersion={#Versao}
AppPublisher=playertwo1
AppPublisherURL=https://github.com/playertwo1/Colab-T3-Launcher
DefaultDirName={localappdata}\Programs\CentralColab
DefaultGroupName=Central Colab
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir={#Saida}
OutputBaseFilename=CentralColab-{#Versao}-x64
SetupIconFile=..\src\CentralColab.App\Assets\CentralColab.ico
UninstallDisplayIcon={app}\CentralColab.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "desktopicon"; Description: "Criar atalho na Área de Trabalho"; Flags: unchecked

; Remove só os arquivos do programa, para que voltar a uma versão anterior não misture versões.
; Ajustes e histórico ficam em %LOCALAPPDATA%\CentralColab e nunca são tocados.
[InstallDelete]
Type: filesandordirs; Name: "{app}\launcher"
Type: files; Name: "{app}\*.dll"

[Files]
Source: "{#Origem}\*"; DestDir: "{app}"; Excludes: "*.pdb"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\Central Colab"; Filename: "{app}\CentralColab.exe"
Name: "{autodesktop}\Central Colab"; Filename: "{app}\CentralColab.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\CentralColab.exe"; Description: "Abrir a Central Colab"; Flags: nowait postinstall skipifsilent
