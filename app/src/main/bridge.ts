import { ipcMain, IpcMainInvokeEvent, dialog } from 'electron';
import DayZClientLauncher from '../services/GameLauncher';
import logger from '../utils/logger';
import { LaunchOptions, GameStatus, MainApp } from '../types';
import path from 'path';
import fs from 'fs';
import os from 'os'; 
import { Server } from '../services/Server';
import { withErrorHandling, getSteamWorksService, formatTimestamp, getModInstallInfo, processAuthorInfo, mapModDetails, initializeServices } from './utils/ipcUtils';
import { get, set } from '../utils/config';

// 类型别名，保持向后兼容
type GameLauncher = DayZClientLauncher;

class IpcHandlers {
    static register(ipcMain: any, mainApp: MainApp): void {
        const handlers = new IpcHandlers(mainApp);

        // 游戏启动相关
        ipcMain.handle('launch-game', handlers.launchGame.bind(handlers));
        ipcMain.handle('kill-game', handlers.killGame.bind(handlers));
        ipcMain.handle('get-game-status', handlers.getGameStatus.bind(handlers));

        // 模组管理相关
        ipcMain.handle('get-mods', handlers.getMods.bind(handlers));
        ipcMain.handle('install-mod', handlers.installMod.bind(handlers));
        ipcMain.handle('uninstall-mod', handlers.uninstallMod.bind(handlers));
        ipcMain.handle('update-mod', handlers.updateMod.bind(handlers));
        ipcMain.handle('enable-mod', handlers.enableMod.bind(handlers));
        ipcMain.handle('disable-mod', handlers.disableMod.bind(handlers));
        ipcMain.handle('sort-mods', handlers.sortMods.bind(handlers));
        ipcMain.handle('get-mod-details', handlers.getModDetails.bind(handlers));
        ipcMain.handle('get-mod-id-to-name-map', handlers.getModIdToNameMap.bind(handlers));

        // 设置相关
        ipcMain.handle('get-config', handlers.getConfig.bind(handlers));
        ipcMain.handle('set-config', handlers.setConfig.bind(handlers));



        // Steam API相关
        ipcMain.handle('get-server-info', handlers.getSteamServer.bind(handlers));
        ipcMain.handle('get-server-info-by-addr', handlers.getQueryServer.bind(handlers));

        ipcMain.handle('validate-steam-api-key', handlers.validateSteamApiKey.bind(handlers));
        // 服务器状态相关
        ipcMain.handle('get-server-status', handlers.getServerStatus.bind(handlers));
    }

    private mainApp: MainApp;

    private gameLauncher: GameLauncher | null = null;

    constructor(mainApp: MainApp) {
        this.mainApp = mainApp;

        // 直接初始化游戏启动器（使用单例模式）
        // SteamWorks服务已经在main.ts中初始化
        this.gameLauncher = DayZClientLauncher.getInstance();
        logger.info('启动器准备就绪......');
    }

    private async launchGame(event: IpcMainInvokeEvent, options: LaunchOptions): Promise<{ success: boolean; pid?: number; error?: string }> {
        try {
            logger.info('启动游戏:', options);

            const result = this.gameLauncher.launch(options);
            console.log(result);

            // 发送启动参数到渲染进程，用于显示
            this.mainApp.window.webContents.send('game-launched', {
                pid: result.pid,
                launchParams: result.launchParams
            });

            return { success: true, pid: result.pid };
        } catch (error) {
            logger.error('启动游戏失败:', error);
            return { success: false, error: (error as Error).message };
        }
    }

    private async killGame(event: IpcMainInvokeEvent, pid: number): Promise<{ success: boolean; error?: string }> {
        try {
            await this.gameLauncher.kill(pid);
            return { success: true };
        } catch (error) {
            logger.error('终止游戏失败:', error);
            return { success: false, error: (error as Error).message };
        }
    }

