<template>
  <Teleport to="body">
    <div v-if="isOpen && serverModsInfo" class="server-form-overlay">
      <div class="server-form mods-config-modal">
        <div class="modal-header">
          <h3>服务器模组配置</h3>
          <button 
            class="modal-close"
            @click="$emit('close')"
          >
            <i class="fas fa-times"></i>
          </button>
        </div>
        <div class="modal-body">
          <div class="server-mods-info">
            <div class="server-basic-info">
              <h4>{{ serverModsInfo.serverName }}</h4>
              <p class="server-address">{{ serverModsInfo.serverAddress }}:{{ serverModsInfo.serverPort }}</p>
              <div class="mods-summary">
                <span>总模组数: {{ serverModsInfo.totalMods }}</span>
                <span>必装模组: {{ serverModsInfo.requiredMods }}</span>
              </div>

            </div>
            
            <div class="mods-list">
              <h5>模组列表</h5>
              <div class="mods-table">
                <div class="table-header">
                  <div class="checkbox-column">
                    <input
                      type="checkbox"
                      @change="(e) => $emit('select-all-mods', (e.target as HTMLInputElement).checked)"
                      :checked="selectedMods.length === serverModsInfo.mods.length && serverModsInfo.mods.length > 0"
                    />
                  </div>
                  <div>模组名称</div>
                  <div>大小</div>
                  <div>本地更新时间</div>
                  <div>远程更新时间</div>
                  <div>安装状态</div>
                  <div>更新状态</div>
                  <div>操作</div>
                </div>
                <template v-if="serverModsInfo.mods.length > 0">
                  <div v-for="mod in serverModsInfo.mods" :key="mod.id" class="table-row">
                    <div class="checkbox-column">
                      <input
                        type="checkbox"
                        :checked="selectedMods.includes(mod.id)"
                        @change="() => $emit('mod-toggle', mod.id)"
                        :disabled="mod.required"
                      />
                    </div>
                    <div class="mod-name">
                      {{ mod.name }}
                    </div>
                    <div>{{ (mod.size / 1024 / 1024).toFixed(1) }}MB</div>
                    <div>{{ mod.localUpdateTime }}</div>
                    <div>{{ mod.remoteUpdateTime }}</div>
                    <div>
                      <span :class="['status-badge', mod.isInstalled ? 'installed' : 'not-installed']">
                        {{ mod.isInstalled ? '已安装' : '未安装' }}
                      </span>
                    </div>
                    <div>
                      <span :class="['status-badge', mod.needsUpdate ? 'needs-update' : 'up-to-date']">
                        {{ mod.needsUpdate ? '需要更新' : '最新' }}
                      </span>
                    </div>
                    <div class="mod-actions">
                      <template v-if="!mod.isInstalled">
                        <button 
                          class="btn btn-sm btn-primary install-btn"
                          @click="handleInstallModClick(mod.id)"
                          title="安装模组"
                        >
                          安装
                        </button>
                      </template>
                      <template v-else-if="mod.needsUpdate">
                        <button 
                          class="btn btn-sm btn-warning update-btn"
                          @click="handleUpdateModClick(mod.id)"
                          title="更新模组"
                        >
                          更新
                        </button>
                      </template>
                      <template v-else>
                        <span class="no-action">无需操作</span>
                      </template>
                    </div>
                  </div>
                </template>
                <template v-else>
                  <div class="empty-mods">
                    <p>此服务器未使用任何模组</p>
                  </div>
                </template>
              </div>
            </div>
            
            <div class="modal-info-text">
              <p>请确认您已安装并启用了所有必装模组，否则可能无法正常连接服务器。</p>
            </div>
          </div>
        </div>
        <div class="modal-footer">
          <div>
            <button 
              v-if="serverModsInfo.mods.some(mod => !mod.isInstalled || mod.needsUpdate)"
              class="btn btn-primary btn-sm"
              @click="handleOneClickActionClick"
              title="一键安装/更新所有模组"
            >
              一键安装/更新所有模组
            </button>
          </div>
          <div>
            <button 
              class="btn btn-secondary"
              @click="$emit('close')"
            >
              取消连接
            </button>
            <button 
              class="btn btn-primary"
              @click="handleConfirmConnect"
            >
              确认连接
            </button>
          </div>
        </div>
      </div>

      <!-- 2次确认弹窗 -->
      <div v-if="showConfirmModal" class="server-form-overlay">
        <div class="server-form confirm-modal">
          <h3>确认连接</h3>
          <p>注意：部分模组需要安装或更新，可能会导致连接失败。</p>
          <p>是否仍然继续连接服务器？</p>
          <div class="modal-footer">
            <button 
              class="btn btn-secondary"
              @click="showConfirmModal = false"
            >
              取消
            </button>
            <button 
              class="btn btn-primary"
              @click="confirmConnect"
            >
              继续连接
            </button>
          </div>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<script setup lang="ts">
