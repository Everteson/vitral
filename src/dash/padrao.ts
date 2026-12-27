// Links do dashboard: os de fábrica e o desenho de cada site conhecido.
import { siClaude, siCloudflare, siCrunchyroll, siDiscord, siFacebook, siFigma, siGithub, siGitlab, siGmail, siGoogle, siGooglecalendar, siGoogledrive, siInstagram, siNetflix, siNotion, siPinterest, siReddit, siSpotify, siSteam, siTelegram, siTiktok, siTrello, siTwitch, siWhatsapp, siX, siYoutube } from "simple-icons";
import type { Link } from "../config";

export const MAXIMO = 6;
export const linksPadrao: Link[] = [
  { nome: "GitHub", url: "https://github.com" },
  { nome: "YouTube", url: "https://www.youtube.com" },
  { nome: "WhatsApp", url: "https://web.whatsapp.com" },
  { nome: "Gmail", url: "https://mail.google.com" },
  { nome: "Instagram", url: "https://www.instagram.com" },
  { nome: "Reddit", url: "https://www.reddit.com" },
];

// Do mais específico para o mais geral: mail.google.com antes de google.com.
const marcas: [string, { path: string }][] = [
  ["mail.google.com", siGmail], ["drive.google.com", siGoogledrive], ["calendar.google.com", siGooglecalendar], ["google.com", siGoogle],
  ["github.com", siGithub], ["gitlab.com", siGitlab], ["youtube.com", siYoutube], ["whatsapp.com", siWhatsapp], ["instagram.com", siInstagram], ["reddit.com", siReddit],
  ["twitch.tv", siTwitch], ["discord.com", siDiscord], ["spotify.com", siSpotify], ["netflix.com", siNetflix], ["x.com", siX], ["twitter.com", siX], ["facebook.com", siFacebook],
  ["tiktok.com", siTiktok], ["trello.com", siTrello], ["notion.so", siNotion], ["figma.com", siFigma], ["steampowered.com", siSteam], ["cloudflare.com", siCloudflare],
  ["claude.ai", siClaude], ["telegram.org", siTelegram], ["pinterest.com", siPinterest], ["crunchyroll.com", siCrunchyroll],
];
export function desenhoDoSite(url: string): string | null {
  let site: string;
  try { site = new URL(url).hostname; } catch { return null; }
  return marcas.find(([d]) => site === d || site.endsWith(`.${d}`))?.[1].path ?? null;
}
/** "github.com" vira "https://github.com"; o que não é endereço volta nulo. */
export function arrumarUrl(t: string): string | null {
  const s = t.trim();
  if (!s || /\s/.test(s)) return null;
  try { const u = new URL(/^https?:\/\//i.test(s) ? s : `https://${s}`); return u.hostname.includes(".") || u.hostname === "localhost" ? u.href : null; } catch { return null; }
}
