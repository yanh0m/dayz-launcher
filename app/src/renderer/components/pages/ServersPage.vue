<template>
  <div id="servers-view" class="view" :class="{ active: isActive }">
    <div class="servers-container">
      <div class="mods-header">
        <h2>服务器管理</h2>
        <div class="mods-toolbar">
          <div class="search-box">
            <i class="fas fa-search"></i>
            <input 
              type="text" 
              id="server-search" 
              placeholder="搜索服务器..."
              v-model="searchTerm"
            />
          </div>
          <button 
            class="btn btn-primary" 
            id="add-server-btn"
            @click="isAdding = true"
            title="添加服务器"
          >
            <i class="fas fa-plus"></i>
          </button>
          <button 
            class="btn btn-secondary" 
            id="refresh-servers-btn"
            @click="refreshServerStatuses"
            :disabled="isRefreshing"
          >
            <i :class="['fas', isRefreshing ? 'fa-spinner fa-spin' : 'fa-sync-alt']"></i>
          </button>
        </div>
      </div>

      <!-- 全局遮罩层 -->
      <div v-if="isLoadingGlobal" class="global-overlay">
        <div class="overlay-content">
          <i class="fas fa-spinner fa-spin"></i>
          <span>加载中...</span>
        </div>
      </div>

      <!-- {/* 服务器统计信息 */} -->
      <div class="servers-stats">
        <div class="stat-card">
          <div class="stat-value">{{ serverStats.total }}</div>
          <div class="stat-label">总服务器</div>
        </div>
        <div class="stat-card">
          <div class="stat-value">{{ serverStats.online }}</div>
          <div class="stat-label">在线</div>
        </div>
        <div class="stat-card">
          <div class="stat-value">{{ serverStats.offline }}</div>
          <div class="stat-label">离线</div>
        </div>
        <div class="stat-card">
          <div class="stat-value">{{ serverStats.unknown }}</div>
          <div class="stat-label">未知</div>
        </div>
      </div>

      <!-- {/* 服务器列表 */} -->
      <div class="servers-content">
        <template v-if="isLoading">
          <div class="loading-state">
            <div class="loading-spinner"></div>
            <span>加载服务器列表...</span>
          </div>
        </template>
        <template v-else-if="filteredServers.length > 0">
          <div class="servers-table-container">
            <table class="servers-table">
              <thead>
                  <tr>
                    <th>服务器名称</th>
                    <th>状态</th>
                    <th>玩家</th>
                    <th>延迟</th>
                    <th>地图</th>
                    <th>模组</th>
                    <th>IP:端口</th>
                    <th>操作</th>
                  </tr>
                </thead>
              <tbody>
                <tr v-for="server in filteredServers" :key="server.id">
                  <td>
                    <div>
                      <strong>{{ server.name }}</strong>
                      <div v-if="server.notes" style="font-size: 12px; color: #666; margin-top: 4px">
                        {{ server.notes }}
                      </div>
                    </div>
                  </td>
                  <td>
                    <div class="server-status">
                      <div :class="['status-indicator', 'status-' + server.status]"></div>
                      <div class="status-details">
                        <span class="status-text">
                          {{ server.status === 'online' ? '在线' : 
                           server.status === 'offline' ? '离线' : 
                           server.status === 'connecting' ? '连接中...' : '未知' }}
                        </span>
                        <span v-if="server.error" class="status-error">{{ server.error }}</span>
                        <span v-else-if="server.status === 'online'" class="status-last-updated">
                          {{ new Date(server.lastUpdated).toLocaleTimeString() }}
                        </span>
                      </div>
                    </div>
                  </td>
                  <td>
                    {{ server.playerCount }}/{{ server.maxPlayers }}
                  </td>
                  <td>
                    {{ server.ping > 0 ? server.ping + 'ms' : 'N/A' }}
                  </td>
                  <td>
                    {{ server.map || 'N/A' }}
                  </td>
                  <td>
                    {{ server.modsCount || 0 }}
                  </td>
                  <td>
                    {{ server.ip }}:{{ server.gamePort }}
                  </td>
                  <td>
                    <div class="server-actions">
                      <button 
                        class="btn btn-primary btn-sm connect-btn"
                        @click="handleConnectServer(server)"
                        title="连接服务器"
                      >
                        <i class="fas fa-play"></i>
                      </button>
                      <button 
                        class="btn btn-secondary btn-sm edit-btn"
                        @click="startEditServer(server)"
                        title="编辑服务器"
                      >
                        <i class="fas fa-edit"></i>
                      </button>
                      <button 
                        class="btn btn-secondary btn-sm refresh-btn"
                        @click="refreshSingleServer(server)"
                        :disabled="isRefreshingSingleServer === server.id"
                        title="刷新服务器状态"
                      >
                        <i :class="['fas', isRefreshingSingleServer === server.id ? 'fa-spinner fa-spin' : 'fa-sync-alt']"></i>
                      </button>
                      <button 
                        class="btn btn-danger btn-sm delete-btn"
                        @click="startDeleteServer(server.id)"
                        title="删除服务器"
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
        <template v-else>
          <div class="empty-state">
            <i class="fas fa-server"></i>
            <h3>暂无服务器</h3>
            <p>点击"添加服务器"按钮添加您的第一个服务器</p>
          </div>
        </template>
      </div>

      <!-- 添加服务器表单 -->
      <div v-if="isAdding" class="modal-overlay">
        <div class="modal-content">
          <h3>添加服务器</h3>
          <div class="form-group">
            <label for="server-ip">IP地址</label>
            <input
              type="text"
              id="server-ip"
              v-model="newServer.ip"
              placeholder="输入服务器IP地址"
              class="form-control"
              required
            />
          </div>
          <div class="form-group">
            <label for="server-port">端口号</label>
            <input
              type="number"
              id="server-port"
              v-model="newServer.gamePort"
              placeholder="默认 2302"
              class="form-control"
              required
            />
          </div>
          <div class="form-actions">
            <button 
              class="btn btn-secondary"
              @click="cancelAddServer"
            >
              取消
            </button>
            <button 
              class="btn btn-primary"
              @click="handleAddServer"
            >
              添加
            </button>
          </div>
        </div>
      </div>

      <!-- {/* 编辑服务器表单 */} -->
      <div v-if="isEditing && editingServer" class="modal-overlay">
        <div class="modal-content">
          <h3>编辑服务器</h3>
          <div class="form-group">
            <label for="edit-server-ip">IP地址</label>
            <input
              type="text"
              id="edit-server-ip"
              v-model="editingServer.ip"
              placeholder="输入服务器IP地址"
              class="form-control"
              required
            />
          </div>
          <div class="form-group">
            <label for="edit-server-port">端口号</label>
            <input
              type="number"
              id="edit-server-port"
              v-model="editingServer.gamePort"
              placeholder="默认 2302"
              class="form-control"
              required
            />
          </div>
          <div class="form-actions">
            <button 
              class="btn btn-secondary"
              @click="cancelEditServer"
            >
              取消
            </button>
            <button 
              class="btn btn-primary"
              @click="handleEditServer"
            >
              保存
            </button>
          </div>
        </div>
      </div>

      <!-- {/* 删除服务器确认 */} -->
      <div v-if="isDeleting && deletingServerId" class="modal-overlay">
        <div class="modal-content delete-confirm">
          <h3>删除服务器</h3>
          <p>您确定要删除这个服务器吗？此操作无法撤销。</p>
          <div class="form-actions">
            <button 
              class="btn btn-secondary"
              @click="cancelDeleteServer"
            >
              取消
            </button>
            <button 
              class="btn btn-danger"
              @click="handleDeleteServer"
            >
              删除
            </button>
          </div>
        </div>
      </div>

      <!-- {/* 服务器模组配置弹窗 */} -->
      <ServerModsModal
        :is-open="showModsModal"
        :server-mods-info="serverModsInfo"
        :selected-server="selectedServer"
        :selected-mods="selectedMods"
        :is-loading-command="isLoadingCommand"
        :preview-command="previewCommand"
        :show-command-preview="true"
        @close="closeModsModal"
        @connect="handleConnectConfirm"
        @mod-toggle="handleModToggle"
        @select-all-mods="handleSelectAllMods"
        @update-status="$emit('update-status', $event)"
      />
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import ServerModsModal from '../common/ServerModsModal.vue'
import { getServerModsInfo } from '../../utils/serverUtils'

