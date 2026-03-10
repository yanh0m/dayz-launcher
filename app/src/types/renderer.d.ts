// 渲染进程全局类型声明

declare interface Window {
    // API接口
    api: {
        getConfig: <T = any>(key: string) => Promise<{ success: boolean; value: T }>;
        setConfig: (key: string, value: any) => Promise<boolean>; 

        showInputDialog: (options: { title: string; message: string; defaultValue: string }) => Promise<{ success: boolean; value?: string }>;
        getMods: (type?: string) => Promise<{ success: boolean; mods?: any[]; error?: string }>;
        installMod: (modId: string) => Promise<{ success: boolean; error?: string }>;
        uninstallMod: (modId: string) => Promise<{ success: boolean; error?: string }>;
        updateMod: (modId: string) => Promise<{ success: boolean; error?: string }>;
        enableMod: (modId: string) => Promise<{ success: boolean; error?: string }>;
        disableMod: (modId: string) => Promise<{ success: boolean; error?: string }>;
        sortMods: (modIds: string[]) => Promise<{ success: boolean; sorted?: string[]; error?: string }>;
        getModDetails: (modId: string) => Promise<{ success: boolean; details?: any; error?: string }>;
        getModIdToNameMap: () => Promise<{ success: boolean; map?: Record<string, string>; error?: string }>;
        launchGame: (options: any) => Promise<{ success: boolean; pid?: number; error?: string }>;
        killGame: (pid: number) => Promise<boolean>;
        getGameStatus: () => Promise<{ success: boolean; status?: any; lastLaunchParams?: any; error?: string }>;
        launchSteam: () => Promise<{ success: boolean; error?: string }>;
        // Steam API相关
        getSteamServer: (ip: string, gamePort: number) => Promise<any>;
        getQueryServer: (ip: string, queryPort: number) => Promise<any>;

        validateSteamApiKey: () => Promise<any>;
        getServerStatus: (ip: string, queryPort: number) => Promise<{ status: string; name: string; ping: number; playerCount: number; maxPlayers: number; map: string; modsCount: number }>;
        // 事件监听
        onModInstallProgress: (callback: (data: { modId: string; progress: number }) => void) => void;
        onModUpdateProgress: (callback: (data: { modId: string; progress: number }) => void) => void;
        onGameLaunched: (callback: (data: { success: boolean; pid?: number }) => void) => void;
        removeModInstallProgress: () => void;
        removeModUpdateProgress: () => void;
        removeGameLaunched: () => void;
    };
}
