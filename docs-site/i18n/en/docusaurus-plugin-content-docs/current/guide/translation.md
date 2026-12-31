# Translate terminal text

The translation menu uses online translation services independently of the [AI assistant](./ai-assistant.md) and its model settings. The selected text is sent to the service you choose. Remove secrets and personal information from logs first.

## Translate for the first time

1. Choose a target language in **Settings → Translation**. Google and Microsoft need no API key. For DeepL, Baidu, Alibaba and Youdao, enter the required credentials for the service first.
2. Select a short message in the terminal. Hold `Ctrl` (`Cmd` on macOS) and right-click to open the menu even if a regular right-click pastes.
3. Choose **Translate** and a service. The dialog shows the source, translation and detected language when available. Use **Copy translation** for the entire result.

**In development:** You can also select and copy part of either the source or translated text.

## Troubleshooting

- **Missing service:** Check that all required credentials are filled in and the settings have been applied.
- **Request failed:** Test the connection in translation settings. If just one service fails, check its availability, credentials, target languages and quota. If several fail, check the local network and proxy.
- **Unexpected output:** Verify the target language. A single word or line of code can be hard to detect; try selecting the surrounding text too.
