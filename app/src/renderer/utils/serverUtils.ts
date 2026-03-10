// 服务器相关工具函数

// 格式化时间函数
export const formatTime = (timestamp: any): string => {
  if (!timestamp) return '未知';
  const date = new Date(timestamp);
  if (isNaN(date.getTime())) return '未知';
  return date.toLocaleString('zh-CN', {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit'
  });
};

// 获取服务器模组信息
export const getServerModsInfo = async (server: any) => {
  try {
    // 使用本地存储的addr值获取服务器信息，包括模组列表
    const result = await window.api.getQueryServer(server.ip, server.queryPort);
    
    if (!result.success || !result.server) {
      throw new Error(result.error || 'Failed to get server information');
    }

    // 获取本地模组列表
    const localModsResult = await window.api.getMods();
    const localMods = localModsResult.success && localModsResult.mods ? localModsResult.mods : [];
    const localModIds = new Set(localMods.map((mod: any) => mod.id));

    // 获取模组ID到名称的映射
    const modIdToNameResult = await window.api.getModIdToNameMap();
    const modIdToNameMap = modIdToNameResult.success && modIdToNameResult.map ? modIdToNameResult.map : {};

    // 转换模组信息
    const mods = (result.server.mods || []).map(async (mod: any) => {
      // 通过SteamWorks获取模组详细信息
      const modDetails = await window.api.getModDetails(mod.workshopId.toString());
      
      // 判断模组是否安装
      const modId = mod.workshopId.toString();
      const isInstalled = localModIds.has(modId) || !!modIdToNameMap[modId];

      // 判断模组是否需要更新
      let needsUpdate = false;
      let localUpdateTime = '未知';
      let remoteUpdateTime = '未知';

      if (modDetails.success && modDetails.details) {
        // 使用远程更新时间（从remoteLastUpdated字段获取）
        if (modDetails.details.remoteLastUpdated) {
          remoteUpdateTime = formatTime(modDetails.details.remoteLastUpdated);
        } else {
          // 后备方案：使用lastUpdated字段
          remoteUpdateTime = formatTime(modDetails.details.lastUpdated);
        }
        
        // 查找本地模组信息
        const localMod = localMods.find((m: any) => m.id === modId);
        if (localMod && localMod.lastUpdated) {
          localUpdateTime = formatTime(localMod.lastUpdated);
          
          // 比较更新时间
          const localDate = new Date(localMod.lastUpdated);
          // 使用远程更新时间进行比较
          const remoteDateStr = modDetails.details.remoteLastUpdated || modDetails.details.lastUpdated;
          const remoteDate = new Date(remoteDateStr);
          needsUpdate = remoteDate > localDate;
        } else {
          localUpdateTime = '未知';
          needsUpdate = true;
        }
      } else {
        localUpdateTime = '未知';
        remoteUpdateTime = '未知';
        needsUpdate = false;
      }
      
      return {
        id: modId,
        name: mod.title || `Mod ${modId}`,
        description: modDetails.success && modDetails.details ? modDetails.details.description : '',
        size: modDetails.success && modDetails.details ? modDetails.details.size : 0,
        localUpdateTime,
        remoteUpdateTime,
        required: true,
        isInstalled,
        needsUpdate
      };
    });

    // 等待所有模组详情获取完成
    const resolvedMods = await Promise.all(mods);

    return {
      serverName: result.server.name || server.name,
      serverAddress: server.ip,
      serverPort: server.gamePort,
      mods: resolvedMods,
      totalMods: resolvedMods.length,
      requiredMods: resolvedMods.length
    };
  } catch (error) {
    console.error('Error getting server mods info:', error);
    // 如果获取失败，返回空模组列表
    return {
      serverName: server.name,
      serverAddress: server.ip,
      serverPort: server.gamePort,
      mods: [],
      totalMods: 0,
      requiredMods: 0
    };
  }
};

// 处理一键安装/更新所有模组
export const handleOneClickAction = async (serverModsInfo: any, selectedServer: any, updateStatus: (message: string) => void) => {
  if (!serverModsInfo || serverModsInfo.mods.length === 0) return;

  try {
    updateStatus('正在检查并处理所有模组...');

    const modsToProcess = serverModsInfo.mods.filter((mod: any) => !mod.isInstalled || mod.needsUpdate);
    
    if (modsToProcess.length === 0) {
      updateStatus('所有模组已安装且无需更新');
      return;
    }

    updateStatus(`发现 ${modsToProcess.length} 个模组需要处理`);

    let processedCount = 0;
    let successCount = 0;

    for (const mod of modsToProcess) {
      try {
        if (!mod.isInstalled) {
          updateStatus(`正在安装模组 ${mod.name}...`);
          const installResult = await window.api.installMod(mod.id);
          if (installResult.success) {
            successCount++;
            updateStatus(`模组 ${mod.name} 安装成功`);
          } else {
            updateStatus(`模组 ${mod.name} 安装失败: ${installResult.error}`);
          }
        } else if (mod.needsUpdate) {
          updateStatus(`正在更新模组 ${mod.name}...`);
          const updateResult = await window.api.updateMod(mod.id);
          if (updateResult.success) {
            successCount++;
            updateStatus(`模组 ${mod.name} 更新成功`);
          } else {
            updateStatus(`模组 ${mod.name} 更新失败: ${updateResult.error}`);
          }
        }
        processedCount++;
      } catch (error) {
        updateStatus(`处理模组 ${mod.name} 时出错: ${error.message}`);
        processedCount++;
      }
    }

    updateStatus(`一键操作完成: 成功 ${successCount}/${processedCount} 个模组`);
  } catch (error) {
    updateStatus(`一键操作失败: ${error.message}`);
  }
};

// 处理安装模组
export const handleInstallMod = async (modId: string, selectedServer: any, updateStatus: (message: string) => void, getServerModsInfo: Function, setServerModsInfo: Function) => {
  try {
    updateStatus(`正在安装模组: ${modId}`);
    const result = await window.api.installMod(modId);
    if (result.success) {
      updateStatus(`模组 ${modId} 安装成功`);
      // 重新获取服务器模组信息，更新状态
      if (selectedServer) {
        const modsInfo = await getServerModsInfo(selectedServer);
        setServerModsInfo(modsInfo);
      }
    } else {
      updateStatus(`安装失败: ${result.error}`);
    }
  } catch (error) {
    updateStatus(`安装失败: ${error.message}`);
  }
};

// 处理更新模组
export const handleUpdateMod = async (modId: string, selectedServer: any, updateStatus: (message: string) => void, getServerModsInfo: Function, setServerModsInfo: Function) => {
  try {
    updateStatus(`正在更新模组: ${modId}`);
    const result = await window.api.updateMod(modId);
    if (result.success) {
      updateStatus(`模组 ${modId} 更新成功`);
      // 重新获取服务器模组信息，更新状态
      if (selectedServer) {
        const modsInfo = await getServerModsInfo(selectedServer);
        setServerModsInfo(modsInfo);
      }
    } else {
      updateStatus(`更新失败: ${result.error}`);
    }
  } catch (error) {
    updateStatus(`更新失败: ${error.message}`);
  }
};
