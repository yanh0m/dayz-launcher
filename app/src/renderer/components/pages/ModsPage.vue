<template>
  <div id="mods-view" class="view" :class="{ active: isActive }">
    <div class="mods-header">
      <h2>模组管理</h2>
      <div class="mods-toolbar">
        <div class="search-box">
          <i class="fas fa-search"></i>
          <input 
            type="text" 
            id="mod-search" 
            placeholder="搜索模组..."
            v-model="searchTerm"
          />
        </div>
        <button 
          class="btn btn-primary" 
          id="install-mod-btn"
          @click="showInstallModal"
          title="安装模组"
        >
          <i class="fas fa-download"></i>
        </button>
        <button 
          class="btn btn-secondary" 
          id="refresh-mods-btn"
          @click="refresh"
        >
          <i class="fas fa-sync-alt"></i>
        </button>
      </div>
    </div>

    <div class="mods-content">
      <div class="mods-list-container">
        <div class="mods-filters-stats">
          <div class="mods-filters">
            <h4>筛选</h4>
            <div class="filter-group">
              <label class="radio">
                <input 
                  type="radio" 
                  name="mod-filter" 
                  value="all" 
                  v-model="filter"
                />
                <span>全部模组</span>
              </label>
              <label class="radio">
                <input 
                  type="radio" 
                  name="mod-filter" 
                  value="enabled"
                  v-model="filter"
                />
                <span>已启用</span>
              </label>
              <label class="radio">
                <input 
                  type="radio" 
                  name="mod-filter" 
                  value="disabled"
                  v-model="filter"
                />
                <span>已禁用</span>
              </label>
            </div>
          </div>

          <div class="mods-stats">
            <h4>统计</h4>
            <div class="stats-grid">
              <div class="stat-item">
                <span class="stat-value">{{ mods.length }}</span>
                <span class="stat-label">总数</span>
              </div>
              <div class="stat-item">
                <span class="stat-value">{{ enabledMods.size }}</span>
                <span class="stat-label">已启用</span>
              </div>
              <div class="stat-item">
                <span class="stat-value">{{ filteredMods.length }}</span>
                <span class="stat-label">筛选后</span>
              </div>
            </div>
          </div>
        </div>

        <div class="mods-list-header">
          <div class="list-controls">
            <label class="checkbox">
              <input 
                type="checkbox" 
                id="select-all-mods"
                :checked="currentMods.length > 0 && selectedMods.size === currentMods.length"
                @change="handleSelectAll"
              />
              <span>全选</span>
            </label>
            <button 
              class="btn btn-small" 
              id="enable-selected-mods"
              @click="handleEnableSelected"
              :disabled="selectedMods.size === 0"
            >
              启用选中
            </button>
            <button 
              class="btn btn-small btn-secondary" 
              id="disable-selected-mods"
              @click="handleDisableSelected"
              :disabled="selectedMods.size === 0"
            >
              禁用选中
            </button>
            <button 
              class="btn btn-small btn-danger" 
              id="uninstall-selected-mods"
              @click="handleUninstallSelected"
              :disabled="selectedMods.size === 0"
            >
              卸载选中
            </button>
            <button 
              class="btn btn-small btn-primary" 
              id="check-mod-updates"
              @click="handleCheckModUpdates"
            >
              一键检测更新
            </button>
          </div>
          <div class="sort-controls">
            <select 
              id="mod-sort"
              v-model="sortBy"
            >
              <option value="name">名称排序</option>
              <option value="size">大小排序</option>
              <option value="date">日期排序</option>
            </select>
          </div>
        </div>

        <div class="mods-list" id="mods-list">
          <template v-if="modsLoading">
            <div class="empty-state">
              <i class="fas fa-spinner fa-spin"></i>
              <p>加载中...</p>
            </div>
          </template>
          <template v-else-if="currentMods.length === 0">
            <div class="empty-state">
              <i class="fas fa-puzzle-piece"></i>
              <p>未找到模组</p>
              <button 
                class="btn btn-primary" 
                id="scan-mods-btn"
                @click="refresh"
              >
                扫描模组
              </button>
            </div>
          </template>
          <template v-else>
            <div class="mods-table-container">
              <table class="mods-table">
                <thead>
                  <tr>
                    <th class="mod-checkbox-header">
                      <input 
                        type="checkbox"
                        :checked="currentMods.length > 0 && selectedMods.size === currentMods.length"
                        @change="handleSelectAll"
                      />
                    </th>
                    <th class="mod-name-header">模组名称</th>
                    <th class="mod-id-header">ID</th>
                    <th class="mod-size-header">大小</th>
                    <th class="mod-updated-header">最后更新</th>
                    <th class="mod-enabled-header">状态</th>
                    <th class="mod-actions-header">操作</th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="mod in currentMods" :key="mod.id" class="mod-table-row">
                    <td class="mod-checkbox-cell">
                      <input 
                        type="checkbox"
                        :checked="selectedMods.has(mod.id)"
                        @change="() => handleModSelect(mod.id)"
                      />
                    </td>
                    <td class="mod-name-cell" :title="mod.description">
                      <div class="mod-name">{{ mod.name }}</div>
                      <div v-if="mod.dependencies && mod.dependencies.length > 0" class="mod-dependencies">
                        <span class="dependency-label">依赖: </span>
                        <span class="dependency-list">
                          {{ mod.dependencies.slice(0, 3).join(', ') }}
                          {{ mod.dependencies.length > 3 ? `...等${mod.dependencies.length}个` : '' }}
                        </span>
                      </div>
                    </td>
                    <td class="mod-id-cell">{{ mod.id }}</td>
                    <td class="mod-size-cell">{{ Math.round(mod.size / (1024 * 1024)) }} MB</td>
                    <td class="mod-updated-cell">{{ new Date(mod.lastUpdated || mod.date || Date.now()).toLocaleString() }}</td>
                    <td class="mod-enabled-cell">
                      <label class="toggle-switch">
                        <input 
                          type="checkbox" 
                          :checked="enabledMods.has(mod.id)"
                          @change="() => handleModToggle(mod.id)"
                        />
                        <span class="toggle-slider"></span>
                      </label>
                    </td>
                    <td class="mod-actions-cell">
                      <div class="mod-bottom-actions">
                        <a 
                          v-if="mod.workshopUrl" 
                          :href="mod.workshopUrl" 
                          target="_blank" 
                          rel="noopener noreferrer"
                          class="btn btn-small btn-secondary btn-icon btn-action"
                          title="查看模组页面"
                        >
                          <i class="fas fa-external-link-alt"></i>
                        </a>
                        <button 
                          class="btn btn-small btn-primary btn-icon btn-action"
                          @click="() => handleUpdateMod(mod)"
                          title="更新模组"
                        >
                          <i class="fas fa-sync-alt"></i>
                        </button>
                        <button 
                          class="btn btn-small btn-danger btn-icon btn-action"
                          @click="() => handleUninstallMod(mod)"
                          title="卸载模组"
                        >
                          <i class="fas fa-trash"></i>
                        </button>
                      </div>
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
          </template>
        </div>

        <div class="mods-pagination">
          <button 
            class="btn btn-small" 
            id="prev-page"
            @click="currentPage--"
            :disabled="currentPage === 1"
          >
            <i class="fas fa-chevron-left"></i>
          </button>
          <span class="page-info" id="page-info">
            第 {{ currentPage }} 页，共 {{ totalPages }} 页
          </span>
          <button 
            class="btn btn-small" 
            id="next-page"
            @click="currentPage++"
            :disabled="currentPage >= totalPages"
          >
            <i class="fas fa-chevron-right"></i>
          </button>
        </div>
      </div>
    </div>

    <!-- 安装模组模态框 -->
    <div v-if="showInstallModalVisible" class="modal-overlay">
      <div class="modal-content">
        <h3>安装模组</h3>
        <input 
          type="text" 
          v-model="installModId"
          placeholder="请输入模组ID或URL"
          @keyup.enter="handleInstallMod"
          @keyup.esc="showInstallModalVisible = false"
        />
        <div class="modal-buttons">
          <button class="btn btn-secondary" @click="showInstallModalVisible = false">取消</button>
          <button class="btn btn-primary" @click="handleInstallMod">确定</button>
        </div>
      </div>
    </div>

    <!-- 需要更新的模组弹窗 -->
    <div v-if="showUpdateModal" class="modal-overlay">
      <div class="modal-content update-modal-content">
        <div class="modal-header">
          <h3>模组更新检测结果</h3>
          <button class="modal-close-btn" @click="showUpdateModal = false">
            <i class="fas fa-times"></i>
          </button>
        </div>
        <div class="modal-body">
          <p class="update-modal-description">
            发现 <span class="update-count">{{ modsNeedingUpdate.length }}</span> 个模组需要更新
          </p>
          <div class="update-mods-table-container">
            <table class="update-mods-table">
              <thead>
                <tr>
                  <th>模组名称</th>
                  <th>ID</th>
                  <th>版本</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="mod in modsNeedingUpdate" :key="mod.id" class="update-mod-row">
                  <td class="update-mod-name">{{ mod.name }}</td>
                  <td class="update-mod-id">{{ mod.id }}</td>
                  <td class="update-mod-version">{{ mod.version || '未知' }}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>
        <div class="modal-footer">
          <button class="btn btn-secondary" @click="showUpdateModal = false">取消</button>
          <button class="btn btn-primary btn-update-all" @click="handleUpdateAllMods">
            <i class="fas fa-sync-alt"></i>
            <span>更新所有</span>
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, watch } from 'vue'

