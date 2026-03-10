import winston from 'winston';
import path from 'path';
import fs from 'fs';

// 确保日志目录存在
const logDir = path.join(process.cwd(), 'logs');
if (!fs.existsSync(logDir)) {
    fs.mkdirSync(logDir, { recursive: true });
}

const logger = winston.createLogger({
    level: 'debug', // 始终使用 debug 级别，确保所有调试信息都能显示
    format: winston.format.combine(
        winston.format.timestamp({
            format: 'YYYY-MM-DD HH:mm:ss'
        }),
        winston.format.errors({ stack: true }),
        winston.format.splat(),
        winston.format.printf(({ timestamp, level, message, ...meta }) => {
            const metaStr = Object.keys(meta).length ? JSON.stringify(meta, null, 2) : '';
            return `${timestamp} [${level}]: ${message} ${metaStr}`;
        })
    ),
    transports: [
        // 控制台输出
        new winston.transports.Console({
            format: winston.format.combine(
                winston.format.colorize(),
                winston.format.timestamp({
                    format: 'YYYY-MM-DD HH:mm:ss'
                }),
                winston.format.printf(({ timestamp, level, message, ...meta }) => {
                    // 确保正确处理中文字符
                    const msg = message;
                    const metaStr = Object.keys(meta).length ?
                        Object.keys(meta).map(key => {
                            const value = meta[key];
                            // 如果meta值是对象或数组，转换为字符串
                            const displayValue = typeof value === 'object' ? JSON.stringify(value) : String(value);
                            return `${key}=${displayValue}`;
                        }).join(' ') : '';
                    return `${timestamp} [${level}]: ${msg}${metaStr ? ' ' + metaStr : ''}`;
                })
            ),
            handleExceptions: true,
            handleRejections: true
        }),
        // 文件输出
        new winston.transports.File({
            filename: path.join(logDir, 'error.log'),
            level: 'error',
            maxsize: 5242880, // 5MB
            maxFiles: 5
        }),
        new winston.transports.File({
            filename: path.join(logDir, 'combined.log'),
            maxsize: 5242880, // 5MB
            maxFiles: 5
        })
    ]
});

// 扩展Logger类型声明
declare module 'winston' {
    interface Logger {
        getLogPath: () => string;
    }
}

// 获取日志文件路径
logger.getLogPath = () => logDir;

export default logger;