    private async getGameStatus(event: IpcMainInvokeEvent): Promise<{ success: boolean; status?: GameStatus; lastLaunchParams?: any; error?: string }> {
        try {
            const status = await this.gameLauncher.getStatus();
            // 确保status对象包含running属性
            const formattedStatus = {
                running: status.running || false,
                pid: status.pid,
                port: status.port,
                startTime: status.startTime
            };
            
            // 获取上次启动参数
            const lastLaunchParams = this.gameLauncher.getLastLaunchParams();
            
            return { success: true, status: formattedStatus, lastLaunchParams };
        } catch (error) {
            return { success: false, error: (error as Error).message };
        }
    }

    private async getMods(event: IpcMainInvokeEvent, type: string = 'all'): Promise<{ success: boolean; mods?: any[]; error?: string }> {
        try {
            // 获取SteamWorks服务
            const steamWorksService = getSteamWorksService();

            // 获取已订阅的模组列表
            const subscribedItems = steamWorksService.getSubscribedItems();
            const mods: any[] = [];

            // 获取每个模组的详细信息
            for (const itemId of subscribedItems) {
                try {
                    const modInfo = await steamWorksService.getWorkshopItem(itemId);
                    if (modInfo) {
                        // 获取模组安装信息
                        const { size, path, timestamp } = getModInstallInfo(steamWorksService, itemId);
                        
                        // 格式化时间戳 - 优先使用本地安装时间戳
                        let formattedLastUpdated = '未知';
                        let formattedDate = '未知';
                        if (timestamp > 0) {
                            const { formattedLastUpdated: localFormatted, formattedDate: localDateFormatted } = formatTimestamp(timestamp);
                            formattedLastUpdated = localFormatted;
                            formattedDate = localDateFormatted;
                        } else {
                            // 如果没有本地时间戳，使用远程更新时间
                            const { formattedLastUpdated: remoteFormatted, formattedDate: remoteDateFormatted } = formatTimestamp(modInfo.timeUpdated);
                            formattedLastUpdated = remoteFormatted;
                            formattedDate = remoteDateFormatted;
                        }
                        
                        // 处理作者信息
                        const author = processAuthorInfo(modInfo.owner);
                        
                        // 映射模组详情
                        const modDetails = mapModDetails(itemId, modInfo, size, path, author, formattedLastUpdated, formattedDate);
                        mods.push(modDetails);
                    }
                } catch (error) {
                    logger.warn(`获取模组 ${itemId} 详情失败:`, error);
                }
            }
            
            // 根据type参数过滤模组
            if (type === 'enabled') {
                return { success: true, mods: mods.filter(mod => mod.enabled) };
            } else if (type === 'disabled') {
                return { success: true, mods: mods.filter(mod => !mod.enabled) };
            }
            return { success: true, mods: mods };
        } catch (error) {
            logger.error('获取模组列表失败:', error);
            return { success: false, error: (error as Error).message };
        }
    }

    private async installMod(event: IpcMainInvokeEvent, modId: string): Promise<{ success: boolean; error?: string }> {
        try {
            // 获取SteamWorks服务
            const steamWorksService = getSteamWorksService();

            const result = await steamWorksService.downloadWorkshopItem(modId);
            // 转换返回值结构：将message字段转换为error字段
            if (!result.success) {
                return { success: false, error: result.message };
            }
            return result;
        } catch (error) {
            logger.error('安装模组失败:', error);
            return { success: false, error: (error as Error).message };
        }
    }

    private async uninstallMod(event: IpcMainInvokeEvent, modId: string): Promise<{ success: boolean; error?: string }> {
        try {
            // 获取SteamWorks服务
            const steamWorksService = getSteamWorksService();

            const result = await steamWorksService.uninstallWorkshopItem(modId);
            // 转换返回值结构：将message字段转换为error字段
            if (!result.success) {
                return { success: false, error: result.message };
            }
            return result;
        } catch (error) {
            logger.error('卸载模组失败:', error);
            return { success: false, error: (error as Error).message };
        }
    }