interface ServerInfo {
  id: string;
  name: string;
  ip: string;
  gamePort: string;
  queryPort: number;
  password?: string;
  playerName?: string;
  notes?: string; 
}

interface ServerWithStatus extends ServerInfo {
  status: "online" | "offline" | "unknown" | "connecting";
  ping: number;
  playerCount: number;
  maxPlayers: number;
  map: string;
  lastUpdated: number;
  error?: string;
  modsCount?: number;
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
  isActive?: boolean;
}>();

// 状态管理
const servers = ref<ServerWithStatus[]>([]);
const isAdding = ref(false);
const isEditing = ref(false);
const editingServer = ref<ServerInfo | null>(null);
const isDeleting = ref(false);
const deletingServerId = ref<string | null>(null);
const isLoading = ref(false);
const isRefreshing = ref(false);
const isRefreshingSingleServer = ref<string | null>(null);
const searchTerm = ref<string>('');
const isLoadingGlobal = ref(false);
const newServer = ref<ServerInfo>({
  id: '',
  name: '',
  ip: '',
  gamePort: '2302',
  queryPort: 27016,
  password: '',
  playerName: '',
  notes: ''
});
// 模组配置弹窗状态
const showModsModal = ref(false);
const serverModsInfo = ref<ServerModsInfo | null>(null);
const isLoadingMods = ref(false);
const selectedServer = ref<ServerInfo | null>(null);
const selectedMods = ref<string[]>([]);
const previewCommand = ref<string>('');
const isLoadingCommand = ref(false);

