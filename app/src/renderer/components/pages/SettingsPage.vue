<template>
  <div id="settings-view" class="view" :class="{ active: isActive }">
    <div class="settings-header">
      <h2>设置</h2>
      <div class="settings-actions">
        <button 
          class="btn btn-primary"
          @click="saveSettings"
        >
          <i class="fas fa-save"></i>
          <span>保存设置</span>
        </button>
      </div>
    </div>

    <div class="settings-content">
      <template v-if="isLoading">
        <div class="loading-state">
          <i class="fas fa-spinner fa-spin"></i>
          <p>加载中...</p>
        </div>
      </template>
      <template v-else>
        <div class="settings-section">
          <h3>界面设置</h3>
          <div class="settings-grid">
            <div class="setting-item">
              <label for="language">语言</label>
              <div class="setting-control">
                <select 
                  id="language"
                  v-model="settings.language"
                >
                  <option value="zh-CN">简体中文</option>
                  <option value="en-US">English</option>
                </select>
              </div>
            </div>

            <div class="setting-item">
              <label for="theme">主题</label>
              <div class="setting-control">
                <select 
                  id="theme"
                  v-model="settings.theme"
                >
                  <option value="dark">深色</option>
                  <option value="light">浅色</option>
                </select>
              </div>
            </div>
          </div>
        </div>

        <div class="settings-section">
          <h3>行为设置</h3>
          <div class="settings-grid">
            <div class="setting-item">
              <label for="auto-update">自动更新</label>
              <div class="setting-control checkbox-control">
                <input 
                  type="checkbox" 
                  id="auto-update"
                  v-model="settings.autoUpdate"
                />
                <span>启动时检查更新</span>
              </div>
            </div>

            <div class="setting-item">
              <label for="minimize-to-tray">最小化到托盘</label>
              <div class="setting-control checkbox-control">
                <input 
                  type="checkbox" 
                  id="minimize-to-tray"
                  v-model="settings.minimizeToTray"
                />
                <span>关闭时最小化到托盘</span>
              </div>
            </div>
          </div>
        </div>

        <div class="settings-section">
          <h3>游戏设置</h3>
          <div class="settings-grid">
            <div class="setting-item">
              <label for="player-name">玩家名称</label>
              <div class="setting-control">
                <input 
                  type="text" 
                  id="player-name"
                  v-model="settings.playerName"
                  placeholder="输入你的游戏角色名称"
                  class="form-control"
                />
              </div>
            </div>
          </div>
        </div>
      </template>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted } from 'vue'

interface Settings {
  language: string;
  theme: string;
  autoUpdate: boolean;
  minimizeToTray: boolean;
  playerName: string;
}

const props = defineProps<{
  isActive?: boolean;
}>();

// 状态管理
const settings = ref<Settings>({
  language: 'zh-CN',
  theme: 'dark',
  autoUpdate: true,
  minimizeToTray: true,
  playerName: '',
});
const isLoading = ref(true);

// 生命周期钩子
onMounted(() => {
  loadSettings();
});

// 加载设置
const loadSettings = async () => {
  try {
    isLoading.value = true;
    
    // 加载配置
    const languageResult = await window.api.getConfig<string>('launcher.language');
    const themeResult = await window.api.getConfig<string>('launcher.theme');
    const autoUpdateResult = await window.api.getConfig<boolean>('launcher.autoUpdate');
    const minimizeToTrayResult = await window.api.getConfig<boolean>('launcher.minimizeToTray');
    const playerNameResult = await window.api.getConfig<string>('launcher.playerName');

    settings.value = {
      language: languageResult.success ? languageResult.value : 'zh-CN',
      theme: themeResult.success ? themeResult.value : 'dark',
      autoUpdate: autoUpdateResult.success ? autoUpdateResult.value : true,
      minimizeToTray: minimizeToTrayResult.success ? minimizeToTrayResult.value : true,
      playerName: playerNameResult.success ? playerNameResult.value : '',
    };

    emit('update-status', '设置已加载');
  } catch (error) {
    console.error('加载设置失败:', error);
    emit('update-status', '加载设置失败');
  } finally {
    isLoading.value = false;
  }
};

// 保存设置
const saveSettings = async () => {
  try {
    emit('update-status', '正在保存设置...');

    // 保存配置
    await window.api.setConfig('launcher.language', settings.value.language);
    await window.api.setConfig('launcher.theme', settings.value.theme);
    await window.api.setConfig('launcher.autoUpdate', settings.value.autoUpdate);
    await window.api.setConfig('launcher.minimizeToTray', settings.value.minimizeToTray);
    await window.api.setConfig('launcher.playerName', settings.value.playerName);

    emit('update-status', '设置保存成功');
  } catch (error) {
    console.error('保存设置失败:', error);
    emit('update-status', '保存设置失败');
  }
};

// 辅助函数：获取emit实例
const emit = defineEmits<{
  (e: 'update-status', message: string): void;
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

.settings-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 20px;
  padding-bottom: 20px;
  border-bottom: 1px solid var(--border-color);
}

.settings-header h2 {
  margin: 0;
  color: var(--text-primary);
  font-size: 20px;
  font-weight: 600;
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

.settings-content {
  margin-top: 20px;
}

.loading-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  height: 200px;
  color: var(--text-secondary);
}

.loading-state i {
  font-size: 32px;
  margin-bottom: 16px;
  color: var(--text-secondary);
}

.settings-section {
  background-color: var(--bg-card);
  border-radius: var(--border-radius-lg);
  padding: 20px;
  margin-bottom: 20px;
  box-shadow: var(--shadow-sm);
  border: 1px solid var(--border-color);
}

.settings-section h3 {
  margin: 0 0 20px 0;
  color: var(--text-primary);
  font-size: 16px;
  font-weight: 600;
  padding-bottom: 12px;
  border-bottom: 1px solid var(--border-color);
}

.settings-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(400px, 1fr));
  gap: 16px;
}

.setting-item {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.setting-item label {
  font-size: 14px;
  color: var(--text-primary);
  font-weight: 500;
}

.setting-control {
  display: flex;
  gap: 8px;
  align-items: center;
}

.setting-control select,
.setting-control input[type="text"] {
  padding: 8px 12px;
  border: 1px solid var(--border-color);
  border-radius: var(--border-radius);
  background-color: var(--bg-tertiary);
  color: var(--text-primary);
  font-size: 14px;
  min-width: 150px;
}

.checkbox-control {
  display: flex;
  align-items: center;
  gap: 8px;
}

.checkbox-control input[type="checkbox"] {
  accent-color: var(--primary-color);
  width: 16px;
  height: 16px;
}

.checkbox-control span {
  font-size: 14px;
  color: var(--text-secondary);
}

/* 响应式设计 */
@media (max-width: 768px) {
  .settings-header {
    flex-direction: column;
    align-items: stretch;
    gap: 15px;
  }
  
  .setting-item {
    flex-direction: column;
    align-items: stretch;
    gap: 8px;
    text-align: left;
  }
  
  .setting-control {
    justify-content: flex-start;
  }
}
</style>