interface Mod {
  id: string;
  path: string;
  name: string;
  version: string;
  enabled: boolean;
  dependencies: string[];
  size: number;
  lastUpdated: string;
  author: string;
  description: string;
  homepage: string;
  contact: string;
  workshopUrl: string;
  date?: string; // 兼容旧字段
}

const props = defineProps<{
  isActive?: boolean;
}>();

// 状态管理
const searchTerm = ref<string>('');
const filter = ref<string>('all');
const sortBy = ref<string>('name');
const selectedMods = ref<Set<string>>(new Set());
const currentPage = ref<number>(1);
const pageSize = ref<number>(10);
const enabledMods = ref<Set<string>>(new Set());
const showInstallModalVisible = ref<boolean>(false);
const showUpdateModal = ref<boolean>(false);
const modsNeedingUpdate = ref<Mod[]>([]);
const installModId = ref<string>('');
const mods = ref<Mod[]>([]);
const modsLoading = ref<boolean>(false);

// 计算属性
const filteredMods = computed(() => {
  let result = [...mods.value];

  // 应用筛选
  if (filter.value !== 'all') {
    result = result.filter(mod => {
      if (filter.value === 'enabled') return enabledMods.value.has(mod.id);
      if (filter.value === 'disabled') return !enabledMods.value.has(mod.id);
      return true;
    });
  }

  // 应用搜索
  if (searchTerm.value) {
    const term = searchTerm.value.toLowerCase();
    result = result.filter(mod => {
      const modName = mod.name || '';
      return modName.toLowerCase().includes(term);
    });
  }

  // 应用排序
  result.sort((a, b) => {
    if (sortBy.value === 'name') {
      const aName = a.name || '';
      const bName = b.name || '';
      return aName.localeCompare(bName);
    } else if (sortBy.value === 'size') {
      const aSize = a.size || 0;
      const bSize = b.size || 0;
      return bSize - aSize; // 降序，大的在前
    } else if (sortBy.value === 'date') {
      const aDate = a.date || a.lastUpdated || 0;
      const bDate = b.date || b.lastUpdated || 0;
      return new Date(bDate).getTime() - new Date(aDate).getTime(); // 降序，新的在前
    }
    return 0;
  });

  return result;
});