// 计算属性
const serverStats = computed(() => {
  return {
    total: filteredServers.value.length,
    online: filteredServers.value.filter(server => server.status === 'online').length,
    offline: filteredServers.value.filter(server => server.status === 'offline').length,
    unknown: filteredServers.value.filter(server => server.status === 'unknown').length
  };
});

const filteredServers = computed(() => {
  if (!searchTerm.value) {
    return servers.value;
  }
  const term = searchTerm.value.toLowerCase();
  return servers.value.filter(server => {
    return server.name.toLowerCase().includes(term) ||
           server.ip.toLowerCase().includes(term) ||
           (server.notes && server.notes.toLowerCase().includes(term));
  });
});

// 生命周期钩子
onMounted(() => {
  loadServers();
});

// 加载服务器列表
const loadServers = async () => {
  try {
    isLoading.value = true;
    const savedServers = localStorage.getItem('dayzServers');
    if (savedServers) {
      const parsedServers: ServerInfo[] = JSON.parse(savedServers);
      
      // 先将所有服务器状态设置为连接中
      servers.value = parsedServers.map(server => ({
        ...server,
        status: 'connecting',
        ping: 0,
        playerCount: 0,
        maxPlayers: 0,
        map: '',
        lastUpdated: Date.now(),
        error: undefined
      }));
      
      const serversWithStatus: ServerWithStatus[] = await Promise.all(
        parsedServers.map(async (server) => {
          try {
            // 通过IPC获取服务器状态，优先使用服务器的addr字段
            const serverStatus = await window.api.getServerStatus(server.ip, server.queryPort);
            
            return {
              ...server,
              name: serverStatus.name || server.name,
              status: (serverStatus.status as "online" | "offline" | "unknown") || 'unknown',
              ping: serverStatus.ping || 0,
              playerCount: serverStatus.playerCount || 0,
              maxPlayers: serverStatus.maxPlayers || 0,
              map: serverStatus.map || '',
              modsCount: serverStatus.modsCount || 0,
              lastUpdated: Date.now(),
              error: undefined
            };
          } catch (error) {
            console.error(`获取服务器 ${server.name} 状态失败:`, error);
            return {
              ...server,
              status: 'offline',
              ping: 0,
              playerCount: 0,
              maxPlayers: 0,
              map: '',
              lastUpdated: Date.now(),
              error: (error as Error).message
            };
          }
        })
      );
      servers.value = serversWithStatus;
    }
  } catch (error) {
    console.error('加载服务器列表失败:', error);
    emit('update-status', '加载服务器列表失败');
  } finally {
    isLoading.value = false;
  }
};

