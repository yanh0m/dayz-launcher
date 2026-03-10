import { app, BrowserWindow, ipcMain, shell, dialog } from 'electron';
import path from 'path'; 

// 解决 undici 库的兼容性问题
if (typeof File === 'undefined') {
    global.File = class File {
        constructor(blobParts: any, filename: string, options?: any) {
            this.blobParts = blobParts;
            this.filename = filename;
            this.options = options;
            this.lastModified = Date.now();
            this.name = filename;
            this.webkitRelativePath = '';
            this.path = '';
            this.size = 0;
            this.type = '';
        }
        blobParts: any;
        filename: string;
        options?: any;
        lastModified: number;
        name: string;
        webkitRelativePath: string;
        path: string;
        size: number;
        type: string;
        arrayBuffer(): Promise<ArrayBuffer> {
            return Promise.resolve(new ArrayBuffer(0));
        }
        slice(): Blob {
            return new Blob();
        }
        stream(): any {
            return new ReadableStream();
        }
        text(): Promise<string> {
            return Promise.resolve('');
        }
        bytes(): Promise<any> {
            return Promise.resolve(new Uint8Array(0));
        }
    };
}

import SteamWorksService from '../services/SteamWorks';
import GameLauncher from '../services/GameLauncher';
import logger from '../utils/logger';
import IpcHandlers from './bridge';
import { get, set } from '../utils/config';

interface WindowBounds {
    width: number;
    height: number;
    x?: number;
    y?: number;
}

class Main {
    public window: BrowserWindow | null = null;
    public gameLauncher?: GameLauncher;
    private isQuitting: boolean = false;

    constructor() {
        this.init();
    }

    private init(): void {
        app.whenReady().then(async () => {
            try {
                // 初始化SteamWorks服务
                const steamWorksService = SteamWorksService.getInstance();
                const steamWorksInitialized = steamWorksService.initialize();
                
                // 检查Steam是否启动
                if (!steamWorksInitialized) {
                    dialog.showMessageBox({
                        type: 'warning',
                        title: 'Steam 未启动',
                        message: '启动器需要 Steam 运行才能正常工作',
                        detail: '请启动 Steam 后再运行启动器',
                        buttons: ['关闭启动器'],
                        defaultId: 0
                    });
                    app.quit();
                } else {
                    this.createWindow();
                }
            } catch (error) {
                logger.error('初始化失败:', error);
                app.quit();
            }
        });

        app.on('window-all-closed', () => {
            if (process.platform !== 'darwin') {
                app.quit();
            }
        });

        app.on('activate', () => {
            if (BrowserWindow.getAllWindows().length === 0) {
                this.createWindow();
            }
        });

        app.on('before-quit', () => {
            this.isQuitting = true;
        });
    }

    private createWindow(): void {
        // 直接从配置中获取窗口配置
        const windowConfig = get<WindowBounds>('window') || { width: 1200, height: 800 };
        const { width, height } = windowConfig;

        this.window = new BrowserWindow({
            width,
            height,
            minWidth: 800,
            minHeight: 600,
            show: false,
            frame: false,
            titleBarStyle: 'default',
            webPreferences: {
                nodeIntegration: false,
                contextIsolation: true,
                preload: path.join(__dirname, 'preload.js')
            },
            icon: path.join(__dirname, '..', '..', 'assets', 'icon.png')
        });

        // 注册 IPC 处理器
        if (IpcHandlers) {
            IpcHandlers.register(ipcMain, this);
        }

        // 窗口控制IPC事件
        ipcMain.on('minimize-window', () => {
            this.window?.minimize();
        });

        ipcMain.on('maximize-window', () => {
            if (this.window?.isMaximized()) {
                this.window?.unmaximize();
            } else {
                this.window?.maximize();
            }
        });

        ipcMain.on('hide-window', () => {
            this.window?.hide();
        });

        ipcMain.on('close-window', () => {
            this.isQuitting = true;
            app.quit();
        });

        // 加载应用
        // 使用绝对路径确保正确加载HTML文件
        const startUrl = `file://${path.join(__dirname, '..', 'renderer', 'index.html')}`;

        this.window.loadURL(startUrl);

        if (process.env.NODE_ENV === 'development') {
            this.window.webContents.openDevTools();
        }

        // 事件监听
        this.window.on('ready-to-show', () => {
            this.window?.show();
            this.window?.focus();
        });

        // 监听F12键打开开发者工具
        this.window.webContents.on('before-input-event', (event, input) => {
            if (input.key === 'F12' || (input.key === 'I' && input.control && input.shift)) {
                event.preventDefault();
                this.window?.webContents.toggleDevTools();
            }
        });

        this.window.on('close', (event) => {
            if (!this.isQuitting && get('launcher.minimizeToTray')) {
                event.preventDefault();
                this.window?.hide();
            }
        });




    }




}

// 启动应用
try {
  new Main();
} catch (error) {
  console.error('应用启动失败:', error);
  app.quit();
}