const currentMods = computed(() => {
  const start = (currentPage.value - 1) * pageSize.value;
  const end = start + pageSize.value;
  return filteredMods.value.slice(start, end);
});

const totalPages = computed(() => {
  return Math.ceil(filteredMods.value.length / pageSize.value);
});

// 从URL中提取模组ID
const extractModId = (input: string): string | null => {
  // 尝试从Steam创意工坊URL中提取ID
  const urlMatch = input.match(/steamcommunity\.com\/sharedfiles\/filedetails\/\?id=(\d+)/);
  if (urlMatch && urlMatch[1]) {
    return urlMatch[1];
  }
  
  // 尝试从简短URL中提取ID
  const shortUrlMatch = input.match(/steam\.community\/sharedfiles\/filedetails\/id\/(\d+)/);
  if (shortUrlMatch && shortUrlMatch[1]) {
    return shortUrlMatch[1];
  }
  
  // 检查是否是纯数字ID
  const pureIdMatch = input.match(/^\d+$/);
  if (pureIdMatch) {
    return input;
  }
  
  return null;
};

// 获取上次启动参数
const getLastLaunchParams = async () => {
  try {
    const result = await window.api.getGameStatus();
    if (result.success && result.lastLaunchParams) {
      return result.lastLaunchParams;
    }
  } catch (error) {
    console.error('获取上次启动参数失败:', error);
  }
  return {};
};

// 刷新模组列表
const refresh = async () => {
  try {
    modsLoading.value = true;
    const result = await window.api.getMods('all');
    if (result.success) {
      mods.value = result.mods || [];
      
      // 获取上次启动参数
      const lastLaunchParams = await getLastLaunchParams();
      const lastMods = lastLaunchParams.mods || [];
      
      // 更新启用状态
      const enabledSet = new Set<string>();
      mods.value.forEach(mod => {
        // 如果模组在上次启动参数中，或者模组本身是启用状态，则启用
        if (lastMods.includes(mod.id) || mod.enabled) {
          enabledSet.add(mod.id);
        }
      });
      enabledMods.value = enabledSet;
      emit('update-status', '模组列表已刷新');
    } else {
      const errorMessage = result.error || '获取模组列表失败';
      console.error('获取模组列表失败:', errorMessage);
      emit('update-status', `获取模组列表失败: ${errorMessage}`);
    }
  } catch (error) {
    const errorMessage = (error as Error).message || '未知错误';
    console.error('获取模组列表失败:', errorMessage);
    emit('update-status', `获取模组列表失败: ${errorMessage}`);
  } finally {
    modsLoading.value = false;
  }
};

