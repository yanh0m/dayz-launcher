// Steam 服务类型定义

// 通用错误类
export class SteamServiceError extends Error {
  constructor(message: string, public readonly code?: string) {
    super(message);
    this.name = 'SteamServiceError';
  }
}

// 安装信息接口
export interface InstallationInfo {
  steam: string;
  dayz: string | null;
  workshop: string | null;
  otherGames: GameInfo[];
  steamcmd: boolean;
}

// 游戏信息接口
export interface GameInfo {
  appid: string;
  name: string;
  installdir: string;
  size: string;
  path: string;
}

// 用户信息接口
export interface UserInfo {
  steamId: string;
  accountName: string;
  personaName: string;
  lastLogin: Date;
}

// 更新信息接口
export interface UpdateInfo {
  updateAvailable: boolean;
  updateSize: number;
}

// 游戏验证结果接口
export interface GameVerifyResult {
  success: boolean;
  output?: string;
  error?: string;
}

// Steam启动结果接口
export interface SteamLaunchResult {
  success: boolean;
  pid?: number;
  error?: string;
}
 
export interface SteamServer {
    success: boolean;
    server?: {
        name: string;
        ip: string;
        gamePort: number;
        queryPort: number;
        players: number;
        maxPlayers: number;
        status: 'online' | 'offline';
        version: string;
        map: string;
        game: string;
        appId: number;
        ping: number;
        botCount: number;
        passwordProtected: boolean;
        vacEnabled: boolean;
        steamid: number;
        gameType: string;
        //mods: { unknown: number; workshopId: number; title: string; }[]
    }; 
    error?: string;
}

export interface SteamApiOptions {
    apiKey?: string;
    timeout?: number;
    retryAttempts?: number;
}