// 保存服务器列表
const saveServers = (updatedServers: ServerInfo[]) => {
  try {
    localStorage.setItem('dayzServers', JSON.stringify(updatedServers));
    // 更新本地服务器状态
    const serversWithStatus: ServerWithStatus[] = updatedServers.map(server => {
      const existingServer = servers.value.find(s => s.id === server.id);
      if (existingServer) {
        return {
          ...server,
          status: existingServer.status,
          ping: existingServer.ping,
          playerCount: existingServer.playerCount,
          maxPlayers: existingServer.maxPlayers,
          map: existingServer.map,
          lastUpdated: existingServer.lastUpdated
        };
      }
      return {
        ...server,
        status: 'unknown',
        ping: 0,
        playerCount: 0,
        maxPlayers: 0,
        map: '',
        lastUpdated: Date.now()
      };
    });
    servers.value = serversWithStatus;
  } catch (error) {
    console.error('保存服务器列表失败:', error);
    emit('update-status', '保存服务器列表失败');
  }
};

// 刷新服务器状态
const refreshServerStatuses = async () => {
  if (servers.value.length === 0) return;
  
  try {
    isRefreshing.value = true;
    
    // 先将所有服务器状态设置为连接中
    servers.value = servers.value.map(server => ({
      ...server,
      status: 'connecting',
      error: undefined
    }));
    
    const updatedServers: ServerWithStatus[] = await Promise.all(
      servers.value.map(async (server) => {
        try {
          // 通过IPC获取服务器状态，优先使用服务器的addr字段
            const serverStatus = await window.api.getServerStatus(server.ip, server.queryPort);
            
            return {
              ...server,
              name: serverStatus.name || server.name,
              status: (serverStatus.status as "online" | "offline" | "unknown") || 'unknown',
              ping: serverStatus.ping || 0,
              playerCount: serverStatus.playerCount || 0,
              maxPlayers: serverStatus.maxPlayers || 0,
              map: serverStatus.map || '',
              modsCount: serverStatus.modsCount || 0,
              lastUpdated: Date.now(),
              error: undefined
            };
        } catch (error) {
          console.error(`刷新服务器 ${server.name} 状态失败:`, error);
          return {
            ...server,
            status: 'offline',
            error: (error as Error).message,
            lastUpdated: Date.now()
          };
        }
      })
    );
    servers.value = updatedServers;
  } catch (error) {
    console.error('刷新服务器状态失败:', error);
    // 如果整体失败，将所有服务器状态设置为未知
    servers.value = servers.value.map(server => ({
      ...server,
      status: 'unknown',
      error: (error as Error).message,
      lastUpdated: Date.now()
    }));
  } finally {
    isRefreshing.value = false;
  }
};