// 仅刷新模组开关状态
const refreshModStates = async () => {
  try {
    // 获取上次启动参数
    const lastLaunchParams = await getLastLaunchParams();
    const lastMods = lastLaunchParams.mods || [];
    
    // 更新启用状态
    const enabledSet = new Set<string>();
    mods.value.forEach(mod => {
      // 如果模组在上次启动参数中，或者模组本身是启用状态，则启用
      if (lastMods.includes(mod.id) || mod.enabled) {
        enabledSet.add(mod.id);
      }
    });
    enabledMods.value = enabledSet;
  } catch (error) {
    const errorMessage = (error as Error).message || '未知错误';
    console.error('刷新模组状态失败:', errorMessage);
  }
};

// 生命周期钩子
onMounted(() => {
  refresh();
});

// 处理模组选择
const handleModSelect = (modId: string) => {
  const newSelectedMods = new Set(selectedMods.value);
  if (newSelectedMods.has(modId)) {
    newSelectedMods.delete(modId);
  } else {
    newSelectedMods.add(modId);
  }
  selectedMods.value = newSelectedMods;
};

// 处理全选
const handleSelectAll = () => {
  if (selectedMods.value.size === currentMods.value.length) {
    selectedMods.value = new Set();
  } else {
    const allModIds = new Set(currentMods.value.map(mod => mod.id));
    selectedMods.value = allModIds;
  }
};

// 启用选中模组
const handleEnableSelected = async () => {
  try {
    for (const modId of selectedMods.value) {
      await window.api.enableMod(modId);
    }
    await refresh();
    selectedMods.value = new Set();
    emit('update-status', `已启用 ${selectedMods.value.size} 个模组`);
  } catch (error) {
    console.error('启用模组失败:', error);
    emit('update-status', '启用模组失败');
  }
};

// 禁用选中模组
const handleDisableSelected = async () => {
  try {
    for (const modId of selectedMods.value) {
      await window.api.disableMod(modId);
    }
    await refresh();
    selectedMods.value = new Set();
    emit('update-status', `已禁用 ${selectedMods.value.size} 个模组`);
  } catch (error) {
    console.error('禁用模组失败:', error);
    emit('update-status', '禁用模组失败');
  }
};

// 卸载选中模组
const handleUninstallSelected = async () => {
  try {
    for (const modId of selectedMods.value) {
      await window.api.uninstallMod(modId);
    }
    await refresh();
    selectedMods.value = new Set();
    emit('update-status', `已卸载 ${selectedMods.value.size} 个模组`);
  } catch (error) {
    console.error('卸载模组失败:', error);
    emit('update-status', '卸载模组失败');
  }
};

// 处理模组切换
const handleModToggle = async (modId: string) => {
  const isCurrentlyEnabled = enabledMods.value.has(modId);
  const newEnabledState = !isCurrentlyEnabled;
  
  // 更新本地启用状态
  const newEnabledSet = new Set(enabledMods.value);
  if (newEnabledState) {
    newEnabledSet.add(modId);
  } else {
    newEnabledSet.delete(modId);
  }
  enabledMods.value = newEnabledSet;
  
  // 调用 API 更新后端状态
  try {
    if (newEnabledState) {
      await window.api.enableMod(modId);
    } else {
      await window.api.disableMod(modId);
    }
  } catch (error) {
    // 如果 API 调用失败，回滚本地状态
    console.error('更新模组状态失败:', error);
    const rollbackSet = new Set(enabledMods.value);
    if (newEnabledState) {
      rollbackSet.delete(modId);
    } else {
      rollbackSet.add(modId);
    }
    enabledMods.value = rollbackSet;
    emit('update-status', '更新模组状态失败');
  }
};

// 安装模组
const handleInstallMod = async () => {
  try {
    const modId = installModId.value.trim();
    if (!modId) {
      emit('update-status', '请输入模组ID或URL');
      return;
    }

    // 提取模组ID（如果输入是URL）
    const extractedModId = extractModId(modId);
    if (!extractedModId) {
      emit('update-status', '无效的模组ID或URL，请输入正确的模组ID或Steam创意工坊URL');
      return;
    }

    showInstallModalVisible.value = false;
    emit('update-status', `正在安装模组 ${extractedModId}...`);
    const result = await window.api.installMod(extractedModId);
    if (result.success) {
      await refresh();
      emit('update-status', '模组安装成功');
    } else {
      const errorMessage = result.error || '安装失败';
      console.error('安装模组失败:', errorMessage);
      emit('update-status', `安装模组失败: ${errorMessage}`);
    }
  } catch (error) {
    const errorMessage = (error as Error).message || '未知错误';
    console.error('安装模组失败:', errorMessage);
    emit('update-status', `安装模组失败: ${errorMessage}`);
  } finally {
    installModId.value = '';
  }
};

