<template>
  <div id="home-view" class="view" :class="{ active: isActive }">
    <div class="quick-launch">
      <h2>快速启动</h2>
      <div class="launch-controls">
        <div class="mod-selector">
          <select 
            id="server-select"
            v-model="selectedServerId"
          >
            <option value="">选择服务器...</option>
            <option v-for="server in servers" :key="server.id" :value="server.id">
              {{ server.name }} ({{ server.ip }}:{{ server.port }})
            </option>
          </select>
          <button 
            id="manage-servers" 
            class="icon-btn small"
            @click="$emit('switch-view', 'servers')"
          >
            <i class="fas fa-server"></i>
          </button>
        </div>
        <div class="launch-options">
          <label class="checkbox">
            <input 
              type="checkbox" 
              id="windowed-mode"
              v-model="isWindowed"
            />
            <span>窗口模式</span>
          </label>
          <label class="checkbox">
            <input 
              type="checkbox" 
              id="skip-intro" 
              v-model="skipIntro"
            />
            <span>跳过启动画面</span>
          </label>
          <label class="checkbox">
            <input 
              type="checkbox" 
              id="no-pause" 
              v-model="noPause"
            />
            <span>后台运行</span>
          </label>
        </div>
        <div class="launch-buttons">
          <button 
            id="launch-btn" 
            class="btn btn-primary"
            @click="handleLaunchGame"
          >
            <i class="fas fa-rocket"></i>
            <span>启动游戏</span>
          </button>
        </div>
      </div>
    </div>

    <div class="dashboard">
      <div class="dashboard-grid">
        <!-- 游戏状态 -->
        <div class="dashboard-card">
          <h3>游戏状态</h3>
          <div class="game-status" id="game-status">
            <div class="status-icon">
              <i 
                :class="
                  gameStatus === 'running' 
                    ? 'fas fa-check-circle' 
                    : gameStatus === 'error' 
                    ? 'fas fa-exclamation-circle' 
                    : 'fas fa-times-circle'
                "
              ></i>
            </div>
            <div class="status-info">
              <span class="status-title">
                {{ gameStatus === 'running' ? '运行中' : gameStatus === 'error' ? '启动失败' : '未运行' }}
              </span>
              <span class="status-desc">
                {{ gameStatus === 'running' ? 'DayZ 正在运行' : 'DayZ 未启动' }}
              </span>
            </div>
          </div>
        </div>

        <!-- 模组概览 -->
        <div class="dashboard-card">
          <h3>模组概览</h3>
          <div class="mods-overview" id="mods-overview">
            <div class="mods-count">
              <span class="count-number">{{ modsCount }}</span>
              <span class="count-label">已安装模组</span>
            </div>
            <div class="mods-actions">
              <button 
                class="btn btn-small" 
                id="enable-all-mods"
                @click="handleEnableAllMods"
              >
                启用全部
              </button>
              <button 
                class="btn btn-small btn-secondary" 
                id="disable-all-mods"
                @click="handleDisableAllMods"
              >
                禁用全部
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- 服务器模组配置弹窗 -->
    <ServerModsModal
      :is-open="showModsModal"
      :server-mods-info="serverModsInfo"
      :selected-server="selectedServer"
      :selected-mods="selectedMods"
      @close="handleCloseModsModal"
      @connect="handleConnectConfirm"
      @mod-toggle="handleModToggle"
      @select-all-mods="handleSelectAllMods"
      @update-status="$emit('update-status', $event)"
    />

    <!-- 全局遮罩层 -->
    <div v-if="isLoadingGlobal" class="global-overlay">
      <div class="overlay-content">
        <i class="fas fa-spinner fa-spin"></i>
        <span>处理中...</span>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue'
import ServerModsModal from '../common/ServerModsModal.vue'
import { getServerModsInfo } from '../../utils/serverUtils'

interface Server {
  id: string;
  name: string;
  ip: string;
  port: string;
  password?: string;
  playerName?: string;
}

