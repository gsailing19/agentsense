import type { ResolvedLocale } from "../contexts/LocaleContext";

export type ByokProviderKey =
  | "xai"
  | "gemini"
  | "deepseek"
  | "openai"
  | "anthropic"
  | "ollama"
  | "custom";

export interface ProviderPreset {
  id: Exclude<ByokProviderKey, "custom">;
  name: string;
  nameEn: string;
  shortLabel: string;
  shortLabelEn: string;
  defaultModel: string;
  defaultEndpoint: string;
  protocolHint: string;
  protocolHintEn: string;
  needKey: boolean;
}

export const PROVIDER_PRESETS: readonly ProviderPreset[] = [
  {
    id: "xai",
    name: "xAI Grok",
    nameEn: "xAI Grok",
    shortLabel: "Grok 4.1 Fast",
    shortLabelEn: "Grok 4.1 Fast",
    defaultModel: "grok-4-1-fast",
    defaultEndpoint: "https://api.x.ai/v1",
    protocolHint: "OpenAI 兼容协议",
    protocolHintEn: "OpenAI-compatible API",
    needKey: true,
  },
  {
    id: "gemini",
    name: "Google Gemini",
    nameEn: "Google Gemini",
    shortLabel: "Gemini 2.5 Flash",
    shortLabelEn: "Gemini 2.5 Flash",
    defaultModel: "gemini-2.5-flash",
    defaultEndpoint: "https://generativelanguage.googleapis.com/v1beta/openai",
    protocolHint: "OpenAI 兼容协议",
    protocolHintEn: "OpenAI-compatible API",
    needKey: true,
  },
  {
    id: "deepseek",
    name: "DeepSeek",
    nameEn: "DeepSeek",
    shortLabel: "DeepSeek Chat",
    shortLabelEn: "DeepSeek Chat",
    defaultModel: "deepseek-chat",
    defaultEndpoint: "https://api.deepseek.com/v1",
    protocolHint: "OpenAI 兼容协议",
    protocolHintEn: "OpenAI-compatible API",
    needKey: true,
  },
  {
    id: "openai",
    name: "OpenAI",
    nameEn: "OpenAI",
    shortLabel: "GPT-4.1 Mini",
    shortLabelEn: "GPT-4.1 Mini",
    defaultModel: "gpt-4.1-mini",
    defaultEndpoint: "https://api.openai.com/v1",
    protocolHint: "OpenAI 兼容协议",
    protocolHintEn: "OpenAI-compatible API",
    needKey: true,
  },
  {
    id: "anthropic",
    name: "Anthropic",
    nameEn: "Anthropic",
    shortLabel: "Claude Sonnet 4",
    shortLabelEn: "Claude Sonnet 4",
    defaultModel: "claude-sonnet-4-20250514",
    defaultEndpoint: "https://api.anthropic.com/v1",
    protocolHint: "Anthropic Messages API",
    protocolHintEn: "Anthropic Messages API",
    needKey: true,
  },
  {
    id: "ollama",
    name: "本地 Ollama",
    nameEn: "Local Ollama",
    shortLabel: "本地离线模型",
    shortLabelEn: "Local offline model",
    defaultModel: "qwen2.5:14b",
    defaultEndpoint: "http://localhost:11434/v1",
    protocolHint: "完全离线 · 零外发",
    protocolHintEn: "100% offline · local only",
    needKey: false,
  },
] as const;

export function getProviderPreset(provider: string): ProviderPreset {
  return (
    PROVIDER_PRESETS.find((p) => p.id === provider) ?? PROVIDER_PRESETS[0]
  );
}

export function getProviderName(preset: ProviderPreset, locale: ResolvedLocale): string {
  return locale === "zh" ? preset.name : preset.nameEn;
}

export function getProviderShortLabel(preset: ProviderPreset, locale: ResolvedLocale): string {
  return locale === "zh" ? preset.shortLabel : preset.shortLabelEn;
}

export function getProviderProtocolHint(preset: ProviderPreset, locale: ResolvedLocale): string {
  return locale === "zh" ? preset.protocolHint : preset.protocolHintEn;
}