// 更新模组
const handleUpdateMod = async (mod: Mod) => {
  try {
    emit('update-status', `正在检查模组 ${mod.name} 的更新...`);
    const result = await window.api.updateMod(mod.id);
    if (result.success) {
      if (result.error === '模组已是最新版本') {
        emit('update-status', `模组 ${mod.name} 已是最新版本`);
      } else {
        await refresh();
        emit('update-status', `模组 ${mod.name} 更新成功`);
      }
    } else {
      emit('update-status', `模组 ${mod.name} 更新失败: ${result.error || '未知错误'}`);
    }
  } catch (error) {
    const errorMessage = (error as Error).message || '未知错误';
    emit('update-status', `模组 ${mod.name} 更新失败: ${errorMessage}`);
  }
};

// 卸载模组
const handleUninstallMod = async (mod: Mod) => {
  if (confirm(`确定要卸载模组 ${mod.name} 吗？`)) {
    try {
      await window.api.uninstallMod(mod.id);
      await refresh();
      emit('update-status', `模组 ${mod.name} 卸载成功`);
    } catch (error) {
      console.error('卸载模组失败:', error);
      emit('update-status', '卸载模组失败');
    }
  }
};

// 检测模组更新
const handleCheckModUpdates = async () => {
  try {
    emit('update-status', '正在检测模组更新...');
    const modsToCheck = mods.value.filter(mod => mod.id);
    const modsNeedingUpdateList: Mod[] = [];

    for (const mod of modsToCheck) {
      try {
        // 获取模组详情，用于比较本地和远程更新时间
        const modDetailsResult = await window.api.getModDetails(mod.id);
        if (modDetailsResult.success && modDetailsResult.details) {
          // 检查是否有远程更新时间
          if (modDetailsResult.details.remoteLastUpdated) {
            // 比较本地和远程更新时间
            const localUpdateTime = new Date(mod.lastUpdated || 0);
            const remoteUpdateTime = new Date(modDetailsResult.details.remoteLastUpdated);
            
            // 如果远程更新时间晚于本地更新时间，则需要更新
            if (remoteUpdateTime > localUpdateTime) {
              modsNeedingUpdateList.push(mod);
            }
          }
        }
      } catch (error) {
        console.error(`检测模组 ${mod.id} 更新失败:`, error);
      }
    }

    if (modsNeedingUpdateList.length > 0) {
      modsNeedingUpdate.value = modsNeedingUpdateList;
      showUpdateModal.value = true;
      emit('update-status', `检测完成，发现 ${modsNeedingUpdateList.length} 个模组需要更新`);
    } else {
      emit('update-status', '检测完成，所有模组均为最新版本');
    }
  } catch (error) {
    console.error('检测模组更新失败:', error);
    emit('update-status', '检测模组更新失败');
  }
};

// 更新所有需要更新的模组
const handleUpdateAllMods = async () => {
  showUpdateModal.value = false;
  emit('update-status', '正在更新所有需要更新的模组...');
  try {
    for (const mod of modsNeedingUpdate.value) {
      try {
        await window.api.updateMod(mod.id);
      } catch (error) {
        console.error(`更新模组 ${mod.id} 失败:`, error);
      }
    }
    await refresh();
    emit('update-status', '模组更新完成');
  } catch (error) {
    console.error('更新模组失败:', error);
    emit('update-status', '更新模组失败');
  }
};

// 显示安装模组模态框
const showInstallModal = () => {
  showInstallModalVisible.value = true;
};

// 辅助函数：获取emit实例
const emit = defineEmits<{
  (e: 'update-status', message: string): void;
}>();

// 暴露方法给父组件
defineExpose({
  refreshModStates
});
</script>

<style scoped>
/* 组件级样式 */
.view {
  padding: 20px;
  height: 100%;
  overflow-y: auto;
}

.view.active {
  display: block;
}

.mods-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 20px;
  padding-bottom: 20px;
  border-bottom: 1px solid var(--border-color);
}

.mods-header h2 {
  margin: 0;
  color: var(--text-primary);
  font-size: 20px;
  font-weight: 600;
}

.mods-toolbar {
  display: flex;
  gap: 10px;
  align-items: center;
}

.search-box {
  position: relative;
  display: flex;
  align-items: center;
}

.search-box i {
  position: absolute;
  left: 10px;
  color: var(--text-secondary);
  font-size: 14px;
}

.search-box input {
  padding: 10px 10px 10px 30px;
  border: 1px solid var(--border-color);
  border-radius: var(--border-radius);
  background-color: var(--bg-tertiary);
  color: var(--text-primary);
  font-size: 14px;
  width: 200px;
}