interface ServerModsInfo {
  serverName: string;
  serverAddress: string;
  serverPort: string;
  mods: Array<{
    id: string;
    name: string;
    description: string;
    size: number;
    localUpdateTime: string;
    remoteUpdateTime: string;
    required: boolean;
    isInstalled: boolean;
    needsUpdate: boolean;
  }>;
  totalMods: number;
  requiredMods: number;
}

const props = defineProps<{
  gameStatus: 'running' | 'stopped' | 'error';
  isActive?: boolean;
}>();

// 辅助函数：获取emit实例
const emit = defineEmits<{
  (e: 'update-status', message: string): void;
  (e: 'update-game-status', status: 'running' | 'stopped' | 'error', pid?: number): void;
  (e: 'switch-view', view: string): void;
}>();



// 状态管理
const modsCount = ref<number>(0);
const isWindowed = ref<boolean>(false);
const skipIntro = ref<boolean>(true);
const noPause = ref<boolean>(true);
const servers = ref<Server[]>([]);
const selectedServerId = ref<string>('');
const showModsModal = ref(false);
const serverModsInfo = ref<ServerModsInfo | null>(null);
const selectedServer = ref<Server | null>(null);
const selectedMods = ref<string[]>([]);
const isLoadingMods = ref(false);
const isLoadingGlobal = ref(false);
const mods = ref<any[]>([]);

// 生命周期钩子
onMounted(() => {
  loadServers();
  fetchMods();
});

// 从本地存储加载服务器列表
const loadServers = () => {
  try {
    const savedServers = localStorage.getItem('dayzServers');
    if (savedServers) {
      servers.value = JSON.parse(savedServers);
    }
  } catch (error) {
    console.error('加载服务器列表失败:', error);
  }
};

// 获取模组列表
const fetchMods = async () => {
  try {
    const result = await window.api.getMods('all');
    if (result.success) {
      mods.value = result.mods || [];
      modsCount.value = mods.value.length;
    }
  } catch (error) {
    console.error('获取模组列表失败:', error);
  }
};

// 启动游戏
const handleLaunchGame = async () => {
  // 检查游戏是否已经在运行
  const gameStatus = await window.api.getGameStatus();
  if (gameStatus.status.running) {
    emit('update-status', '游戏已经在运行中 (PID: ' + gameStatus.status.pid + ')');
    return;
  }
  // 如果选择了服务器，显示模组弹窗
  if (selectedServerId.value) {
    const server = servers.value.find(s => s.id === selectedServerId.value);
    if (server) {
      try {
        isLoadingGlobal.value = true;
        isLoadingMods.value = true;
        emit('update-status', `正在获取服务器模组信息: ${server.name}`);

        // 获取服务器模组信息
        const modsInfo = await getServerModsInfo(server);
        serverModsInfo.value = modsInfo;
        selectedServer.value = server;
        
        // 初始化selectedMods，默认选择所有必装模组
        const requiredMods = modsInfo.mods.filter((mod: any) => mod.required).map((mod: any) => mod.id);
        selectedMods.value = requiredMods;
        
        showModsModal.value = true;
        emit('update-status', '');
      } catch (error) {
        emit('update-status', `获取服务器信息失败: ${(error as Error).message}`);
        // 如果获取模组信息失败，仍然允许用户连接服务器
        await launchGameDirectly();
      } finally {
        isLoadingMods.value = false;
        isLoadingGlobal.value = false;
      }
    }
  } else {
    // 否则直接启动游戏
    await launchGameDirectly();
  }
};

