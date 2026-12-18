export const SERVER_CONFIG = {
  // Personaliza estos valores para tu servidor
  serverName: "Bolitasafio Launcher",
  serverTagline: "Survival Modded • Fabric 1.21.1",
  serverIp: "seriedificil.mcsh.gg",
  serverPort: 25565,
  minecraftVersion: "1.21.1",
  fabricLoaderVersion: "0.20.1",

  // URL del manifiesto de mods en GitHub Releases (usa scripts/generate-manifest.py)
  modsManifestUrl:
    "https://github.com/Santz-2009/dedsafio-mods/releases/latest/download/mods-manifest.json",

  // Client ID de tu app en Azure (para inicio de sesión con Microsoft)
  // Déjalo vacío si aún no lo configuras (solo funcionará modo Offline hasta configurarlo)
  microsoftClientId: "",

  // Opcional: ID de aplicación de Discord para Rich Presence
  discordClientId: "",

  // Enlaces de comunidad
  discordInviteUrl: "https://discord.gg/tu-servidor",
  websiteUrl: "https://seriedificil.mcsh.gg",

  // Novedades mostradas en la pantalla principal
  news: [
    {
      id: "1",
      tag: "ACTUALIZACIÓN",
      title: "Temporada Nueva - Fabric 1.21.1",
      date: "Hoy",
      summary:
        "Todos los mods se sincronizan automáticamente al presionar Jugar. No necesitas instalar nada manualmente."
    },
    {
      id: "2",
      tag: "AVISO",
      title: "Soporte Microsoft y No-Premium",
      date: "Info",
      summary:
        "Inicia sesión con tu cuenta oficial de Microsoft o usa tu nickname en modo Offline."
    }
  ]
};