.btn {
  padding: 8px 16px;
  border: none;
  border-radius: var(--border-radius);
  cursor: pointer;
  font-size: 14px;
  font-weight: 500;
  transition: var(--transition);
  text-decoration: none;
  white-space: nowrap;
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.btn:hover {
  opacity: 0.9;
  transform: translateY(-1px);
}

.btn:active {
  transform: translateY(0);
}

.btn-primary {
  background-color: var(--primary-color);
  color: white;
}

.btn-secondary {
  background-color: var(--bg-tertiary);
  color: var(--text-primary);
}

.btn-secondary:hover {
  background-color: var(--bg-hover);
}

.btn-danger {
  background-color: var(--danger-color);
  color: white;
}

.btn-small {
  padding: 6px 12px;
  font-size: 12px;
}

.btn i {
  font-size: 14px;
}

.mods-content {
  margin-top: 20px;
}

.mods-list-container {
  background-color: var(--bg-card);
  border-radius: var(--border-radius-lg);
  padding: 20px;
  box-shadow: var(--shadow-sm);
  border: 1px solid var(--border-color);
}

.mods-filters-stats {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 20px;
  margin-bottom: 20px; 
}

.mods-filters h4,
.mods-stats h4 {
  margin: 0 0 12px 0;
  color: var(--text-primary);
  font-size: 16px;
  font-weight: 600;
}

.filter-group {
  display: flex;
  gap: 20px;
}

.radio {
  display: flex;
  align-items: center;
  gap: 8px;
  cursor: pointer;
  font-size: 14px;
  color: var(--text-primary);
}

.radio input[type="radio"] {
  accent-color: var(--primary-color);
}

.stats-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 15px;
}

.stat-item {
  text-align: center;
  padding: 15px;
  background-color: var(--bg-tertiary);
  border-radius: var(--border-radius);
  border: 1px solid var(--border-color);
}

.stat-value {
  display: block;
  font-size: 24px;
  font-weight: bold;
  color: var(--primary-color);
  margin-bottom: 4px;
}

.stat-label {
  display: block;
  font-size: 12px;
  color: var(--text-secondary);
}

.mods-list-header {
  display: flex;
  justify-content: space-between;
  align-items: center; 
  padding-bottom: 15px;
  border-bottom: 1px solid var(--border-color);
}

.list-controls {
  display: flex;
  gap: 10px;
  align-items: center;
}

.checkbox {
  display: flex;
  align-items: center;
  gap: 8px;
  cursor: pointer;
  font-size: 14px;
  color: var(--text-primary);
}

.checkbox input[type="checkbox"] {
  accent-color: var(--primary-color);
}

.btn-small {
  padding: 6px 12px;
  font-size: 12px;
}

.btn-danger {
  background-color: var(--danger-color);
  color: white;
}

.btn-danger:hover {
  background-color: #c82333;
}

.sort-controls select {
  padding: 6px 12px;
  border: 1px solid var(--border-color);
  border-radius: var(--border-radius);
  background-color: var(--bg-tertiary);
  color: var(--text-primary);
  font-size: 14px;
}
 
.empty-state {
  text-align: center;
  padding: 60px 20px;
  color: var(--text-secondary);
}

.empty-state i {
  font-size: 48px;
  margin-bottom: 16px;
  color: var(--text-secondary);
}

.empty-state p {
  margin: 0 0 20px 0;
  font-size: 16px;
}

.mods-table-container {
  overflow-x: auto;
  margin-bottom: 20px;
}

.mods-table {
  width: 100%;
  border-collapse: collapse;
  background-color: var(--bg-tertiary);
  border-radius: var(--border-radius);
  overflow: hidden;
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.1);
}

.mods-table th,
.mods-table td {
  padding: 12px 15px;
  text-align: left;
  border-bottom: 1px solid var(--border-color);
}

.mods-table th {
  background-color: var(--bg-card);
  color: var(--text-primary);
  font-weight: 600;
  font-size: 14px;
  white-space: nowrap;
}

.mods-table tbody tr {
  transition: background-color 0.3s ease;
}

.mods-table tbody tr:hover {
  background-color: var(--bg-hover);
}

.mod-checkbox-header,
.mod-checkbox-cell {
  width: 40px;
  text-align: center;
}

.mod-name-header {
  min-width: 200px;
}

.mod-id-header {
  width: 150px;
  font-size: 12px;
}

.mod-size-header {
  width: 100px;
  text-align: right;
}

.mod-updated-header {
  width: 180px;
  font-size: 12px;
}

.mod-enabled-header {
  width: 80px;
  text-align: center;
}

.mod-actions-header {
  width: 120px;
  text-align: center;
}

.mod-name {
  font-weight: 600;
  color: var(--text-primary);
  margin-bottom: 4px;
}

.mod-version {
  font-size: 12px;
  color: var(--text-secondary);
  margin-bottom: 8px;
}

.mod-description {
  font-size: 12px;
  color: var(--text-secondary);
  margin-bottom: 8px;
  line-height: 1.4;
}

.mod-dependencies {
  font-size: 11px;
  color: var(--text-secondary);
}

