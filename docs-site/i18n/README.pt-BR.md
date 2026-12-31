<p align="center">
  <img src="../static/img/zzclawterm.svg" alt="" width="88" height="88">
</p>

<h1 align="center">ZzClawTerm</h1>

<p align="center">Terminal nativo e gerenciador de conexões remotas para Windows, macOS e Linux</p>

<p align="center">
  <a href="https://jackfahdin.github.io/en/projects/zzclawterm/">Página do projeto</a> ·
  <a href="https://github.com/jackfahdin/ZzClawTerm/releases/latest"><strong>Baixar versão estável</strong></a> ·
  <a href="./en/docusaurus-plugin-content-docs/current/intro.md">Manual (inglês)</a> ·
  <a href="./en/docusaurus-plugin-content-docs/current/getting-started/upgrade.md">Atualização e recuperação</a> ·
  <a href="https://github.com/jackfahdin/ZzClawTerm/issues">Relatar um problema</a>
</p>

<p align="center">
  <a href="../../README.md">简体中文</a> · <a href="./README.en.md">English</a> · <a href="./README.zh-TW.md">繁體中文</a> · <a href="./README.ja.md">日本語</a> · <a href="./README.ko.md">한국어</a> · <a href="./README.fr.md">Français</a> · <strong>Português (Brasil)</strong> · <a href="./README.ru.md">Русский</a>
</p>

O ZzClawTerm é um aplicativo desenvolvido em Rust com GPUI. Abra um terminal local e uma sessão SSH lado a lado para editar arquivos remotos, acompanhar processos e gerenciar contêineres Docker. Você também pode acessar uma área de trabalho remota ou conectar um dispositivo pela porta serial.

## Instalação

Na [versão estável mais recente](https://github.com/jackfahdin/ZzClawTerm/releases/latest), escolha o pacote para o seu sistema e processador.

<table>
  <thead>
    <tr><th>Sistema</th><th>Arquivo</th><th>Indicação</th></tr>
  </thead>
  <tbody>
    <tr><td rowspan="3" align="center"><strong>Windows</strong></td><td align="center"><code>-setup.exe</code></td><td>Instalação padrão</td></tr>
    <tr><td align="center"><code>_portable.zip</code></td><td>Versão portátil, sem instalação</td></tr>
    <tr><td align="center"><code>.msi</code></td><td>Instalação para todos os usuários (somente na versão estável)</td></tr>
    <tr><td rowspan="2" align="center"><strong>macOS</strong></td><td align="center"><code>_arm64.dmg</code></td><td>Apple Silicon (série M)</td></tr>
    <tr><td align="center"><code>_x64.dmg</code></td><td>Processador Intel</td></tr>
    <tr><td rowspan="3" align="center"><strong>Linux</strong><br><sub>glibc 2.35+</sub></td><td align="center"><code>.deb</code></td><td>Ubuntu 22.04+, Debian 12+</td></tr>
    <tr><td align="center"><code>.rpm</code></td><td>Fedora, openSUSE</td></tr>
    <tr><td align="center"><code>.AppImage</code></td><td>Execução direta após conceder permissão de execução</td></tr>
    <tr><td rowspan="2" align="center"><strong>Linux</strong><br><sub>glibc 2.31</sub></td><td align="center"><code>_glibc231.deb</code></td><td>Versão compatível com Ubuntu 20.04 e sistemas semelhantes</td></tr>
    <tr><td align="center"><code>_glibc231.tar.gz</code></td><td>Versão portátil de compatibilidade</td></tr>
  </tbody>
</table>

- **Arquitetura**: no Windows e no Linux, escolha `x64` para processadores Intel ou AMD de 64 bits e `arm64` para ARM de 64 bits.
- **Windows**: execute `-setup.exe` para instalar. Na versão portátil, extraia `_portable.zip` e execute `ZzClawTerm.exe`. Os dados ficam em `data/`.
- **macOS**: abra o `.dmg` e arraste o ZzClawTerm para a pasta Aplicativos.
- **Linux com glibc 2.31**: escolha um arquivo com `glibc231` no nome. Na versão portátil, execute `./start-zzclawterm.sh` após a extração. As configurações ficam em uma pasta separada.

> **Da versão 0.2.x para a 0.3.x**: faça uma cópia das configurações e chaves, feche o aplicativo e instale a nova versão manualmente. Na versão portátil do Windows, mantenha a pasta `data/` e substitua todos os arquivos do programa.

## Primeiros passos

- Crie uma conexão SSH com o endereço do servidor, a porta, o usuário e o método de autenticação. Para se conectar sem salvar os dados, use **SSH temporário**.
- Abra o navegador de arquivos SFTP ao lado do terminal. Você pode editar arquivos no seu editor local e enviar as alterações ao servidor ao salvar.
- Use Mosh, Eternal Terminal ou Telnet, configure servidores intermediários e túneis SSH e automatize tarefas com macros e ZzClawScript.
- Transfira arquivos por uma conexão SFTP independente ou por FTP/FTPS. Compare vários hosts no painel de monitoramento. O navegador integrado usa o componente Browser no Windows e nas versões padrão do Linux e o WKWebView no macOS.
- O assistente de IA pode explicar a saída do terminal e sugerir comandos. Defina uma senha para o arquivo de backup criptografado `.zz`. A senha mestra permite sincronizar os dados selecionados via WebDAV, armazenamento compatível com S3 ou GitHub Gist.

## Componentes e X11

Instale ou atualize RDP Builtin, VNC, SPICE e Android em **Plug-ins**. Para instalar sem conexão, importe o ZIP assinado da [página de componentes](https://github.com/jackfahdinfork/zzclawterm-plugins/releases) sem descompactá-lo. O Windows também oferece a opção de usar o RDP nativo. Com o Android MTP, você transfere arquivos sem ativar a depuração USB.

Ative o encaminhamento X11 na conexão SSH e escolha o servidor local em **Configurações → X11**: ZzXsrv no Windows x64, XQuartz no macOS ou Xorg ou Xwayland no Linux.

## Compilação

Instale o Git, o rustup e as [dependências do sistema](./en/docusaurus-plugin-content-docs/current/development/setup.md). Depois, execute:

```bash
git clone https://github.com/jackfahdin/ZzClawTerm.git
cd ZzClawTerm
cargo build --release --locked -p zzclawterm-app --bin zzclawterm
```

O ZzClawTerm é baseado no [NyaTerm](https://github.com/nyakang/nyaterm) e distribuído sob a [licença Apache 2.0](../../LICENSE).
