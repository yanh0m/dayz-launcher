import { spawn, ChildProcess } from "child_process";
import * as fs from "fs";
import * as path from "path";
import SteamWorksService from "./SteamWorks";
import logger from "../utils/logger";
import { get, set } from "../utils/config";

/**
 * 启动参数接口（客户端专用）
 */
export interface DayZLaunchParams {
  // 模组相关
  mods?: string[]; // 客户端模组列表（绝对路径或 @ 开头的相对路径）

  // 窗口与显示
  window?: boolean; // 窗口模式
  noborder?: boolean; // 无边框窗口
  nosplash?: boolean; // 跳过启动动画
  skipIntro?: boolean; // 跳过开场动画
  world?: string; // 初始世界（例如 'empty' 加快启动）

  // 性能优化
  cpuCount?: number; // 使用的 CPU 核心数
  exThreads?: number; // 额外线程数（双核=3，四核=7）
  maxMem?: number; // 最大内存使用量（MB）
  malloc?: "system" | "tbb4malloc_bi" | "jemalloc"; // 内存分配器
  noPause?: boolean; // 失去焦点时不暂停

  // 开发调试
  filePatching?: boolean; // 启用文件热修复（模组开发）
  profiles?: string; // 配置文件目录

  // 其他
  connect?: string; // 直接连接服务器
  port?: number; // 服务器端口
  password?: string; // 服务器密码
  name?: string; // 玩家名称（需配合 -connect 使用）
}
 

/**
 * DayZ 客户端启动器类（仅支持直接启动 exe）
 */
// 存储进程信息的 WeakMap，避免在 IPC 中序列化 ChildProcess
const processMap = new WeakMap<DayZClientLauncher, ChildProcess | null>();

export default class DayZClientLauncher {
  private static instance: DayZClientLauncher;
  private gamePath: string;
  private lastLaunchParams: DayZLaunchParams = {};

  /**
   * @param options 启动器配置
   */
  private constructor() {
    // 首先尝试从配置中读取游戏路径
    let savedGamePath = get<string>('game.path');
     
    if (savedGamePath && fs.existsSync(savedGamePath)) {
      this.gamePath = savedGamePath;
      logger.info(`从配置中加载游戏路径:${savedGamePath}`);
    } else {
      // 调用findDefaultGamePath获取路径
      this.gamePath = this.findDefaultGamePath();
      // 保存到配置
      set('game.path', this.gamePath);
      logger.info(`找到游戏路径并保存到配置:${this.gamePath}`);
    }
    
    // 初始化进程映射
    processMap.set(this, null);
  }

  /**
   * 获取上次启动参数
   */
  public getLastLaunchParams(): DayZLaunchParams {
    return this.lastLaunchParams;
  }

  /**
   * 获取游戏启动器实例
   * @returns 游戏启动器实例
   */
  public static getInstance(): DayZClientLauncher {
    if (!DayZClientLauncher.instance) {
      DayZClientLauncher.instance = new DayZClientLauncher();
    }
    return DayZClientLauncher.instance;
  }

  /**
   * 获取当前进程
   * @returns ChildProcess 实例或 null
   */
  private getCurrentProcess(): ChildProcess | null {
    return processMap.get(this) || null;
  }

  /**
   * 设置当前进程
   * @param process ChildProcess 实例或 null
   */
  private setCurrentProcess(process: ChildProcess | null): void {
    processMap.set(this, process);
  }

  /**
   * 自动查找 DayZ.exe 的默认安装路径
   */
  private findDefaultGamePath(): string {
    // 尝试使用 SteamWorksService 获取 DayZ 安装路径
    try {
      const steamWorksService = SteamWorksService.getInstance();
      if (steamWorksService) {
        const steamClient = steamWorksService.getSteamClient();
        if (steamClient) {
          const dayzAppId = 221100; // DayZ 的 App ID
          const installDir = steamClient.apps.appInstallDir(dayzAppId);
          if (installDir && typeof installDir === "string" && installDir.trim() !== "") {
            // 检查 DayZ_x64.exe（现代 DayZ 的标准可执行文件）
            const dayzExePath = path.join(installDir, "DayZ_x64.exe");
            if (fs.existsSync(dayzExePath)) {
              return dayzExePath;
            }
            // 备用：检查 DayZ.exe
            const legacyDayzExePath = path.join(installDir, "DayZ.exe");
            if (fs.existsSync(legacyDayzExePath)) {
              return legacyDayzExePath;
            }
          }
        }
      }
    } catch (error) {
      console.warn("使用 SteamWorks 获取 DayZ 路径失败:", error);
    }

    // 备用方案：尝试常见路径
    const commonPaths = [
      "C:\\Program Files (x86)\\Steam\\steamapps\\common\\DayZ\\DayZ_x64.exe",
      "C:\\Program Files (x86)\\Steam\\steamapps\\common\\DayZ\\DayZ.exe",
      "D:\\SteamLibrary\\steamapps\\common\\DayZ\\DayZ_x64.exe",
      "D:\\SteamLibrary\\steamapps\\common\\DayZ\\DayZ.exe",
      "E:\\Steam\\steamapps\\common\\DayZ\\DayZ_x64.exe",
      "E:\\Steam\\steamapps\\common\\DayZ\\DayZ.exe",
    ];
    
    for (const p of commonPaths) {
      if (fs.existsSync(p)) {
        return p;
      }
    }
    
    throw new Error("未找到 DayZ 可执行文件，请通过 gamePath 手动指定游戏路径。");
  }

