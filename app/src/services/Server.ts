import logger from "../utils/logger";
// @ts-ignore - 忽略 Gamedig 模块的类型声明问题
import { GameDig } from 'gamedig';

interface ServerState {
    name: string;
    map: string;
    password: boolean;
    numplayers: number;
    maxplayers: number;
    players: Array<{ name: string }>;
    bots: Array<{ name: string }>;
    connect: string;
    ping: number;
    queryPort: number;
    version: string;
    raw: any;
}

export interface ServerOptions {
  ip: string;
  port: number;
  timeout?: number;
  retryAttempts?: number;
}
// 为 Gamedig 查询选项定义类型
interface QueryOptions {
    type: string;
    host: string;
    port?: number;
    maxAttempts?: number;
    maxRetries?: number;
    socketTimeout?: number;
    attemptTimeout?: number;
    givenPortOnly?: boolean;
    ipFamily?: number;
    debug?: boolean;
    requestRules?: boolean;
    requestPlayers?: boolean;
    requestRulesRequired?: boolean;
    requestPlayersRequired?: boolean;
    stripColors?: boolean;
    portCache?: boolean;
    noBreadthOrder?: boolean;
    checkOldIDs?: boolean;
}

// 为 GameDig 添加类型断言
const typedGameDig = GameDig as unknown as {
    query(options: QueryOptions): Promise<ServerState>;
};


// 服务器实例池，用于享元模式管理
class ServerPool {
  private static instancePool: Map<string, Server> = new Map();

  /**
   * 获取服务器实例（享元模式）
   * @param ip 服务器IP
   * @param queryPort 服务器查询端口
   * @param options 可选配置
   * @returns Server实例
   */
  public static async getServer(ip: string, queryPort: number, options?: { 
    forceRefresh?: boolean; 
    timeout?: number;
  }): Promise<Server> {
    // 标准化地址格式，确保一致性
    const normalizedAddress = `${ip}:${queryPort}`;
    
    // 检查是否已有实例
    if (ServerPool.instancePool.has(normalizedAddress) && !options?.forceRefresh) {
      const existingServer = ServerPool.instancePool.get(normalizedAddress)!;
      // 检查实例是否有效
      if (existingServer.getStatus() !== 'unknown') {
        return existingServer;
      }
      // 如果实例无效，移除它并创建新实例
      ServerPool.removeServer(normalizedAddress);
    }
    
    // 创建新实例
    try {
      const server = new Server(ip, queryPort);
      await server.init(options?.timeout);
      ServerPool.instancePool.set(normalizedAddress, server);
      return server;
    } catch (error) {
      logger.error(`Failed to create Server instance: ${error}`);
      throw new Error(`Failed to create Server instance: ${error}`);
    }
  }

  /**
   * 清除所有服务器实例
   */
  public static clearPool(): void {
    ServerPool.instancePool.clear();
    logger.info('Server instance pool cleared');
  }

  /**
   * 获取服务器实例数量
   * @returns 实例数量
   */
  public static getPoolSize(): number {
    return ServerPool.instancePool.size;
  }

  /**
   * 从池中移除指定服务器实例
   * @param address 服务器地址
   */
  public static removeServer(address: string): void {
    const normalizedAddress = address.trim().toLowerCase();
    ServerPool.instancePool.delete(normalizedAddress);
    logger.info(`Server instance removed from pool: ${normalizedAddress}`);
  }
}

export class Server {  
  private ip: string;  
  private queryPort: number;
  private state: ServerState;
  private status: "unknown" | "online" | "offline" = "unknown";

  /**
   * 构造函数
   * @param ip 服务器IP
   * @param queryPort 服务器查询端口
   */
  constructor(ip: string, queryPort: number) {
    this.ip = ip;
    this.queryPort = queryPort;
  }

  /**
   * 获取服务器实例（享元模式）
   * @param ip 服务器IP
   * @param queryPort 服务器查询端口
   * @param options 可选配置
   * @returns Server实例
   */
  public static async getInstance(ip: string, queryPort: number, options?: { 
    forceRefresh?: boolean; 
    timeout?: number;
  }): Promise<Server> {
    return ServerPool.getServer(ip, queryPort, options);
  }

  /**
   * 静态创建方法，用于实例化Server对象（保持向后兼容）
   * @param ip 服务器IP
   * @param queryPort 服务器查询端口
   * @param options 可选配置
   * @returns Server实例
   */
  public static async create(ip: string, queryPort: number, options?: { 
    forceRefresh?: boolean; 
    timeout?: number;
  }): Promise<Server> {
    return ServerPool.getServer(ip, queryPort, options);
  }