// 刷新单个服务器状态
const refreshSingleServer = async (server: ServerWithStatus) => {
  try {
    isRefreshingSingleServer.value = server.id;
    
    // 先将服务器状态设置为连接中
    servers.value = servers.value.map(s => 
      s.id === server.id ? {
        ...s,
        status: 'connecting',
        error: undefined
      } : s
    );
    
    // 通过IPC获取服务器状态，优先使用服务器的addr字段
    const serverStatus = await window.api.getServerStatus(server.ip, server.queryPort);
    
    // 更新服务器状态
    const updatedServer = {
      ...server,
      name: serverStatus.name || server.name,
      status: (serverStatus.status as "online" | "offline" | "unknown") || 'unknown',
      ping: serverStatus.ping || 0,
      playerCount: serverStatus.playerCount || 0,
      maxPlayers: serverStatus.maxPlayers || 0,
      map: serverStatus.map || '',
      modsCount: serverStatus.modsCount || 0,
      lastUpdated: Date.now(),
      error: undefined
    };
    
    // 更新服务器列表
    servers.value = servers.value.map(s => 
      s.id === server.id ? updatedServer : s
    );
  } catch (error) {
    console.error(`刷新服务器 ${server.name} 状态失败:`, error);
    // 更新为离线状态并显示错误信息
    servers.value = servers.value.map(s => 
      s.id === server.id ? {
        ...s,
        status: 'offline',
        error: (error as Error).message,
        lastUpdated: Date.now()
      } : s
    );
  } finally {
    isRefreshingSingleServer.value = null;
  }
};

// 处理添加服务器
const handleAddServer = async () => {
  if (!newServer.value.ip || !newServer.value.gamePort) {
    emit('update-status', '请填写IP地址和端口号');
    return;
  }

  try {
    // 调用 SteamApi.getServerInfo 获取服务器信息
    emit('update-status', `正在获取服务器信息: ${newServer.value.ip}:${newServer.value.gamePort}`);
    const serverInfo = await window.api.getSteamServer(newServer.value.ip, parseInt(newServer.value.gamePort, 10));
    
    let serverName = `${newServer.value.ip}:${newServer.value.gamePort}`;
    let queryPort = newServer.value.queryPort;
    
    if (serverInfo.success && serverInfo.server) {
      if (serverInfo.server.queryPort) {
        queryPort = parseInt(serverInfo.server.queryPort, 10);
      } 
      if (serverInfo.server.name) {
        serverName = serverInfo.server.name;
      }
      emit('update-status', `服务器信息获取成功: ${serverName}`);
    } else {
      emit('update-status', `服务器信息获取失败，使用默认地址: ${serverName}`);
    }

    const server: ServerInfo = {
      id: Date.now().toString(),
      name: serverName,
      ip: newServer.value.ip,
      gamePort: newServer.value.gamePort,
      queryPort: queryPort,
    };
    console.log(server);
    // 尝试获取新服务器状态
    let serverStatus = null;
    try {
      // 通过IPC获取服务器状态，优先使用服务器的addr字段
      serverStatus = await window.api.getServerStatus(server.ip, server.queryPort);
    } catch (error) {
      console.error(`获取新服务器 ${server.name} 状态失败:`, error);
    }
    
    const updatedServers = [...servers.value.map(s => ({ ...s })), server];
    saveServers(updatedServers);
    cancelAddServer();
    emit('update-status', `服务器 ${server.name} 已添加`);
    
    // 更新新添加服务器的状态
    if (serverStatus) {
      const newServerIndex = servers.value.findIndex(s => s.id === server.id);
      if (newServerIndex !== -1) {
        servers.value[newServerIndex] = {
          ...servers.value[newServerIndex],
          name: serverStatus.name || server.name,
          queryPort: serverStatus.queryPort || server.queryPort,
          status: (serverStatus.status as "online" | "offline" | "unknown") || 'unknown',
          ping: serverStatus.ping || 0,
          playerCount: serverStatus.playerCount || 0,
          maxPlayers: serverStatus.maxPlayers || 0,
          map: serverStatus.map || '',
          lastUpdated: Date.now()
        };
      }
    }
  } catch (error) {
    console.error('添加服务器失败:', error);
    emit('update-status', '添加服务器失败');
  }
};

// 取消添加服务器
const cancelAddServer = () => {
  isAdding.value = false;
  newServer.value = {
    id: '',
    name: '',
    ip: '',
    gamePort: '2302',
    queryPort: 27016,
    password: '',
    playerName: '',
    notes: ''
  };
};

// 开始编辑服务器
const startEditServer = (server: ServerInfo) => {
  editingServer.value = { ...server };
  isEditing.value = true;
};

// 取消编辑服务器
const cancelEditServer = () => {
  isEditing.value = false;
  editingServer.value = null;
};