  /**
   * 将启动参数对象转换为命令行参数数组
   */
  private buildArgs(params: DayZLaunchParams): string[] {
    const args: string[] = [];

    // 模组参数
    if (params.mods && params.mods.length > 0) {
      const modIdToName = this.getLocalModIdToPathMap();
      const formattedMods = params.mods.map((mod) => {
        if (modIdToName.has(mod)) {
          return modIdToName.get(mod)!;
        }
        return mod;
      });
      logger.debug(`Mod IDs: ${formattedMods.join(";")}`);
      const modsStr = formattedMods.join(";");
      args.push(`-mod=${modsStr}`);
    }

    // 布尔开关参数
    const boolParams: Array<keyof DayZLaunchParams> = [
      "window",
      "noborder",
      "nosplash",
      "skipIntro",
      "noPause",
      "filePatching",
    ];
    for (const key of boolParams) {
      if (params[key]) args.push(`-${key}`);
    }

    // 字符串/数值参数
    if (params.world) args.push(`-world=${params.world}`);
    if (params.cpuCount) args.push(`-cpuCount=${params.cpuCount}`);
    if (params.exThreads) args.push(`-exThreads=${params.exThreads}`);
    if (params.maxMem) args.push(`-maxMem=${params.maxMem}`);
    if (params.malloc) args.push(`-malloc=${params.malloc}`);
    if (params.profiles) args.push(`-profiles=${params.profiles}`);
    if (params.connect) args.push(`-connect=${params.connect}`);
    if (params.port) {
      args.push(`-port=${params.port}`);
    }
    if (params.password) args.push(`-password=${params.password}`);
    if (params.name) args.push(`-name=${params.name}`);

    return args;
  }
 

/**
 * 获取本地所有已安装模组的 ID 到名称的映射
 */
 public getLocalModIdToPathMap(): Map<string, string> {
    const idToPath = new Map<string, string>();
    // 获取游戏目录路径（去掉可执行文件名）
    const gameDir = path.dirname(this.gamePath);
    const workshopPath = path.join(gameDir, "!Workshop");
    if (!fs.existsSync(workshopPath)) {
        return idToPath;
    }
    
    // 读取 !Workshop 下的所有 @ 文件夹
    const modFolders = fs.readdirSync(workshopPath)
        .filter(name => name.startsWith('@') && fs.statSync(path.join(workshopPath, name)).isDirectory());
    
    for (const modFolder of modFolders) {
        // 每个 @ 文件夹下应该有一个 meta.cpp 文件，里面包含 publishedid
        const metaPath = path.join(workshopPath, modFolder, 'meta.cpp');
        if (fs.existsSync(metaPath)) {
            try {
                const content = fs.readFileSync(metaPath, 'utf8');
                // 简单的正则提取 publishedid
                const match = content.match(/publishedid\s*=\s*(\d+)/i);
                if (match) {
                    idToPath.set(match[1], path.join(workshopPath, modFolder)); // 存储 ID -> @路径 的映射
                }
            } catch (error) {
                console.warn(`读取 ${modFolder} 的 meta.cpp 失败:`, error);
            }
        }
    }
    
    return idToPath;
}


  /**
   * 启动游戏（直接启动 DayZ.exe）
   * @param params 启动参数
   * @returns 包含启动信息的对象
   */
  public launch(params: DayZLaunchParams = {}): {
    pid: number;
    launchParams: DayZLaunchParams;
  } {
    if (!fs.existsSync(this.gamePath)) {
      throw new Error(`游戏可执行文件不存在: ${this.gamePath}`);
    }

    const args = this.buildArgs(params);
    logger.debug(`启动命令: ${this.gamePath} ${args.join(" ")}`);

    const child = spawn(this.gamePath, args, {
      detached: true,
      stdio: "ignore",
      windowsVerbatimArguments: false,
    });

    child.on("error", (err) => {
      logger.error("启动游戏失败:", err);
    });

    child.unref(); // 允许父进程独立退出
    this.setCurrentProcess(child);
    // 存储上次启动参数
    this.lastLaunchParams = params;
    return {
      pid: child.pid,
      launchParams: params,
    };
  }

  /**
   * 检查进程是否存在
   * @param pid 进程ID
   * @returns 进程是否存在
   */
  private isProcessRunning(pid: number): boolean {
    try {
      // 使用process.kill(pid, 0)来检查进程是否存在
      // 信号0不会终止进程，只会检查进程是否存在
      process.kill(pid, 0);
      return true;
    } catch (error) {
      return false;
    }
  }

  /**
   * 获取当前启动的进程对象
   */
  public getProcess(): ChildProcess | null {
    const currentProcess = this.getCurrentProcess();
    
    // 检查进程是否存在
    if (currentProcess && currentProcess.pid) {
      if (!this.isProcessRunning(currentProcess.pid)) {
        // 如果进程不存在，重置processMap
        this.setCurrentProcess(null);
        return null;
      }
    }
    
    return currentProcess;
  }

  /**
   * 终止指定的游戏进程
   * @param pid 进程 ID
   */
  public async kill(pid: number): Promise<void> {
    const currentProcess = this.getProcess();
    if (
      currentProcess &&
      currentProcess.pid === pid
    ) {
      currentProcess.kill();
      this.setCurrentProcess(null);
    }
  }

  /**
   * 设置游戏路径
   */
  public setGamePath(path: string): void {
    if (!fs.existsSync(path)) {
      throw new Error(`路径不存在: ${path}`);
    }
    this.gamePath = path;
    // 保存到配置
    set('game.path', path);
    logger.info('游戏路径已更新并保存到配置:', path);
  }

  /**
   * 获取游戏状态
   * @returns 游戏状态
   */
  public async getStatus(): Promise<{
    running: boolean;
    pid?: number;
    port?: number;
    startTime?: number;
  }> {
    const currentProcess = this.getProcess();
    return {
      running: currentProcess !== null,
      pid: currentProcess?.pid,
      port: undefined,
      startTime: Date.now(),
    };
  }
}
