// 声明全局命名空间
declare namespace NodeJS {
    interface Global {
    }
}

// 声明全局 Window 扩展
declare interface Window {
    DayZLauncher?: any;
    ModsManager?: any; 
    electron?: {
        minimizeWindow: () => void;
        maximizeWindow: () => void;
        hideWindow: () => void;
        closeWindow: () => void;
    };
}