// 处理编辑服务器
const handleEditServer = async () => {
  if (!editingServer.value || !editingServer.value.ip || !editingServer.value.gamePort) {
    emit('update-status', '请填写IP地址和端口号');
    return;
  }

  try {
    // 调用 SteamApi.getServerInfo 获取服务器 addr 值
    emit('update-status', `正在获取服务器信息: ${editingServer.value.ip}:${editingServer.value.gamePort}`);
    const serverInfo = await window.api.getSteamServer(editingServer.value.ip, parseInt(editingServer.value.gamePort, 10));
    
    let serverName = `${editingServer.value.ip}:${editingServer.value.gamePort}`;
    let queryPort = editingServer.value.queryPort;
    
    if (serverInfo.success && serverInfo.server) {
      if (serverInfo.server.queryPort) {
        queryPort = parseInt(serverInfo.server.queryPort, 10);
      } 
      emit('update-status', `服务器信息获取成功`);
    } else {
      emit('update-status', `服务器信息获取失败，使用默认地址: ${serverName}`);
    }

    const updatedServer = {
      ...editingServer.value, 
      queryPort
    };

    const updatedServers = servers.value.map(server => 
      server.id === editingServer.value.id ? updatedServer : server
    );

    saveServers(updatedServers);
    cancelEditServer();
    emit('update-status', `服务器已更新`);
    
    // 重新加载服务器状态
    await loadServers();
  } catch (error) {
    console.error('编辑服务器失败:', error);
    emit('update-status', '编辑服务器失败');
  }
};

// 开始删除服务器
const startDeleteServer = (serverId: string) => {
  deletingServerId.value = serverId;
  isDeleting.value = true;
};

// 取消删除服务器
const cancelDeleteServer = () => {
  isDeleting.value = false;
  deletingServerId.value = null;
};

// 处理删除服务器
const handleDeleteServer = async () => {
  if (!deletingServerId.value) return;

  try {
    const serverToDelete = servers.value.find(server => server.id === deletingServerId.value);
    if (!serverToDelete) return;

    const updatedServers = servers.value.filter(server => server.id !== deletingServerId.value);
    saveServers(updatedServers);
    cancelDeleteServer();
    emit('update-status', `服务器 ${serverToDelete.name} 已删除`);
  } catch (error) {
    console.error('删除服务器失败:', error);
    emit('update-status', '删除服务器失败');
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
    selectedMods.value = serverModsInfo.value.mods.map(mod => mod.id);
  } else {
    selectedMods.value = [];
  }
};

// 关闭模组弹窗
const closeModsModal = () => {
  showModsModal.value = false;
  selectedServer.value = null;
  selectedMods.value = [];
};

// 处理连接确认
const handleConnectConfirm = async () => {
  if (!selectedServer.value || !serverModsInfo.value) return;

  try {
    isLoadingGlobal.value = true;
    
    // 检查游戏是否已经在运行
    const gameStatus = await window.api.getGameStatus();
    if (gameStatus.status.running) {
      emit('update-status', '游戏已经在运行中 (PID: ' + gameStatus.status.pid + ')');
      return;
    }
    
    emit('update-status', `正在连接服务器: ${selectedServer.value.name}`);

    // 获取设置中的玩家名称
    const playerNameResult = await window.api.getConfig<string>('launcher.playerName');
    const settingsPlayerName = playerNameResult.success ? playerNameResult.value : '';

    // 构建启动参数，确保只包含可克隆的基本类型
    const launchParams = {
      connect: String(selectedServer.value.ip),
      port: parseInt(selectedServer.value.gamePort, 10),
      password: selectedServer.value.password ? String(selectedServer.value.password) : undefined,
      name: selectedServer.value.playerName ? String(selectedServer.value.playerName) : settingsPlayerName,
      skipIntro: true,
      nosplash: true,
      mods: selectedMods.value.map(String) // 确保所有模组ID都是字符串
    };

    // 调用游戏启动接口
    const result = await window.api.launchGame(launchParams);

    if (result.success) {
      emit('update-status', `已启动游戏，正在连接服务器: ${selectedServer.value.name}`);
      // 触发服务器连接事件，通知App组件刷新模组状态
      emit('server-connected');
    } else {
      emit('update-status', `启动失败: ${result.error}`);
    }
  } catch (error) {
    emit('update-status', `连接失败: ${(error as Error).message}`);
    console.error(`连接服务器 ${selectedServer.value.name} 失败: ${(error as Error).message}`);
    throw error;
  } finally {
    closeModsModal();
    isLoadingGlobal.value = false;
  }
};

