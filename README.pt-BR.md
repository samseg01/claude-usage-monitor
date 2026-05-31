<div align="center">

# claude-usage-monitor

**Veja quanto da sua assinatura Claude (Pro/Max) você já usou — direto na bandeja do Windows.**

As mesmas porcentagens do `/usage` do Claude Code, num widget discreto que vive ao lado do relógio.

[English](README.md) · Português

![claude-usage-monitor](docs/screenshot.png)

[![Baixar para Windows](https://img.shields.io/badge/%E2%AC%87%20Baixar-Windows%20installer-2b2d31?style=for-the-badge)](https://github.com/samseg01/claude-usage-monitor/releases/latest)

</div>

---

## ✨ O que é

Um widget de bandeja, leve e nativo, que mostra em tempo quase-real:

- 🟢 **Sessão (5 h)** — quanto da janela de 5 horas você já consumiu
- 📅 **Semana (7 d)** — quanto do limite semanal já foi
- ⏱️ **Quando reseta** cada janela
- 🎯 Um **ícone na bandeja** com a % atual (verde → âmbar → vermelho conforme aperta)

Sem custo de tokens de inferência, sem servidor, sem telemetria. Tudo roda na sua máquina.

## 📥 Instalação

1. Baixe o instalador **`claude-usage-monitor_x.y.z_x64-setup.exe`** na página de
   **[Releases](https://github.com/samseg01/claude-usage-monitor/releases/latest)**.
2. Execute e siga o assistente — instala no seu usuário, **sem precisar de admin**.
   - No aviso do Windows (SmartScreen), clique em *Mais informações → Executar assim mesmo*
     (o instalador não é assinado).
   - Se faltar o **WebView2 Runtime**, o instalador baixa e instala sozinho.
3. Abra **claude-usage-monitor** pelo Menu Iniciar. Ele fica na **bandeja** (clique pra abrir o
   painel) e passa a iniciar junto com o Windows.

Para desinstalar: *Configurações → Aplicativos → claude-usage-monitor → Desinstalar*.

**Requisitos:** Windows 10/11.

> Se você usa o **Claude Code**, o app já mostra seu uso automaticamente. Se não, ele
> abre um botão **"Entrar com a Anthropic"** pra você logar uma vez.

## 🔌 Como funciona

O app lê a credencial (sem nunca guardá-la dentro dele) nesta ordem:

1. **Claude Code** — usa o login que o Claude Code já mantém na máquina.
2. **Token próprio** — guardado no cofre seguro do Windows (Credential Manager).
3. **Login OAuth** — se não houver nenhum, você autoriza pelo navegador uma vez.

Depois é só uma consulta leve e periódica ao endpoint de uso da assinatura.

## 🧩 Recursos

- Ícone de bandeja com a % desenhada
- Flyout no canto, *hide-on-blur* (some ao clicar fora) — fixe com `CLAUDE_USAGE_PIN=1`
- Instância única (abrir de novo só foca a janela existente)
- Inicia com o Windows (autostart)
- Resiliente a rate-limit (recua e mantém o último valor na tela)

## 🛠️ Para desenvolvedores (build e executar)

Workspace Rust: `core` (lib) + `cli` + `app` (Tauri + React). Buildado com o toolchain Rust
**GNU/MinGW** no Windows (o `app.exe` precisa do `WebView2Loader.dll` ao lado + do WebView2 Runtime).

```powershell
cd app
npm install
npm run tauri dev                       # roda em modo dev (abre a janela)
npm run tauri build -- --bundles nsis   # gera o instalador em target/release/bundle/nsis/
```

## ⚠️ Aviso

Projeto **não-oficial** e **não afiliado à Anthropic**. Usa um endpoint não documentado
(`/api/oauth/usage`) e reusa o `client_id` do Claude Code — pode parar de funcionar a
qualquer momento. Feito para uso pessoal (sua conta, seus dados). Use por sua conta e risco.

## 📄 Licença

MIT.
