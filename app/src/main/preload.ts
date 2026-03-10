import { contextBridge, ipcRenderer } from 'electron';
import type { Mod, LaunchOptions } from '../types';

// 定义API接口
interface Api {
    // 游戏启动相关
    launchGame: (options: LaunchOptions) => Promise<{ success: boolean; error?: string }>;
    killGame: (pid: number) => Promise<boolean>;
    getGameStatus: () => Promise<{ isRunning: boolean; pid?: number; startTime?: number }>;

    // 模组管理相关
    getMods: (type?: string) => Promise<Mod[]>;
    installMod: (modId: string) => Promise<{ success: boolean; error?: string }>;
    uninstallMod: (modId: string) => Promise<{ success: boolean; error?: string }>;
    updateMod: (modId: string) => Promise<{ success: boolean; error?: string }>;
    enableMod: (modId: string) => Promise<{ success: boolean; error?: string }>;
    disableMod: (modId: string) => Promise<{ success: boolean; error?: string }>;
    sortMods: (modIds: string[]) => Promise<boolean>;
    getModDetails: (modId: string) => Promise<Mod | null>;
    getModIdToNameMap: () => Promise<{ success: boolean; map?: Record<string, string>; error?: string }>;

    // 设置相关
    getConfig: <T>(key: string) => Promise<{ success: boolean; value: T }>;
    setConfig: <T>(key: string, value: T) => Promise<boolean>;



    // Steam API相关
    getSteamServer: (ip: string, gamePort: number) => Promise<any>;
    getQueryServer: (ip: string, queryPort: number) => Promise<any>;

    validateSteamApiKey: () => Promise<any>;
    getServerStatus: (ip: string, queryPort: number) => Promise<{ status: string; name: string; ping: number; playerCount: number; maxPlayers: number; map: string }>;

    // 事件监听
    onModInstallProgress: (callback: (data: { modId: string; progress: number; status: string }) => void) => void;
    onModUpdateProgress: (callback: (data: { modId: string; progress: number }) => void) => void;
    onGameLaunched: (callback: (data: { success: boolean; error?: string; pid?: number }) => void) => void;

    // 移除事件监听
    removeModInstallProgress: () => void;
    removeModUpdateProgress: () => void;
    removeGameLaunched: () => void;
}

// 定义electron接口
interface ElectronAPI {
    minimizeWindow: () => void;
    maximizeWindow: () => void;
    hideWindow: () => void;
    closeWindow: () => void;
}

// 暴露安全的API给渲染进程
contextBridge.exposeInMainWorld('api', {
    // 游戏启动相关
    launchGame: (options) => ipcRenderer.invoke('launch-game', options),
    killGame: (pid) => ipcRenderer.invoke('kill-game', pid),
    getGameStatus: () => ipcRenderer.invoke('get-game-status'),

    // 模组管理相关
    getMods: (type) => ipcRenderer.invoke('get-mods', type),
    installMod: (modId) => ipcRenderer.invoke('install-mod', modId),
    uninstallMod: (modId) => ipcRenderer.invoke('uninstall-mod', modId),
    updateMod: (modId) => ipcRenderer.invoke('update-mod', modId),
    enableMod: (modId) => ipcRenderer.invoke('enable-mod', modId),
    disableMod: (modId) => ipcRenderer.invoke('disable-mod', modId),
    sortMods: (modIds) => ipcRenderer.invoke('sort-mods', modIds),
    getModDetails: (modId) => ipcRenderer.invoke('get-mod-details', modId),
    getModIdToNameMap: () => ipcRenderer.invoke('get-mod-id-to-name-map'),

    // 事件监听
    onModInstallProgress: (callback) => {
        ipcRenderer.on('mod-install-progress', (event, data) => callback(data));
    },
    onModUpdateProgress: (callback) => {
        ipcRenderer.on('mod-update-progress', (event, data) => callback(data));
    },
    onGameLaunched: (callback) => {
        ipcRenderer.on('game-launched', (event, data) => callback(data));
    },

    // 设置相关
    getConfig: (key) => ipcRenderer.invoke('get-config', key),
    setConfig: (key, value) => ipcRenderer.invoke('set-config', key, value),



    // Steam API相关
    getSteamServer: (ip, gamePort) => ipcRenderer.invoke('get-server-info', ip, gamePort),
    getQueryServer: (ip,queryPort) => ipcRenderer.invoke('get-server-info-by-addr', ip,queryPort),

    validateSteamApiKey: () => ipcRenderer.invoke('validate-steam-api-key'),
    getServerStatus: (ip, queryPort) => ipcRenderer.invoke('get-server-status', ip, queryPort),

    // 移除事件监听
    removeModInstallProgress: () => {
        ipcRenderer.removeAllListeners('mod-install-progress');
    },
    removeModUpdateProgress: () => {
        ipcRenderer.removeAllListeners('mod-update-progress');
    },
    removeGameLaunched: () => {
        ipcRenderer.removeAllListeners('game-launched');
    }
} as Api);

// 暴露窗口控制API
contextBridge.exposeInMainWorld('electron', {
    minimizeWindow: () => ipcRenderer.send('minimize-window'),
    maximizeWindow: () => ipcRenderer.send('maximize-window'),
    hideWindow: () => ipcRenderer.send('hide-window'),
    closeWindow: () => ipcRenderer.send('close-window')
} as ElectronAPI);