// 处理连接服务器
const handleConnectServer = async (server: ServerInfo) => {
  try {
    // 检查游戏是否已经在运行
    const gameStatus = await window.api.getGameStatus();
    if (gameStatus.status.running) {
      emit('update-status', '游戏已经在运行中 (PID: ' + gameStatus.status.pid + ')');
      return;
    }
    isLoadingGlobal.value = true;
    isLoadingMods.value = true;
    emit('update-status', `正在获取服务器模组信息: ${server.name}`);

    // 获取服务器模组信息
    const modsInfo = await getServerModsInfo(server);
    serverModsInfo.value = modsInfo;
    selectedServer.value = server;
    
    // 初始化selectedMods，默认选择所有必装模组
    const requiredMods = modsInfo.mods.filter(mod => mod.required).map(mod => mod.id);
    selectedMods.value = requiredMods;
    
    showModsModal.value = true;
    emit('update-status', '');
  } catch (error) {
    emit('update-status', `获取服务器信息失败: ${(error as Error).message}`);
    // 如果获取模组信息失败，仍然允许用户连接服务器
    handleConnectConfirm();
  } finally {
    isLoadingMods.value = false;
    isLoadingGlobal.value = false;
  }
};

// 辅助函数：获取emit实例
const emit = defineEmits<{
  (e: 'update-status', message: string): void;
  (e: 'server-connected'): void;
}>();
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

