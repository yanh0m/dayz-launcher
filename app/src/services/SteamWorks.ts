import * as fs from "fs";
import * as path from "path";
import * as steamworks from "steamworks.js";
import logger from "../utils/logger";
import axios from "axios";
import { SteamServer } from "./types";
import dotenv from 'dotenv'; 

dotenv.config();
/**
 * SteamWorks 服务类 - 封装 steamworks.js 的功能
 */
export class SteamWorksService {
  private static instance: SteamWorksService;
  private steamClient: any = null;
  private initialized: boolean = false;
  private appId: number = 221100; // DayZ 的 App ID

  private apiKey: string = process.env.STEAM_API_KEY || "";
  private apiUrl: string = "https://community.steam-api.com";
  private timeout: number = 10000;
  private retryAttempts: number = 3;
  private lastRequestTime: number = 0;
  private requestCooldown: number = 100;

  private constructor() {
    // 私有构造函数，防止外部直接实例化
  }

  /**
   * 获取 SteamWorks 服务实例
   * @returns SteamWorks 服务实例
   */
  public static getInstance(): SteamWorksService {
    if (!SteamWorksService.instance) {
      SteamWorksService.instance = new SteamWorksService();
    }
    return SteamWorksService.instance;
  }

  /**
   * 初始化 SteamWorks 服务
   * @returns 是否初始化成功
   */
  public initialize(): boolean {
    if (this.initialized) {
      logger.debug("SteamWorks 服务已经初始化");
      return true;
    }

    try {
      // 初始化 steamworks.js
      this.steamClient = steamworks.init(this.appId);

      // 检查 Steam 是否运行
      if (!this.isSteamRunning()) {
        logger.warn("Steam 未运行，SteamWorks 服务可能无法正常工作");
        return false;
      }

      // 检查用户是否已登录
      if (!this.isUserLoggedIn()) {
        logger.warn("用户未登录 Steam，SteamWorks 服务可能无法正常工作");
        return false;
      }

      this.initialized = true;
      logger.info("SteamWorks 服务初始化成功");
      return true;
    } catch (error) {
      logger.error("SteamWorks 服务初始化失败:", error);
      this.initialized = false;
      return false;
    }
  }

  /**
   * 检查 Steam 是否运行
   * @returns Steam 是否运行
   */
  private isSteamRunning(): boolean {
    try {
      // 尝试获取本地玩家名称，如果 Steam 未运行会抛出异常
      this.steamClient.localplayer.getName();
      return true;
    } catch {
      return false;
    }
  }

  /**
   * 检查用户是否已登录
   * @returns 用户是否已登录
   */
  private isUserLoggedIn(): boolean {
    try {
      // 尝试获取本地玩家 Steam ID，如果未登录会抛出异常
      this.steamClient.localplayer.getSteamId();
      return true;
    } catch {
      return false;
    }
  }

  /**
   * 检查是否初始化成功
   * @returns 是否初始化成功
   */
  public isInitialized(): boolean {
    return this.initialized;
  }

  /**
   * 获取 Steam 客户端实例
   * @returns Steam 客户端实例
   */
  public getSteamClient(): any {
    return this.steamClient;
  }

  /**
   * 下载创意工坊模组
   * @param workshopId 模组的 Workshop ID
   * @param installPath 安装路径
   * @returns 下载结果
   */
  public async downloadWorkshopItem(
    workshopId: string
  ): Promise<{ success: boolean; message: string }> {
    if (!this.isInitialized() || !this.steamClient) {
      return { success: false, message: "SteamWorks 服务未初始化" };
    }

    try {
      const workshopIdNum = parseInt(workshopId, 10);

      if (isNaN(workshopIdNum)) {
        return { success: false, message: "无效的模组 ID" };
      }

      logger.info(`开始下载模组: ${workshopId}`);

      // 订阅模组（Steam 会自动下载）
      if (
        this.steamClient.workshop &&
        typeof this.steamClient.workshop.download === "function"
      ) {
        await this.steamClient.workshop.download(BigInt(workshopIdNum), false);
      } else {
        return { success: false, message: "SteamWorks Workshop 功能不可用" };
      }

      // 等待下载完成
      let downloadComplete = false;
      let retryCount = 0;
      const maxRetries = 60; // 最多重试 60 次（2分钟）
      const retryInterval = 2000; // 每 2 秒重试一次

      while (!downloadComplete && retryCount < maxRetries) {
        await new Promise((resolve) => setTimeout(resolve, retryInterval));
        retryCount++;

        // 检查下载状态
        try {
          if (
            this.steamClient.workshop &&
            typeof this.steamClient.workshop.state === "function"
          ) {
            const state = this.steamClient.workshop.state(
              BigInt(workshopIdNum)
            );

            // 状态值含义：
            // 1: 当前用户订阅了此项目
            // 2: 项目当前正在下载
            // 4: 项目已安装
            // 8: 项目需要更新

            // 当状态中包含 4 (已安装) 且不包含 2 (正在下载) 时，表示下载已完成
            const isInstalled = (state & 4) !== 0;
            const isDownloading = (state & 2) !== 0;

            logger.debug(
              `模组 ${workshopId} 下载状态: ${state} (已安装: ${isInstalled}, 正在下载: ${isDownloading})`
            );

            if (isInstalled && !isDownloading) {
              downloadComplete = true;
            }
          } else if (
            this.steamClient.workshop &&
            typeof this.steamClient.workshop.downloadInfo === "function"
          ) {
            // 备用方案：使用 downloadInfo 检查
            const downloadInfo = this.steamClient.workshop.downloadInfo(
              BigInt(workshopIdNum)
            );
            if (!downloadInfo) {
              // 如果没有下载信息，说明下载可能已完成
              downloadComplete = true;
            }
          }
        } catch (e) {
          // 忽略检查过程中的错误
          logger.debug("检查下载状态时出错:", e);
        }
      }

      if (!downloadComplete) {
        return { success: false, message: "模组下载超时" };
      }

      logger.info(`模组下载成功: ${workshopId}`);
      return { success: true, message: `模组 ${workshopId} 下载成功` };
    } catch (error) {
      logger.error("模组下载失败:", error);
      return { success: false, message: `模组下载失败: ${error.message}` };
    }
  }