import { ref } from 'vue'
import { handleOneClickAction, handleInstallMod, handleUpdateMod } from '../../utils/serverUtils'

interface Server {
  id: string;
  name: string;
  ip: string;
  port?: string;
  //gamePort?: string;
  password?: string;
  playerName?: string;
}

interface ServerModsInfo {
  serverName: string;
  serverAddress: string;
  serverPort: string;
  totalMods: number;
  requiredMods: number;
  mods: Array<{
    id: string;
    name: string;
    size: number;
    localUpdateTime: string;
    remoteUpdateTime: string;
    isInstalled: boolean;
    needsUpdate: boolean;
    required: boolean;
  }>;
}

const props = defineProps<{
  isOpen: boolean;
  serverModsInfo: ServerModsInfo | null;
  selectedServer: Server | null;
  selectedMods: string[];
  isLoadingCommand?: boolean;
  previewCommand?: string;
  showCommandPreview?: boolean;
}>();

// 状态管理
const showConfirmModal = ref(false);

// 处理模组安装
const handleInstallModClick = async (modId: string) => {
  if (props.selectedServer) {
    try {
      await handleInstallMod(modId, props.selectedServer, (message: string) => {
        emit('update-status', message);
      }, async (server: any) => {
        // 由于ServerModsModal是展示组件，这里返回当前的serverModsInfo
        return props.serverModsInfo;
      }, (modsInfo: any) => {
        // 由于ServerModsModal是展示组件，这里不做任何操作
        console.log('Mods info updated:', modsInfo);
      });
    } catch (error) {
      console.error('安装模组失败:', error);
      emit('update-status', '安装模组失败');
    }
  }
};

// 处理模组更新
const handleUpdateModClick = async (modId: string) => {
  if (props.selectedServer) {
    try {
      await handleUpdateMod(modId, props.selectedServer, (message: string) => {
        emit('update-status', message);
      }, async (server: any) => {
        // 由于ServerModsModal是展示组件，这里返回当前的serverModsInfo
        return props.serverModsInfo;
      }, (modsInfo: any) => {
        // 由于ServerModsModal是展示组件，这里不做任何操作
        console.log('Mods info updated:', modsInfo);
      });
    } catch (error) {
      console.error('更新模组失败:', error);
      emit('update-status', '更新模组失败');
    }
  }
};

// 处理一键操作
const handleOneClickActionClick = async () => {
  if (props.selectedServer && props.serverModsInfo) {
    try {
      await handleOneClickAction(props.serverModsInfo, props.selectedServer, (message: string) => {
        emit('update-status', message);
      });
    } catch (error) {
      console.error('一键操作失败:', error);
      emit('update-status', '一键操作失败');
    }
  }
};

// 处理确认连接
const handleConfirmConnect = () => {
  if (props.serverModsInfo) {
    const hasMissingMods = props.serverModsInfo.mods.some(mod => !mod.isInstalled || mod.needsUpdate);
    if (hasMissingMods) {
      showConfirmModal.value = true;
    } else {
      emit('connect');
    }
  }
};

// 确认连接
const confirmConnect = () => {
  showConfirmModal.value = false;
  emit('connect');
};

// 辅助函数：获取emit实例
const emit = defineEmits<{
  (e: 'close'): void;
  (e: 'connect'): void;
  (e: 'mod-toggle', modId: string): void;
  (e: 'select-all-mods', selectAll: boolean): void;
  (e: 'update-status', message: string): void;
}>();
</script>

