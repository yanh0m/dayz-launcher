import { readFile } from 'fs/promises';
import { readFileSync } from 'fs';

// -------------------- 通用类型定义 --------------------
export interface CppConfigData {
  [key: string]: string;
}
export type MetaCppData = CppConfigData;
export type ModCppData = CppConfigData;

// ACF 嵌套对象：值可以是字符串或另一个 ACF 对象
export interface AcfObject {
  [key: string]: string | AcfObject;
}

// -------------------- meta.cpp / mod.cpp 解析 --------------------
function parseCppConfig(content: string): CppConfigData {
  const lines = content.split(/\r?\n/);
  const result: CppConfigData = {};

  for (let line of lines) {
    line = line.trim();
    if (line === '' || line.startsWith('//') || line.startsWith('#')) continue;

    const eqIndex = line.indexOf('=');
    if (eqIndex === -1) {
      console.warn(`Skipping line without '=': ${line}`);
      continue;
    }

    const key = line.substring(0, eqIndex).trim();
    let value = line.substring(eqIndex + 1).trim();

    const semicolonIndex = value.indexOf(';');
    if (semicolonIndex !== -1) value = value.substring(0, semicolonIndex).trim();

    if (value.startsWith('"') && value.endsWith('"')) value = value.slice(1, -1);

    result[key] = value;
  }
  return result;
}

export async function parseMetaCpp(filePath: string): Promise<MetaCppData> {
  try {
    const content = await readFile(filePath, 'utf8');
    return parseCppConfig(content);
  } catch (error) {
    throw new Error(`Failed to parse meta.cpp: ${error.message}`);
  }
}
export function parseMetaCppSync(filePath: string): MetaCppData {
  try {
    const content = readFileSync(filePath, 'utf8');
    return parseCppConfig(content);
  } catch (error) {
    throw new Error(`Failed to parse meta.cpp: ${error.message}`);
  }
}

export async function parseModCpp(filePath: string): Promise<ModCppData> {
  try {
    const content = await readFile(filePath, 'utf8');
    return parseCppConfig(content);
  } catch (error) {
    throw new Error(`Failed to parse mod.cpp: ${error.message}`);
  }
}
export function parseModCppSync(filePath: string): ModCppData {
  try {
    const content = readFileSync(filePath, 'utf8');
    return parseCppConfig(content);
  } catch (error) {
    throw new Error(`Failed to parse mod.cpp: ${error.message}`);
  }
}

// -------------------- ACF 文件解析 --------------------
/**
 * 将 ACF 文件内容解析为嵌套对象
 * 支持 KeyValues 格式：
 *   "key" "value"
 *   "key" { ... }
 */
function parseAcfContent(content: string): AcfObject {
  const lines = content.split(/\r?\n/).map(l => l.trim()).filter(l => l !== '');
  const root: AcfObject = {};
  const stack: AcfObject[] = [root];
  let current = root;
  let pendingKey: string | null = null;

  for (const line of lines) {
    if (line === '{') {
      if (pendingKey === null) throw new Error('Unexpected "{" without a key');
      const newObj: AcfObject = {};
      current[pendingKey] = newObj;
      stack.push(newObj);
      current = newObj;
      pendingKey = null;
      continue;
    }

    if (line === '}') {
      stack.pop();
      if (stack.length === 0) throw new Error('Unbalanced "}"');
      current = stack[stack.length - 1];
      pendingKey = null; // 父块没有等待中的键
      continue;
    }

    // 处理键值对或单独的键
    if (line.startsWith('"')) {
      // 匹配 "key" "value"
      const kvMatch = line.match(/^"([^"]+)"\s+"([^"]*)"$/);
      if (kvMatch) {
        const [, key, value] = kvMatch;
        current[key] = value;
        pendingKey = null;
        continue;
      }

      // 匹配单独的 "key"（下一行应该是 {）
      const keyMatch = line.match(/^"([^"]+)"$/);
      if (keyMatch) {
        pendingKey = keyMatch[1];
        continue;
      }
    }

    throw new Error(`Invalid ACF line: ${line}`);
  }

  if (stack.length !== 1) throw new Error('Unclosed brace(s) in ACF file');
  return root;
}

/**
 * 异步解析 acf 文件
 * @param filePath acf 文件路径
 * @returns 解析后的嵌套对象
 */
export async function parseAcf(filePath: string): Promise<AcfObject> {
  try {
    const content = await readFile(filePath, 'utf8');
    return parseAcfContent(content);
  } catch (error) {
    throw new Error(`Failed to parse acf file: ${error.message}`);
  }
}

/**
 * 同步解析 acf 文件
 */
export function parseAcfSync(filePath: string): AcfObject {
  try {
    const content = readFileSync(filePath, 'utf8');
    return parseAcfContent(content);
  } catch (error) {
    throw new Error(`Failed to parse acf file: ${error.message}`);
  }
}