  /**
   * 检查模组更新
   * @param workshopId 模组的 Workshop ID
   * @returns 更新检查结果
   */
  public async checkForUpdates(
    workshopId: string
  ): Promise<{ needUpdate: boolean; localVer?: number; remoteVer?: number }> {
    if (!this.isInitialized() || !this.steamClient) {
      logger.warn("SteamWorks 服务未初始化，无法检查更新");
      return { needUpdate: false };
    }

    try {
      const workshopIdNum = parseInt(workshopId, 10);

      if (isNaN(workshopIdNum)) {
        return { needUpdate: false };
      }

      // 首先使用workshop.state()方法检查模组状态
      try {
        if (
          this.steamClient.workshop &&
          typeof this.steamClient.workshop.state === "function"
        ) {
          const state = this.steamClient.workshop.state(BigInt(workshopIdNum));

          // 状态值含义：
          // 1: 当前用户订阅了此项目
          // 2: 项目当前正在下载
          // 4: 项目已安装
          // 8: 项目需要更新

          // 如果状态中包含 8 (需要更新)，则直接返回需要更新
          if ((state & 8) !== 0) {
            logger.debug(`模组 ${workshopId} 需要更新（状态码: ${state}）`);
            return { needUpdate: true };
          }
          // 如果状态中包含 4 (已安装) 且不包含 8 (需要更新)，则直接返回不需要更新
          if ((state & 4) !== 0 && (state & 8) === 0) {
            logger.debug(`模组 ${workshopId} 已是最新版本（状态码: ${state}）`);
            return { needUpdate: false };
          }
        }
      } catch (e) {
        logger.warn("使用workshop.state()检查更新失败:", e);
      }

      // 获取本地模组版本
      const localVer = this.getLocalModVersion(workshopId);
      if (!localVer) {
        logger.debug(`模组 ${workshopId} 未找到本地版本信息，需要更新`);
        return { needUpdate: true };
      }

      // 尝试获取远程模组信息
      try {
        if (
          this.steamClient.workshop &&
          typeof this.steamClient.workshop.getItem === "function"
        ) {
          const itemInfo = await this.steamClient.workshop.getItem(
            BigInt(workshopIdNum)
          );
          if (itemInfo) {
            const remoteVer = Math.floor(itemInfo.timeUpdated);
            const needUpdate = remoteVer > localVer;
            logger.debug(
              `模组 ${workshopId} 版本比较: 本地=${localVer}, 远程=${remoteVer}, 需要更新=${needUpdate}`
            );
            return {
              needUpdate,
              localVer,
              remoteVer,
            };
          }
        }
      } catch (e) {
        logger.warn("获取远程模组信息失败:", e);
      }

      logger.debug(`模组 ${workshopId} 无法获取远程版本信息，假设已是最新版本`);
      return { needUpdate: false, localVer };
    } catch (error) {
      logger.error("检查模组更新失败:", error);
      return { needUpdate: false };
    }
  }