<style scoped>
/* 组件级样式 */
.server-form-overlay {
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

.server-form {
  background-color: var(--bg-card);
  border-radius: 8px;
  box-shadow: 0 4px 20px rgba(0, 0, 0, 0.3);
  width: 90%;
  max-width: 1000px;
  max-height: 80vh;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.mods-config-modal {
  max-height: 90vh;
}

.modal-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 20px;
  background-color: var(--bg-secondary);
  border-bottom: 1px solid var(--border-color);
}

.modal-header h3 {
  margin: 0;
  color: var(--text-primary);
  font-size: 18px;
  font-weight: 600;
}

.modal-close {
  background: none;
  border: none;
  color: var(--text-primary);
  cursor: pointer;
  font-size: 18px;
  padding: 0;
  width: 30px;
  height: 30px;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: 4px;
  transition: all 0.3s ease;
}

.modal-close:hover {
  background-color: var(--bg-hover);
  color: var(--primary-color);
}

.modal-body {
  flex: 1;
  padding: 20px;
  overflow-y: auto;
}

.server-basic-info {
  margin-bottom: 20px;
  padding-bottom: 20px;
  border-bottom: 1px solid var(--border-color);
}

.server-basic-info h4 {
  margin: 0 0 8px 0;
  color: var(--text-primary);
  font-size: 16px;
  font-weight: 600;
}

.server-address {
  margin: 0 0 12px 0;
  color: var(--text-secondary);
  font-size: 14px;
}

.mods-summary {
  display: flex;
  gap: 20px;
  font-size: 14px;
  color: var(--text-secondary);
}

.mods-list {
  margin-bottom: 20px;
}

.mods-list h5 {
  margin: 0 0 15px 0;
  color: var(--text-primary);
  font-size: 16px;
  font-weight: 600;
}

.mods-table {
  background-color: var(--bg-tertiary);
  border-radius: var(--border-radius);
  overflow: hidden;
  border: 1px solid var(--border-color);
}

.table-header {
  display: grid;
  grid-template-columns: 40px 1fr 100px 150px 150px 100px 100px 100px;
  gap: 10px;
  padding: 12px 15px;
  background-color: var(--bg-tertiary);
  border-bottom: 1px solid var(--border-color);
  font-size: 14px;
  font-weight: 500;
  color: var(--text-primary);
}

.checkbox-column {
  display: flex;
  align-items: center;
}

.table-row {
  display: grid;
  grid-template-columns: 40px 1fr 100px 150px 150px 100px 100px 100px;
  gap: 10px;
  padding: 12px 15px;
  border-bottom: 1px solid var(--border-color);
  font-size: 14px;
  color: var(--text-primary);
  align-items: center;
}

.table-row:last-child {
  border-bottom: none;
}

.table-row:hover {
  background-color: var(--bg-hover);
}

.mod-name {
  font-weight: 500;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.status-badge {
  display: inline-block;
  padding: 4px 8px;
  border-radius: 12px;
  font-size: 12px;
  font-weight: 500;
}

.status-badge.installed {
  background-color: var(--success-color);
  color: white;
}

.status-badge.not-installed {
  background-color: var(--danger-color);
  color: white;
}

.status-badge.needs-update {
  background-color: var(--warning-color);
  color: white;
}

.status-badge.up-to-date {
  background-color: var(--success-color);
  color: white;
}

.mod-actions {
  display: flex;
  gap: 5px;
}

.btn-sm {
  padding: 6px 12px;
  font-size: 12px;
}

.btn-warning {
  background-color: var(--warning-color);
  color: white;
}

.btn-warning:hover {
  background-color: #ff9800;
}

.no-action {
  font-size: 12px;
  color: var(--text-secondary);
  font-style: italic;
}

.empty-mods {
  padding: 40px;
  text-align: center;
  color: var(--text-secondary);
}

.modal-info-text {
  background-color: var(--bg-tertiary);
  border-left: 4px solid var(--info-color);
  padding: 12px 16px;
  border-radius: 4px;
  margin-top: 20px;
}

.modal-info-text p {
  margin: 0;
  color: var(--text-primary);
  font-size: 14px;
}

.modal-footer {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 20px;
  background-color: var(--bg-secondary);
  border-top: 1px solid var(--border-color);
  gap: 10px;
}

.modal-footer > div {
  display: flex;
  gap: 10px;
  align-items: center;
}

.btn {
  padding: 10px 20px;
  border: none;
  border-radius: 4px;
  cursor: pointer;
  font-size: 14px;
  font-weight: 500;
  transition: all 0.3s ease;
}

.btn-primary {
  background-color: var(--primary-color);
  color: white;
}

.btn-primary:hover {
  background-color: var(--bg-active);
}

.btn-secondary {
  background-color: var(--bg-tertiary);
  color: var(--text-primary);
}

.btn-secondary:hover {
  background-color: var(--bg-hover);
}

.confirm-modal {
  width: 400px;
  max-width: 90%;
}

.confirm-modal h3 {
  margin: 0 0 20px 0;
  color: var(--text-primary);
  font-size: 18px;
  font-weight: 600;
}

.confirm-modal p {
  margin: 0 0 12px 0;
  color: var(--text-primary);
  font-size: 14px;
}

.confirm-modal .modal-footer {
  justify-content: flex-end;
}
</style>