.servers-container {
  padding: 0;
  height: 100%;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.mods-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 20px;
  padding-bottom: 20px;
  border-bottom: 1px solid var(--border-color);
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

.servers-content {
  flex: 1;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.servers-table-container {
  flex: 1;
  overflow: auto;
}

.servers-table {
  width: 100%;
  border-collapse: collapse;
}

.servers-table th,
.servers-table td {
  padding: 12px;
  text-align: left;
  border-bottom: 1px solid var(--border-color);
  color: var(--text-primary);
}

.servers-table th {
  background-color: var(--bg-tertiary);
  font-weight: 600;
}

.server-status {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  position: relative;
}

.status-indicator {
  width: 10px;
  height: 10px;
  border-radius: 50%;
  margin-top: 3px;
  flex-shrink: 0;
  min-width: 10px;
  min-height: 10px;
  padding: 6px;
}

.status-online {
  background-color: var(--success-color);
  box-shadow: 0 0 10px var(--success-color);
}

.status-offline {
  background-color: var(--danger-color);
  box-shadow: 0 0 10px var(--danger-color);
}

.status-unknown {
  background-color: var(--warning-color);
  box-shadow: 0 0 10px var(--warning-color);
}

.status-connecting {
  background-color: var(--primary-color);
  box-shadow: 0 0 10px var(--primary-color);
  animation: pulse 1.5s infinite;
}

@keyframes pulse {
  0% {
    transform: scale(1);
    opacity: 1;
  }
  50% {
    transform: scale(1.2);
    opacity: 0.7;
  }
  100% {
    transform: scale(1);
    opacity: 1;
  }
}

.status-details {
  display: none;
  flex-direction: column;
  gap: 2px;
  position: absolute;
  left: 20px;
  top: 0;
  background-color: var(--bg-card);
  padding: 8px 12px;
  border-radius: var(--border-radius);
  border: 1px solid var(--border-color);
  box-shadow: var(--shadow-sm);
  white-space: nowrap;
  z-index: 10;
}

.server-status:hover .status-details {
  display: flex;
}

.status-text {
  font-weight: 500;
  color: var(--text-primary);
}

.status-error {
  font-size: 12px;
  color: var(--danger-color);
}

.status-last-updated {
  font-size: 11px;
  color: var(--text-secondary);
}

.server-actions {
  display: flex;
  gap: 8px;
  align-items: center;
}

.btn {
  padding: 8px 16px;
  border: none;
  border-radius: var(--border-radius);
  cursor: pointer;
  font-size: 14px;
  font-weight: 500;
  text-decoration: none;
  white-space: nowrap;
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.btn-primary {
  background-color: var(--primary-color);
  color: white;
}

.btn-secondary {
  background-color: var(--bg-tertiary);
  color: var(--text-primary);
  border: 1px solid var(--border-color);
}

.btn-danger {
  background-color: var(--danger-color);
  color: white;
}

.btn-sm {
  padding: 6px;
  font-size: 12px;
  width: 32px;
  height: 32px;
  display: flex;
  align-items: center;
  justify-content: center;
}

.empty-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  height: 400px;
  text-align: center;
  color: var(--text-secondary);
  margin: 20px;
  padding: 40px;
}

.empty-state i {
  font-size: 64px;
  margin-bottom: 20px;
  color: var(--text-secondary);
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

.empty-state h3 {
  font-size: 18px;
  font-weight: 600;
  color: var(--text-primary);
  margin-bottom: 12px;
}

.empty-state p {
  font-size: 14px;
  color: var(--text-secondary);
  margin-bottom: 24px;
  max-width: 300px;
}

.modal-overlay {
  position: fixed;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  background-color: rgba(0, 0, 0, 0.5);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 1000;
}

.modal-content {
  background-color: var(--bg-card);
  padding: 24px;
  border-radius: var(--border-radius);
  width: 90%;
  max-width: 500px;
}

.form-group {
  margin-bottom: 16px;
}

.form-group label {
  display: block;
  margin-bottom: 8px;
  font-weight: 500;
  color: var(--text-primary);
}

.form-control {
  width: 100%;
  padding: 8px 12px;
  border: 1px solid var(--border-color);
  border-radius: var(--border-radius);
  font-size: 14px;
  background-color: var(--bg-tertiary);
  color: var(--text-primary);
}

.form-actions {
  display: flex;
  gap: 12px;
  justify-content: flex-end;
  margin-top: 24px;
}

.loading-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  height: 400px;
  gap: 16px;
  margin: 20px;
  padding: 40px;
}

.loading-spinner {
  border: 3px solid var(--bg-hover);
  border-top: 3px solid var(--primary-color);
  border-radius: 50%;
  width: 40px;
  height: 40px;
  animation: spin 1s linear infinite;
}

@keyframes spin {
  0% { transform: rotate(0deg); }
  100% { transform: rotate(360deg); }
}

.loading-state p {
  font-size: 14px;
  color: var(--text-secondary);
  font-weight: 500;
  margin: 0;
}

.servers-stats {
  display: flex;
  gap: 16px;
  margin-bottom: 20px;
  padding-bottom: 20px;
  border-bottom: 1px solid var(--border-color);
}

.stat-card {
  background-color: var(--bg-card);
  padding: 16px 20px;
  border-radius: var(--border-radius);
  flex: 1;
  border: 1px solid var(--border-color);
}

.stat-value {
  font-size: 24px;
  font-weight: 700;
  color: var(--primary-color);
}

.stat-label {
  font-size: 12px;
  color: var(--text-secondary);
  margin-top: 8px;
}

/* 响应式设计 */
@media (max-width: 768px) {
  .servers-header {
    flex-direction: column;
    align-items: flex-start;
    gap: 12px;
  }
  
  .servers-stats {
    flex-direction: column;
    gap: 12px;
  }
  
  .servers-table-container {
    font-size: 12px;
  }
  
  .servers-table th,
  .servers-table td {
    padding: 8px 12px;
  }
  
  .server-actions {
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
  }
}
</style>