    private async updateMod(event: IpcMainInvokeEvent, modId: string): Promise<{ success: boolean; error?: string }> {
        try {
            // 获取SteamWorks服务
            const steamWorksService = getSteamWorksService();

            // 检查是否需要更新
            const updateCheck = await steamWorksService.checkForUpdates(modId);
            if (updateCheck.needUpdate) { 
                const result = await steamWorksService.downloadWorkshopItem(modId);
                return result;
            } else {
                return { success: true, error: '模组已是最新版本' };
            }
        } catch (error) {
            logger.error('更新模组失败:', error);
            return { success: false, error: (error as Error).message };
        }
    }

    private async enableMod(event: IpcMainInvokeEvent, modId: string): Promise<{ success: boolean; error?: string }> {
        try {
            // 获取SteamWorks服务
            getSteamWorksService();
            
            // SteamWorksService 没有直接提供启用模组的方法
            // 启用模组通常是通过修改游戏配置文件或启动参数来实现的
            logger.info(`模组 ${modId} 已启用`);
            return { success: true, error: undefined };
        } catch (error) {
            logger.error('启用模组失败:', error);
            return { success: false, error: (error as Error).message };
        }
    }

    private async disableMod(event: IpcMainInvokeEvent, modId: string): Promise<{ success: boolean; error?: string }> {
        try {
            // 获取SteamWorks服务
            getSteamWorksService();
            
            // SteamWorksService 没有直接提供禁用模组的方法
            // 禁用模组通常是通过修改游戏配置文件或启动参数来实现的
            logger.info(`模组 ${modId} 已禁用`);
            return { success: true, error: undefined };
        } catch (error) {
            logger.error('禁用模组失败:', error);
            return { success: false, error: (error as Error).message };
        }
    }

    private async sortMods(event: IpcMainInvokeEvent, modIds: string[]): Promise<{ success: boolean; sorted?: string[]; error?: string }> {
        try {
            // WorkshopManager 不直接支持排序功能
            // 这里可以根据实际需求实现
            logger.warn('排序模组功能未实现');
            return { success: true, sorted: modIds };
        } catch (error) {
            logger.error('排序模组失败:', error);
            return { success: false, error: (error as Error).message };
        }
    }

    private async getModDetails(event: IpcMainInvokeEvent, modId: string): Promise<{ success: boolean; details?: any; error?: string }> {
        try {
            // 获取SteamWorks服务
            const steamWorksService = getSteamWorksService();

            const details = await steamWorksService.getWorkshopItem(modId);
            
            if (!details) {
                return { success: false, error: '获取模组详情失败' };
            }
            
            // 获取模组安装信息
            const { size, path, timestamp } = getModInstallInfo(steamWorksService, modId);
            
            // 格式化时间戳 - 优先使用本地安装时间戳作为本地更新时间
            let formattedLastUpdated = '未知';
            let formattedDate = '未知';
            if (timestamp > 0) {
                const { formattedLastUpdated: localFormatted, formattedDate: localDateFormatted } = formatTimestamp(timestamp);
                formattedLastUpdated = localFormatted;
                formattedDate = localDateFormatted;
            } else {
                // 如果没有本地时间戳，使用远程更新时间
                const { formattedLastUpdated: remoteFormatted, formattedDate: remoteDateFormatted } = formatTimestamp(details.timeUpdated);
                formattedLastUpdated = remoteFormatted;
                formattedDate = remoteDateFormatted;
            }
            
            // 处理作者信息
            const author = processAuthorInfo(details.owner);
            
            // 映射模组详情
            const mappedDetails = mapModDetails(modId, details, size, path, author, formattedLastUpdated, formattedDate);
            
            // 添加远程更新时间到返回结果中
            if (details.timeUpdated) {
                const { formattedLastUpdated: remoteFormatted } = formatTimestamp(details.timeUpdated);
                mappedDetails.lastUpdated = remoteFormatted;
            }
            
            return { success: true, details: mappedDetails };
        } catch (error) {
            logger.error('获取模组详情失败:', error);
            return { success: false, error: (error as Error).message };
        }
    }

