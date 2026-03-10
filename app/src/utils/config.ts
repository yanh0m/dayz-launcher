import Store from 'electron-store';
import logger from './logger';

// 配置接口定义
export interface Config {
    version: string;
    environment: string; 
    launcher: {
        language: string;
        theme: string; 
        minimizeToTray: boolean; 
    }; 
    game: {
        windowed: boolean;
        skipIntro: boolean;
        noPause: boolean;
    };
    window?: {
        width: number;
        height: number;
        x?: number;
        y?: number;
    };
}

// 配置键类型
export type ConfigKey = keyof Config | `${keyof Config}.${string}` | string;

// 创建存储实例
const store = new Store<Config>({
    name: 'dayz-launcher-config',
    defaults: getDefaultConfig(),
    watch: true
});

// 初始化配置
migrateConfig();

// 获取默认配置
function getDefaultConfig(): Config {
    return {
        version: '1.1.0',
        environment: process.env.NODE_ENV || 'production',  
        launcher: {
            language: process.env.LAUNCHER_LANGUAGE || 'zh-CN',
            theme: process.env.LAUNCHER_THEME || 'dark', 
            minimizeToTray: process.env.LAUNCHER_MINIMIZE_TO_TRAY === 'true', 
        }, 
        game: {
            windowed: false,
            skipIntro: true,
            noPause: true,
        }
    };
}

// 配置迁移
function migrateConfig(): void {
    const storedVersion = store.get('version', '1.0.0');
    const currentVersion = getDefaultConfig().version;

    if (storedVersion !== currentVersion) {
        logger.info(`正在迁移配置从版本 ${storedVersion} 到 ${currentVersion}`);
        
        // 保存新的版本号
        store.set('version', currentVersion);
        logger.info('配置迁移完成');
    }
}

// 获取配置值
export function get<T = any>(key: ConfigKey, defaultValue?: T): T {
    return store.get(key as any, defaultValue) as T;
}

// 设置配置值
export function set(key: ConfigKey, value: any): void {
    try {
        if (value === undefined || value === null) {
            // 检查配置是否存在
            if (store.has(key as any)) {
                store.delete(key as any);
                logger.info(`配置已删除: ${key}`);
            } else {
                logger.warn(`配置不存在: ${key}`);
            }
        } else {
            // 验证配置值
            if (validateConfig(key, value)) {
                store.set(key as any, value);
                logger.info(`配置已更新: ${key}`);
            } else {
                logger.warn(`配置值验证失败: ${key}`);
                return;
            }
        }
    } catch (error) {
        logger.error(`设置配置失败: ${key}`, error);
    }
}

// 删除配置
export function remove(key: ConfigKey): void {
    try {
        // 检查配置是否存在
        if (store.has(key as any)) {
            store.delete(key as any);
            logger.info(`配置已删除: ${key}`);
        } else {
            logger.warn(`配置不存在: ${key}`);
        }
    } catch (error) {
        logger.error(`删除配置失败: ${key}`, error);
    }
}

// 检查配置是否存在
export function has(key: ConfigKey): boolean {
    try {
        return store.has(key as any);
    } catch (error) {
        logger.error(`检查配置失败: ${key}`, error);
        return false;
    }
}

// 重置配置
export function reset(): void {
    store.clear();
    store.set(getDefaultConfig());
    logger.info('配置已重置为默认值');
}

// 获取完整配置
export function getConfig(): Config {
    return store.store;
}

// 批量更新配置
export function updateConfig(config: Partial<Config>): void {
    // 验证配置
    if (validatePartialConfig(config)) {
        store.set(config);
        logger.info('配置已批量更新');
    } else {
        logger.warn('配置验证失败，更新已取消');
    }
}

// 获取启动器配置
export function getLauncherConfig() {
    return store.get('launcher');
}

// 获取游戏配置
export function getGameConfig() {
    return store.get('game');
}

// 更新游戏配置
export function updateGameConfig(gameConfig: Partial<Config['game']>): void {
    const currentGameConfig = store.get('game');
    store.set('game', {
        ...currentGameConfig,
        ...gameConfig
    });
    logger.info('游戏配置已更新');
}

// 验证配置值
function validateConfig(key: ConfigKey, value: any): boolean {
    try {
        // 基本类型验证
        if (value === null || value === undefined) {
            return true; // 允许删除配置
        }

        // 验证超时时间
        if (String(key) === 'detection.timeout' && typeof value === 'number') {
            return value > 0 && value <= 60000; // 1分钟内
        }

        return true;
    } catch (error) {
        logger.error(`验证配置失败: ${key}`, error);
        return false;
    }
}

// 验证部分配置
function validatePartialConfig(config: Partial<Config>): boolean {
    // 这里可以添加具体的配置验证逻辑
    return true;
}
