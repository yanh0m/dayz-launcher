// 模组相关类型
export interface Mod {
  id: string;
  name: string;
  version: string;
  path: string;
  enabled: boolean;
  source: 'workshop' | 'local';
  size?: number;
  author?: string;
  description?: string;
  lastUpdated: string;
  workshopUrl?: string;
  dependencies?: string[];
}

// 游戏启动选项
export interface LaunchOptions {
  server?: {
    ip: string;
    port: number;
    password?: string;
  };
  mods?: string[];
  params?: string[];
  windowed?: boolean;
  skipIntro?: boolean;
  noPause?: boolean;
  resolution?: string;
  cpuCount?: number;
  maxMem?: number;
  // 直接连接参数
  connect?: string;
  port?: number;
  password?: string;
  name?: string;
}

// 游戏状态
export interface GameStatus {
  running: boolean;
  processId?: number;
  port?: number;
  startTime?: number;
  pid?: number;
}

// Main应用接口
export interface MainApp {
  window: any;
  config?: any;
  modManager?: any;
  gameLauncher?: any;
}

// API响应类型
export interface ApiResponse<T = any> {
  success: boolean;
  data?: T;
  error?: string;
}

// 模组响应类型
export interface ModsResponse {
  success: boolean;
  mods: Mod[];
  error?: string;
}

// 服务器信息类型
export interface QueryServer {
  ip: string;
  gamePort: number;
  queryPort: number;
  name?: string;
  players?: number;
  maxPlayers?: number;
  status?: string;
  ping?: number;
  mods?: {
    workshopId: string;
    title: string;
    unknown?: string;
  }[];
}

// 服务器信息响应类型
export interface ServerInfoResponse {
  success: boolean;
  server?: QueryServer;
  error?: string;
}

// 批量服务器信息响应类型
export interface MultipleServersInfoResponse {
  success: boolean;
  results: ServerInfoResponse[];
  error?: string;
}

// 模组详情响应类型
export interface ModDetailsResponse {
  success: boolean;
  details?: Mod;
  error?: string;
}

// 模组ID到名称映射响应类型
export interface ModIdToNameMapResponse {
  success: boolean;
  map?: Record<string, string>;
  error?: string;
}

// 路径检测响应类型
export interface DetectionResponse {
  success: boolean;
  installations: {
    steam?: string;
    dayz?: string;
    workshop?: string;
  };
}

// 文件夹浏览响应类型
export interface BrowseFolderResponse {
  success: boolean;
  path?: string;
}

// 配置响应类型
export interface ConfigResponse<T = any> {
  success: boolean;
  value: T;
}

// Steam API密钥验证响应类型
export interface SteamApiKeyValidationResponse {
  success: boolean;
  isValid?: boolean;
  error?: string;
}

// 服务接口类型
export interface Service {
  initialize(): Promise<void>;
  shutdown(): Promise<void>;
}

// 服务管理器接口
export interface ServiceManager {
  initialize(): Promise<void>;
  shutdown(): Promise<void>;
  getService<T extends Service>(name: string): T;
  registerService(name: string, service: Service): void;
}