  /**
   * 卸载模组
   * @param workshopId 模组的 Workshop ID
   * @returns 卸载结果
   */
  public async uninstallWorkshopItem(
    workshopId: string
  ): Promise<{ success: boolean; message: string }> {
    if (!this.isInitialized() || !this.steamClient) {
      return { success: false, message: "SteamWorks 服务未初始化" };
    }

    try {
      const workshopIdNum = parseInt(workshopId, 10);

      if (isNaN(workshopIdNum)) {
        return { success: false, message: "无效的模组 ID" };
      }

      // 取消订阅模组
      if (
        this.steamClient.workshop &&
        typeof this.steamClient.workshop.unsubscribe === "function"
      ) {
        await this.steamClient.workshop.unsubscribe(BigInt(workshopIdNum));
      } else {
        return { success: false, message: "SteamWorks Workshop 功能不可用" };
      }

      logger.info(`模组卸载成功: ${workshopId}`);
      return { success: true, message: `模组 ${workshopId} 卸载成功` };
    } catch (error) {
      logger.error("模组卸载失败:", error);
      return { success: false, message: `模组卸载失败: ${error.message}` };
    }
  }

  /**
   * 获取本地模组版本
   * @param workshopId 模组的 Workshop ID
   * @returns 本地模组版本（时间戳）
   */
  private getLocalModVersion(workshopId: string): number | null {
    try {
      // 从 ACF 文件获取本地模组的版本信息
      const acfPath = path.join(
        process.env.STEAM_PATH || "",
        "steamapps",
        `appworkshop_${this.appId}.acf`
      );

      if (!fs.existsSync(acfPath)) {
        return null;
      }

      const acfContent = fs.readFileSync(acfPath, "utf8");
      // 简化实现：查找时间戳
      const match = acfContent.match(
        new RegExp(`"${workshopId}"\s*{[^}]*"timeupdated"\s*"(\d+)"`)
      );
      return match ? parseInt(match[1], 10) : null;
    } catch (error) {
      logger.error("获取本地模组版本失败:", error);
      return null;
    }
  }

  /**
   * 获取单个模组信息
   * @param workshopId 模组的 Workshop ID
   * @returns 模组信息
   */
  public async getWorkshopItem(workshopId: string): Promise<any> {
    if (!this.isInitialized() || !this.steamClient) {
      logger.warn("SteamWorks 服务未初始化，无法获取模组信息");
      return null;
    }

    try {
      const workshopIdNum = parseInt(workshopId, 10);

      if (isNaN(workshopIdNum)) {
        logger.warn("无效的模组 ID");
        return null;
      }

      if (
        this.steamClient.workshop &&
        typeof this.steamClient.workshop.getItem === "function"
      ) {
        const item = await this.steamClient.workshop.getItem(
          BigInt(workshopIdNum)
        );
        return item;
      } else {
        logger.warn("SteamWorks Workshop 功能不可用");
        return null;
      }
    } catch (error) {
      logger.error("获取模组信息失败:", error);
      return null;
    }
  }

  /**
   * 获取已订阅的模组列表
   * @returns 已订阅的模组ID列表
   */
  public getSubscribedItems(): Array<string> {
    if (!this.isInitialized() || !this.steamClient) {
      logger.warn("SteamWorks 服务未初始化，无法获取已订阅模组列表");
      return [];
    }

    try {
      if (
        this.steamClient.workshop &&
        typeof this.steamClient.workshop.getSubscribedItems === "function"
      ) {
        const items = this.steamClient.workshop.getSubscribedItems();
        return items.map((itemId: bigint) => itemId.toString());
      } else {
        logger.warn("SteamWorks Workshop 功能不可用");
        return [];
      }
    } catch (error) {
      logger.error("获取已订阅模组列表失败:", error);
      return [];
    }
  }

  /**
   * 获取创意工坊模组列表
   * @param page 页码
   * @param queryType 查询类型
   * @param itemType 项目类型
   * @returns 模组列表
   */
  public async getWorkshopItems(
    page: number = 1,
    queryType: number = 0,
    itemType: number = 0
  ): Promise<any> {
    if (!this.isInitialized() || !this.steamClient) {
      logger.warn("SteamWorks 服务未初始化，无法获取创意工坊模组列表");
      return null;
    }

    try {
      if (
        this.steamClient.workshop &&
        typeof this.steamClient.workshop.getAllItems === "function"
      ) {
        const result = await this.steamClient.workshop.getAllItems(
          page,
          queryType,
          itemType,
          this.appId,
          this.appId
        );
        return result;
      } else {
        logger.warn("SteamWorks Workshop 功能不可用");
        return null;
      }
    } catch (error) {
      logger.error("获取创意工坊模组列表失败:", error);
      return null;
    }
  }