.dependency-label {
  font-weight: 500;
  margin-right: 4px;
}

.mod-id-cell {
  font-size: 12px;
  color: var(--text-secondary);
}

.mod-size-cell {
  text-align: right;
  font-size: 13px;
  color: var(--text-secondary);
}

.mod-updated-cell {
  font-size: 12px;
  color: var(--text-secondary);
  white-space: nowrap;
}

.mod-enabled-cell {
  text-align: center;
}

.mod-actions-cell {
  text-align: center;
}

.toggle-switch {
  position: relative;
  display: inline-block;
  width: 44px;
  height: 22px;
}

.toggle-switch input {
  opacity: 0;
  width: 0;
  height: 0;
}

.toggle-slider {
  position: absolute;
  cursor: pointer;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  background-color: var(--border-color);
  transition: .3s ease;
  border-radius: 22px;
  box-shadow: inset 0 2px 4px rgba(0, 0, 0, 0.1);
}

.toggle-slider:before {
  position: absolute;
  content: "";
  height: 18px;
  width: 18px;
  left: 2px;
  bottom: 2px;
  background-color: white;
  transition: .3s ease;
  border-radius: 50%;
  box-shadow: 0 2px 4px rgba(0, 0, 0, 0.2);
}

input:checked + .toggle-slider {
  background-color: var(--success-color);
}

input:focus + .toggle-slider {
  box-shadow: inset 0 2px 4px rgba(0, 0, 0, 0.1), 0 0 0 2px rgba(76, 175, 80, 0.3);
}

input:checked + .toggle-slider:before {
  transform: translateX(22px);
}

/* 悬停效果 */
.toggle-switch:hover .toggle-slider {
  background-color: var(--bg-hover);
}

.toggle-switch:hover input:checked + .toggle-slider {
  background-color: #45a049;
}

.mod-bottom-actions {
  display: flex;
  gap: 6px;
  justify-content: center;
}

.btn-small {
  padding: 3px 6px;
  font-size: 11px;
  min-width: 28px;
  height: 28px;
}

.btn-icon {
  width: 28px;
  height: 28px;
  padding: 3px;
}

.btn i {
  font-size: 12px;
}

/* 操作按钮优化 */
.btn-action {
  position: relative;
  border-radius: 4px;
  transition: all 0.3s ease;
  border: none;
  display: flex;
  align-items: center;
  justify-content: center;
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.1);
}

.btn-action:hover {
  transform: translateY(-2px);
  box-shadow: 0 3px 6px rgba(0, 0, 0, 0.15);
  opacity: 1;
}

.btn-action:active {
  transform: translateY(0);
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.1);
}

/* 按钮颜色优化 */
.btn-secondary.btn-action {
  background-color: var(--bg-tertiary);
  color: var(--text-primary);
}

.btn-secondary.btn-action:hover {
  background-color: var(--bg-hover);
  color: var(--primary-color);
}

.btn-primary.btn-action {
  background-color: var(--primary-color);
  color: white;
}

.btn-primary.btn-action:hover {
  background-color: var(--bg-active);
}

.btn-danger.btn-action {
  background-color: var(--danger-color);
  color: white;
}

.btn-danger.btn-action:hover {
  background-color: #c82333;
}

/* 按钮图标大小调整 */
.btn-action i {
  font-size: 14px;
}

/* 响应式按钮调整 */
@media (max-width: 768px) {
  .btn-action {
    width: 26px;
    height: 26px;
  }
  
  .btn-action i {
    font-size: 12px;
  }
}

@media (max-width: 480px) {
  .btn-action {
    width: 24px;
    height: 24px;
  }
  
  .btn-action i {
    font-size: 11px;
  }
  
  .mod-bottom-actions {
    gap: 4px;
  }
  
  /* 更新弹窗响应式调整 */
  .update-modal-content {
    width: 95vw;
    max-height: 85vh;
  }
  
  .modal-header,
  .modal-body,
  .modal-footer {
    padding: 15px;
  }
  
  .modal-header h3 {
    font-size: 16px;
  }
  
  .update-mods-table th,
  .update-mods-table td {
    padding: 10px;
    font-size: 12px;
  }
  
  .update-mod-id {
    width: 100px;
    font-size: 11px;
  }
  
  .update-mod-version {
    width: 80px;
    font-size: 11px;
  }
  
  .btn-update-all {
    padding: 8px 16px;
    font-size: 13px;
  }
  
  .btn-update-all i {
    font-size: 14px;
  }
}

.mods-pagination {
  display: flex;
  justify-content: center;
  align-items: center;
  gap: 15px;
  /* margin-top: 20px; */
}

.page-info {
  font-size: 14px;
  color: var(--text-secondary);
}

.modal-overlay {
  position: fixed;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  background-color: rgba(0, 0, 0, 0.7);
  display: flex;
  justify-content: center;
  align-items: center;
  z-index: 1000;
}