  /**
   * 清除所有服务器实例
   */
  public static clearInstances(): void {
    ServerPool.clearPool();
  }

  /**
   * 获取服务器实例数量
   * @returns 实例数量
   */
  public static getInstanceCount(): number {
    return ServerPool.getPoolSize();
  }

  /**
   * 从池中移除指定服务器实例
   * @param address 服务器地址
   */
  public static removeInstance(address: string): void {
    ServerPool.removeServer(address);
  }

  /**
   * 初始化服务器对象
   * @param timeout 超时时间（毫秒）
   */
  public async init(timeout?: number): Promise<void> {
    try {
      this.state = await this.getServerInfo(timeout); 
      this.queryPort = this.state.queryPort;
      this.status = "online";
    } catch (error) {
      // 如果初始化失败，使用默认地址 
      this.status = "unknown";
      logger.warn(`Server initialization failed, using default address: ${this.ip}`);
    }
  }
 
  /**
   * 获取服务器状态
   * @returns 服务器状态
   */
  public getStatus(): string {
    return this.status;
  }
 

  /**
   * 获取DayZ服务器详细信息
   * @param timeout 超时时间（毫秒）
   * @returns DayZ服务器信息
   */
  public async getServerInfo(timeout?: number): Promise<ServerState> {
    try {
        const state = await typedGameDig.query({
            type: 'dayz',        // 游戏类型：dayz
            host: this.ip,          // 服务器 IP 或域名
            port: this.queryPort,
            requestRules: true,  // 重要：请求规则以获取模组信息
            maxAttempts: 2,      // 失败重试次数
            socketTimeout: timeout || 3000, // 超时时间（毫秒）
            givenPortOnly: true, // 只查询指定端口
        }); 
        // 构建符合 DayZServerInfo 接口的返回对象
        this.status = "online"; 
        return state;
    } catch (error) {
        this.status = "offline";
        logger.error(`Server query failed for ${this.ip}:${this.queryPort}: ${error.message}`);
        throw error;
    }
  }

  public async getServerMods(): Promise<{ unknown: number; workshopId: number; title: string; }[]> {
    try {
      // 确保返回的是可序列化的对象
      const mods = this.state.raw?.dayzMods || [];
      // 转换为纯对象数组，确保可序列化
      return mods.map(mod => ({
        unknown: mod.unknown || 0,
        workshopId: mod.workshopId || 0,
        title: mod.title || ''
      }));
    } catch (error) {
      logger.error('获取服务器模组失败:', error);
      return [];
    }
  }

  /**
   * 刷新服务器信息
   * @returns 更新后的服务器状态
   */
  public async refreshInfo(): Promise<{ status: "online" | "offline" | "unknown"; error?: string }> {
    try {
      await this.getServerInfo();
      return { status: this.status };
    } catch (error) {
      this.status = "offline";
      return { status: "offline", error: error.message };
    }
  }

  /**
   * 检查服务器是否在线
   * @returns 服务器在线状态
   */
  public async isOnline(): Promise<boolean> {
    try {
      await this.getServerInfo();
      return this.status === "online";
    } catch {
      return false;
    }
  }

  /**
   * 获取服务器状态摘要
   * @returns 服务器状态摘要
   */
  public getStatusSummary(): {
    ip: string;
    gamePort: number;
    queryPort: number;
    status: "online" | "offline" | "unknown";
    name: string;
    players: { current: number; max: number };
    ping: number;
    map: string;
    password: boolean;
    modsCount: number;
  } {
    try {
      return {
        ip: this.ip || '',
        gamePort: this.state?.raw?.gamePort || 2302,
        queryPort: this.queryPort,
        status: this.status,
        name: this.state?.name || '',
        players: {
          current: this.state?.numplayers || 0,
          max: this.state?.maxplayers || 0
        },
        ping: this.state?.ping || 0,
        map: this.state?.map || '',
        password: this.state?.password || false,
        modsCount: this.state?.raw?.dayzMods?.length || 0
      };
    } catch (error) {
      logger.error('获取服务器状态摘要失败:', error);
      // 返回默认值，确保即使出错也能返回可序列化的对象
      return {
        ip: this.ip || '',
        gamePort: this.state?.raw?.gamePort || 2302,
        queryPort: this.queryPort,
        status: this.status,
        name: '',
        players: {
          current: 0,
          max: 0
        },
        ping: 0,
        map: '',
        password: false,
        modsCount: 0
      };
    }
  }
 
}