// 直接启动游戏
const launchGameDirectly = async () => {
  try {
    isLoadingGlobal.value = true; 
    
    emit('update-status', '正在启动游戏...');
    
    const options: any = {
      windowed: isWindowed.value,
      skipIntro: skipIntro.value,
      noPause: noPause.value,
      mods: mods.value.filter((mod: any) => mod.enabled).map((mod: any) => mod.id)
    };

    const result = await window.api.launchGame(options);

    if (result.success) {
      emit('update-game-status', 'running', result.pid);
      emit('update-status', '游戏运行中 (PID: ' + result.pid + ')');
    } else {
      throw new Error(result.error || '启动失败');
    }
  } catch (error) {
    console.error('启动游戏失败:', error);
    emit('update-status', '启动失败: ' + (error instanceof Error ? error.message : String(error)));
    emit('update-game-status', 'error');
  } finally {
    isLoadingGlobal.value = false;
  }
};

// 启用所有模组
const handleEnableAllMods = async () => {
  try {
    for (const mod of mods.value) {
      await window.api.enableMod(mod.id);
    }
    emit('update-status', '已启用所有模组');
    await fetchMods();
  } catch (error) {
    console.error('启用所有模组失败:', error);
    emit('update-status', '启用所有模组失败');
  }
};

// 禁用所有模组
const handleDisableAllMods = async () => {
  try {
    for (const mod of mods.value) {
      await window.api.disableMod(mod.id);
    }
    emit('update-status', '已禁用所有模组');
    await fetchMods();
  } catch (error) {
    console.error('禁用所有模组失败:', error);
    emit('update-status', '禁用所有模组失败');
  }
};

// 处理模组选择
const handleModToggle = (modId: string) => {
  if (selectedMods.value.includes(modId)) {
    selectedMods.value = selectedMods.value.filter(id => id !== modId);
  } else {
    selectedMods.value.push(modId);
  }
};

// 处理全选模组
const handleSelectAllMods = (selectAll: boolean) => {
  if (selectAll && serverModsInfo.value) {
    selectedMods.value = serverModsInfo.value.mods.map((mod: any) => mod.id);
  } else {
    selectedMods.value = [];
  }
};

// 处理关闭模组弹窗
const handleCloseModsModal = () => {
  showModsModal.value = false;
  selectedServer.value = null;
  selectedMods.value = [];
};

// 处理连接确认
const handleConnectConfirm = async () => {
  if (!selectedServer.value) return;

  try {
    isLoadingGlobal.value = true;
    
    // 检查游戏是否已经在运行
    const gameStatus = await window.api.getGameStatus();
    if (gameStatus.status.running) {
      emit('update-status', '游戏已经在运行中 (PID: ' + gameStatus.status.pid + ')');
      return;
    }
    
    emit('update-status', `正在连接服务器: ${selectedServer.value.name}`);

    // 构建启动参数
    const launchParams = {
      connect: selectedServer.value.ip,
      port: parseInt(selectedServer.value.port, 10),
      password: selectedServer.value.password,
      name: selectedServer.value.playerName || '',
      windowed: isWindowed.value,
      skipIntro: skipIntro.value,
      noPause: noPause.value,
      mods: selectedMods.value
    };

    // 调用游戏启动接口
    const result = await window.api.launchGame(launchParams);

    if (result.success) {
      emit('update-game-status', 'running', result.pid);
      emit('update-status', '游戏运行中 (PID: ' + result.pid + ')');
    } else {
      throw new Error(result.error || '启动失败');
    }
  } catch (error) {
    console.error('启动游戏失败:', error);
    emit('update-status', '启动失败: ' + (error instanceof Error ? error.message : String(error)));
    emit('update-game-status', 'error');
  } finally {
    showModsModal.value = false;
    selectedServer.value = null;
    selectedMods.value = [];
    isLoadingGlobal.value = false;
  }
};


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

.quick-launch {
  background-color: var(--bg-card);
  border-radius: 8px;
  padding: 20px;
  margin-bottom: 20px;
  box-shadow: 0 2px 4px rgba(0, 0, 0, 0.1);
}

.quick-launch h2 {
  margin-top: 0;
  margin-bottom: 20px;
  color: var(--text-primary);
  font-size: 18px;
  font-weight: 600;
}