.modal-content {
  background-color: var(--bg-card);
  border-radius: var(--border-radius-lg);
  padding: 20px;
  width: 400px;
  box-shadow: var(--shadow-lg);
  border: 1px solid var(--border-color);
}

.modal-content h3 {
  margin: 0 0 15px 0;
  color: var(--text-primary);
  font-size: 18px;
  font-weight: 600;
}

.modal-content input {
  width: 100%;
  padding: 10px;
  margin-bottom: 15px;
  border: 1px solid var(--border-color);
  border-radius: var(--border-radius);
  background-color: var(--bg-tertiary);
  color: var(--text-primary);
  font-size: 14px;
  box-sizing: border-box;
}

.modal-buttons {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}

/* 更新弹窗优化 */
.update-modal-content {
  width: 600px;
  max-width: 90vw;
  max-height: 80vh;
  display: flex;
  flex-direction: column;
  border-radius: var(--border-radius-lg);
  overflow: hidden;
  box-shadow: var(--shadow-lg);
}

.modal-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 20px;
  background-color: var(--bg-card);
  border-bottom: 1px solid var(--border-color);
}

.modal-header h3 {
  margin: 0;
  color: var(--text-primary);
  font-size: 18px;
  font-weight: 600;
}

.modal-close-btn {
  background: none;
  border: none;
  color: var(--text-secondary);
  font-size: 18px;
  cursor: pointer;
  width: 30px;
  height: 30px;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: 4px;
  transition: all 0.3s ease;
}

.modal-close-btn:hover {
  background-color: var(--bg-hover);
  color: var(--text-primary);
}

.modal-body {
  flex: 1;
  padding: 20px;
  overflow-y: auto;
}

.update-modal-description {
  margin: 0 0 20px 0;
  color: var(--text-primary);
  font-size: 16px;
}

.update-count {
  font-weight: bold;
  color: var(--primary-color);
  font-size: 18px;
}

.update-mods-table-container {
  margin: 10px 0 20px 0;
  border: 1px solid var(--border-color);
  border-radius: var(--border-radius);
  overflow: hidden;
  background-color: var(--bg-tertiary);
}

.update-mods-table {
  width: 100%;
  border-collapse: collapse;
}

.update-mods-table th,
.update-mods-table td {
  padding: 12px 15px;
  text-align: left;
  border-bottom: 1px solid var(--border-color);
}

.update-mods-table th {
  background-color: var(--bg-card);
  color: var(--text-primary);
  font-weight: 600;
  font-size: 14px;
}

.update-mods-table tbody tr {
  transition: background-color 0.3s ease;
}

.update-mods-table tbody tr:hover {
  background-color: var(--bg-hover);
}

.update-mod-name {
  font-weight: 500;
  color: var(--text-primary);
}

.update-mod-id {
  font-size: 12px;
  color: var(--text-secondary);
  width: 120px;
}

.update-mod-version {
  font-size: 12px;
  color: var(--text-secondary);
  width: 100px;
}

.modal-footer {
  display: flex;
  justify-content: flex-end;
  align-items: center;
  padding: 20px;
  background-color: var(--bg-card);
  border-top: 1px solid var(--border-color);
  gap: 10px;
}

.btn-update-all {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 10px 20px;
  font-size: 14px;
  font-weight: 600;
}

.btn-update-all i {
  font-size: 16px;
}

/* 响应式设计 */
@media (max-width: 1200px) { 
  .mods-table th,
  .mods-table td {
    padding: 10px 12px;
  }
  
  .mod-name-header {
    min-width: 150px;
  }
  
  .mod-id-header {
    width: 120px;
  }
  
  .mod-size-header {
    width: 80px;
  }
  
  .mod-updated-header {
    width: 150px;
  }
}

@media (max-width: 768px) {
  .mods-header {
    flex-direction: column;
    align-items: stretch;
    gap: 15px;
  }
  
  .mods-toolbar {
    flex-wrap: wrap;
  }
  
  .search-box input {
    width: 100%;
  }
  
  .list-controls {
    flex-wrap: wrap;
  }
  
  .mods-table th,
  .mods-table td {
    padding: 8px 10px;
    font-size: 12px;
  }
  
  .mods-table th {
    font-size: 12px;
  }
  
  .mod-name-header {
    min-width: 120px;
  }
  
  .mod-id-header {
    display: none;
  }
  
  .mod-id-cell {
    display: none;
  }
  
  .mod-updated-header {
    width: 120px;
  }
  
  .mod-updated-cell {
    font-size: 11px;
  }
  
  .btn-small {
    padding: 2px 4px;
    font-size: 10px;
    min-width: 24px;
    height: 24px;
  }
  
  .btn-icon {
    width: 24px;
    height: 24px;
    padding: 2px;
  }
  
  .btn i {
    font-size: 11px;
  }
}
</style>