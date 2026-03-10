import logger from '../../utils/logger';
import SteamWorksService from '../../services/SteamWorks';

// IPC处理工具函数

/**
 * 通用错误处理包装器
 * @param fn 要执行的函数
 * @param errorMessage 错误消息前缀
 * @returns 包装后的函数
 */
export const withErrorHandling = <T extends any[], R>(
  fn: (...args: T) => Promise<R>,
  errorMessage: string
): ((...args: T) => Promise<{ success: boolean; data?: R; error?: string }>) => {
  return async (...args: T) => {
    try {
      const result = await fn(...args);
      return { success: true, data: result };
    } catch (error) {
      logger.error(`${errorMessage}:`, error);
      return { success: false, error: (error as Error).message };
    }
  };
};

/**
 * 检查服务是否初始化
 * @param service 服务实例
 * @param serviceName 服务名称
 * @returns 是否初始化
 */
export const checkServiceInitialized = (service: any, serviceName: string): boolean => {
  if (!service) {
    logger.error(`${serviceName}服务未初始化`);
    return false;
  }
  return true;
};

/**
 * 格式化时间戳
 * @param timestamp 时间戳
 * @returns 格式化后的时间字符串
 */
export const formatTimestamp = (timestamp: any): { formattedLastUpdated: string; formattedDate: string } => {
  let formattedLastUpdated = '';
  let formattedDate = '';
  
  if (timestamp && typeof timestamp === 'number') {
    // 如果是有效的时间戳，转换为ISO格式字符串
    formattedLastUpdated = new Date(timestamp * 1000).toISOString();
    formattedDate = formattedLastUpdated;
  } else {
    // 如果没有有效的时间戳，使用当前时间
    const now = new Date().toISOString();
    formattedLastUpdated = now;
    formattedDate = now;
  }
  
  return { formattedLastUpdated, formattedDate };
};

/**
 * 获取模组安装信息
 * @param steamWorksService SteamWorks服务实例
 * @param itemId 模组ID
 * @returns 安装信息（大小、路径和时间戳）
 */
export const getModInstallInfo = (steamWorksService: SteamWorksService, itemId: string): { size: number; path: string; timestamp: number } => {
  let size = 0;
  let path = '';
  let timestamp = 0;
  
  try {
    if (steamWorksService.getSteamClient && 
        steamWorksService.getSteamClient().workshop && 
        typeof steamWorksService.getSteamClient().workshop.installInfo === 'function') {
      const installInfo = steamWorksService.getSteamClient().workshop.installInfo(BigInt(itemId));
      if (installInfo) {
        size = Number(installInfo.sizeOnDisk || 0);
        path = installInfo.folder || '';
        timestamp = installInfo.timestamp || 0;
      }
    }
  } catch (e) {
    logger.debug(`获取模组 ${itemId} 安装信息失败:`, e);
  }
  
  return { size, path, timestamp };
};

/**
 * 处理作者信息
 * @param owner 所有者信息
 * @returns 作者ID
 */
export const processAuthorInfo = (owner: any): string => {
  let author = '';
  if (owner && owner.steamId32) {
    author = owner.steamId32;
  }
  return author;
};

/**
 * 映射模组详情
 * @param modId 模组ID
 * @param modInfo 模组信息
 * @param size 模组大小
 * @param path 模组路径
 * @param author 作者信息
 * @param formattedLastUpdated 格式化的更新时间
 * @param formattedDate 格式化的日期
 * @returns 映射后的模组详情
 */
export const mapModDetails = (
  modId: string,
  modInfo: any,
  size: number,
  path: string,
  author: string,
  formattedLastUpdated: string,
  formattedDate: string
) => {
  return {
    id: modId,
    path: path,
    name: modInfo.title || `模组 ${modId}`,
    version: '1.0',
    enabled: false, // 暂时硬编码为false，需要根据实际情况获取
    dependencies: [],
    size: size,
    lastUpdated: formattedLastUpdated,
    author: author,
    description: modInfo.description || '',
    homepage: '',
    contact: '',
    workshopUrl: modInfo.url || `https://steamcommunity.com/sharedfiles/filedetails/?id=${modId}`,
    date: formattedDate // 兼容旧字段
  };
};

/**
 * 获取SteamWorks服务
 * @returns SteamWorks服务实例
 */
export const getSteamWorksService = (): SteamWorksService => {
  const steamWorksService = SteamWorksService.getInstance();
  checkServiceInitialized(steamWorksService, 'SteamWorks');
  return steamWorksService;
};


 

/**
 * 处理服务初始化
 * @returns 初始化结果
 */
export const initializeServices = async (): Promise<boolean> => {
  try {
    // 初始化SteamWorks服务
    const steamWorksService = SteamWorksService.getInstance();
    const initialized = steamWorksService.initialize(); 
    return initialized;
  } catch (error) {
    logger.error('服务初始化失败:', error);
    return false;
  }
};