.launch-controls {
  display: flex;
  flex-direction: column;
  gap: 15px;
}

.mod-selector {
  display: flex;
  gap: 10px;
  align-items: center;
}

#server-select {
  flex: 1;
  padding: 10px;
  border: 1px solid var(--border-color);
  border-radius: var(--border-radius);
  background-color: var(--bg-tertiary);
  color: var(--text-primary);
  font-size: 14px;
}

.icon-btn {
  background: none;
  border: none;
  color: var(--text-primary);
  cursor: pointer;
  font-size: 16px;
  padding: 8px;
  border-radius: 4px;
  transition: all 0.3s ease;
}

.icon-btn:hover {
  background-color: var(--bg-hover);
  color: var(--primary-color);
}

.icon-btn.small {
  padding: 6px;
  font-size: 14px;
}

.launch-options {
  display: flex;
  gap: 20px;
  align-items: center;
  flex-wrap: wrap;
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
  width: 16px;
  height: 16px;
  accent-color: var(--primary-color);
}

.launch-buttons {
  display: flex;
  justify-content: flex-end;
}

.btn {
  padding: 10px 20px;
  border: none;
  border-radius: 4px;
  cursor: pointer;
  font-size: 14px;
  font-weight: 500;
  transition: all 0.3s ease;
  display: flex;
  align-items: center;
  gap: 8px;
}

.btn-primary {
  background-color: var(--primary-color);
  color: white;
}

.btn-primary:hover {
  background-color: var(--bg-active);
  transform: translateY(-1px);
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.2);
}

.dashboard {
  margin-top: 20px;
}

.dashboard-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
  gap: 20px;
}

.dashboard-card {
  background-color: var(--bg-card);
  border-radius: 8px;
  padding: 20px;
  box-shadow: 0 2px 4px rgba(0, 0, 0, 0.1);
}

.dashboard-card h3 {
  margin-top: 0;
  margin-bottom: 15px;
  color: var(--text-primary);
  font-size: 16px;
  font-weight: 600;
}

.game-status {
  display: flex;
  align-items: center;
  gap: 15px;
}

.status-icon i {
  font-size: 32px;
  color: var(--success-color);
}

.status-info {
  flex: 1;
}

.status-title {
  display: block;
  font-size: 16px;
  font-weight: 500;
  color: var(--text-primary);
  margin-bottom: 4px;
}

.status-desc {
  display: block;
  font-size: 14px;
  color: var(--text-secondary);
}

.mods-overview {
  display: flex;
  flex-direction: column;
  gap: 15px;
}

.mods-count {
  text-align: center;
}

.count-number {
  display: block;
  font-size: 32px;
  font-weight: bold;
  color: var(--primary-color);
}

.count-label {
  display: block;
  font-size: 14px;
  color: var(--text-secondary);
  margin-top: 4px;
}

.mods-actions {
  display: flex;
  gap: 10px;
  justify-content: center;
}

.btn-small {
  padding: 8px 16px;
  font-size: 12px;
}

.btn-secondary {
  background-color: var(--bg-tertiary);
  color: var(--text-primary);
}

.btn-secondary:hover {
  background-color: var(--bg-hover);
}

/* 全局遮罩层 */
.global-overlay {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  background-color: rgba(0, 0, 0, 0.7);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 1000;
}

.overlay-content {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 16px;
  background-color: var(--bg-card);
  padding: 32px;
  border-radius: var(--border-radius-lg);
  box-shadow: var(--shadow-lg);
  border: 1px solid var(--border-color);
}

.overlay-content i {
  font-size: 32px;
  color: var(--primary-color);
  animation: spin 1s linear infinite;
}

.overlay-content span {
  font-size: 16px;
  color: var(--text-primary);
  font-weight: 500;
}

@keyframes spin {
  0% { transform: rotate(0deg); }
  100% { transform: rotate(360deg); }
}
</style>