  /**
   * 搜索创意工坊模组
   * @param searchText 搜索文本
   * @param page 页码
   * @returns 搜索结果
   */
  public async searchWorkshopItems(
    searchText: string,
    page: number = 1
  ): Promise<any> {
    if (!this.isInitialized() || !this.steamClient) {
      logger.warn("SteamWorks 服务未初始化，无法搜索创意工坊模组");
      return null;
    }

    try {
      if (
        this.steamClient.workshop &&
        typeof this.steamClient.workshop.getAllItems === "function"
      ) {
        const result = await this.steamClient.workshop.getAllItems(
          page,
          11, // RankedByTextSearch
          0, // Items
          this.appId,
          this.appId,
          {
            searchText: searchText,
          }
        );
        return result;
      } else {
        logger.warn("SteamWorks Workshop 功能不可用");
        return null;
      }
    } catch (error) {
      logger.error("搜索创意工坊模组失败:", error);
      return null;
    }
  }

  /**
   * 关闭 SteamWorks 服务
   */
  public shutdown(): void {
    // steamworks.js 不需要显式关闭
    this.steamClient = null;
    this.initialized = false;
    logger.info("SteamWorks 服务已关闭");
  }

  // api 相关
  /**
   * 获取Steam服务器信息
   * @param ip 服务器IP地址
   * @param gamePort 服务器端口号
   * @returns 服务器信息
   */
  async getSteamServer(ip: string, gamePort: number): Promise<SteamServer> {
    try {
      // 检查API密钥
      if (!this.apiKey) {
        return {
          success: false,
          error: "Steam API key is required for server information retrieval",
        };
      }

      // 遵守API请求限制
      await this.enforceRateLimit();

      // 构建请求URL
      const url = `${this.apiUrl}/IGameServersService/GetServerList/v1/`;
      const params = {
        key: this.apiKey,
        filter: `addr\\${ip}`,
      };

      // 发送请求
      const response = await axios.get(url, {
        params,
        timeout: this.timeout,
      });

      // 解析响应
      const data = response.data;
      if (
        !data.response ||
        !data.response.servers ||
        data.response.servers.length === 0
      ) {
        return {
          success: false,
          error: "No servers found at the specified address",
        };
      }
      logger.info("response:", data.response);
      // 查找匹配端口的服务器
      const server = data.response.servers.find(
        (s: any) => s.gameport === gamePort
      );
      if (!server) {
        return {
          success: false,
          error: "Server not found with the specified port",
        };
      }
      //const mods = await queryServerMods(await queryDayZServer(server.addr));
      logger.info("server:", server);

      // 构建返回数据
      return {
        success: true,
        server: {
          name: server.name || "Unknown Server",
          ip: server.addr.split(":")[0] || ip,
          gamePort: server.gameport || gamePort,
          queryPort: server.addr.split(":")[1] ,
          steamid: server.steamid || 0,
          players: server.players || 0,
          maxPlayers: server.max_players || 0,
          status: "online",
          version: server.version || "Unknown",
          map: server.map || "Unknown",
          game: server.gamedir || "Unknown",
          appId: server.appid || 0,
          ping: server.ping || 0,
          botCount: server.bots || 0,
          passwordProtected: server.password || false,
          vacEnabled: server.secure || false,
          gameType: server.gametype || 0,
          //mods: mods || []
        },
      };
    } catch (error) {
      logger.error("Error getting server info:", error);
      return {
        success: false,
        error: this.getErrorMessage(error),
      };
    }
  }




  /**
   * 验证Steam API密钥是否有效
   * @returns 验证结果
   */
  async validateApiKey(): Promise<boolean> {
    try {
      if (!this.apiKey) {
        return false;
      }

      await this.enforceRateLimit();

      const url = `${this.apiUrl}/ISteamUser/ResolveVanityURL/v1/`;
      const params = {
        vanityurl: " Valve",
        key: this.apiKey,
      };

      const response = await axios.get(url, {
        params,
        timeout: this.timeout,
      });

      return response.status === 200;
    } catch (error) {
      logger.error("Error validating Steam API key:", error);
      return false;
    }
  }

  /**
   * 遵守API请求速率限制
   */
  private async enforceRateLimit(): Promise<void> {
    const now = Date.now();
    const timeSinceLastRequest = now - this.lastRequestTime;

    if (timeSinceLastRequest < this.requestCooldown) {
      await new Promise((resolve) =>
        setTimeout(resolve, this.requestCooldown - timeSinceLastRequest)
      );
    }

    this.lastRequestTime = Date.now();
  }

  /**
   * 获取错误信息
   * @param error 错误对象
   * @returns 错误信息字符串
   */
  private getErrorMessage(error: any): string {
    if (axios.isAxiosError(error)) {
      if (error.code === "ECONNABORTED") {
        return "Request timed out";
      } else if (error.response) {
        return `HTTP ${error.response.status}: ${error.response.statusText}`;
      } else if (error.request) {
        return "No response received from Steam API";
      }
    }
    return error.message || "Unknown error";
  }
}

export default SteamWorksService;