    private async getModIdToNameMap(event: IpcMainInvokeEvent): Promise<{ success: boolean; map?: Record<string, string>; error?: string }> {
        try {
            const modIdToNameMap = this.gameLauncher.getLocalModIdToPathMap();
            
            // 转换Map为普通对象
            const mapObj: Record<string, string> = {};
            modIdToNameMap.forEach((value, key) => {
                mapObj[key] = value;
            });
            
            return {
                success: true,
                map: mapObj
            };
        } catch (error) {
            logger.error('获取模组ID到名称映射失败:', error);
            return { success: false, error: (error as Error).message };
        }
    }

    // 设置相关方法
    private async getConfig(event: IpcMainInvokeEvent, key: string): Promise<{ success: boolean; value: any }> {
        try {
            const value = get(key);
            return { success: true, value };
        } catch (error) {
            logger.error('获取配置失败:', error);
            return { success: false, value: undefined };
        }
    }

    private async setConfig(event: IpcMainInvokeEvent, key: string, value: any): Promise<boolean> {
        try {
            set(key, value);
            return true;
        } catch (error) {
            logger.error('设置配置失败:', error);
            return false;
        }
    }





    // Steam API相关方法
    private async getSteamServer(event: IpcMainInvokeEvent, ip: string, gamePort: number): Promise<any> {
        try {
            // 获取SteamWorks服务
            const steamWorksService = getSteamWorksService();

            const result = await steamWorksService.getSteamServer(ip, gamePort);
            return result;
        } catch (error) {
            logger.error('获取服务器信息失败:', error);
            return { success: false, error: (error as Error).message };
        }
    }



    private async validateSteamApiKey(event: IpcMainInvokeEvent): Promise<any> {
        try {
            // 获取SteamWorks服务
            const steamWorksService = getSteamWorksService();

            const isValid = await steamWorksService.validateApiKey();
            return { success: true, isValid };
        } catch (error) {
            logger.error('验证Steam API密钥失败:', error);
            return { success: false, error: (error as Error).message };
        }
    }

    // 通过地址获取服务器信息（包括模组列表）
    private async getQueryServer(event: IpcMainInvokeEvent, ip: string, queryPort: number): Promise<{ success: boolean; server?: { name: string; mods: any[] }; error?: string }> {
        try {
            logger.info(`通过地址获取服务器信息: ${ip}:${queryPort}`);
            
            // 获取Server实例（使用单例模式）并获取服务器信息
            const server = await Server.getInstance(ip, queryPort);
            await server.refreshInfo();
            
            // 获取服务器模组信息
            const mods = await server.getServerMods();
            
            return {
                success: true,
                server: {
                    name: server.getStatusSummary().name,
                    mods: mods
                }
            };
        } catch (error) {
            logger.error(`通过地址获取服务器信息失败: ${error}`);
            return {
                success: false,
                error: (error as Error).message
            };
        }
    }

    // 服务器状态相关方法
    private async getServerStatus(event: IpcMainInvokeEvent, ip: string, queryPort: number): Promise<{ name: string; status: string; ping: number; playerCount: number; maxPlayers: number; map: string; modsCount: number }> {
        try {
            logger.info(`获取服务器状态: ${ip}:${queryPort}`);
            
            // 获取Server实例（使用单例模式）并获取服务器状态
            const server = await Server.getInstance(ip, queryPort);
            await server.refreshInfo();
            const statusSummary = server.getStatusSummary();
            
            return {
                status: statusSummary.status,
                name: statusSummary.name,
                ping: statusSummary.ping,
                playerCount: statusSummary.players.current,
                maxPlayers: statusSummary.players.max,
                map: statusSummary.map,
                modsCount: statusSummary.modsCount
            };
        } catch (error) {
            logger.error(`获取服务器状态失败: ${ip}:${queryPort}`);
            return {
                status: 'offline',
                name: '',
                ping: 0,
                playerCount: 0,
                maxPlayers: 0,
                map: '',
                modsCount: 0
            };
        }
    }

}

export default IpcHandlers;
