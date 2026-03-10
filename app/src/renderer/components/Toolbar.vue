<template>
  <header class="toolbar">
    <div class="toolbar-left">
      <div class="status-indicator" id="status-indicator">
        <span class="status-dot"></span>
        <span class="status-text">{{ statusMessage }}</span>
      </div>
    </div>
    <div class="toolbar-right">
      <button 
        class="icon-btn" 
        id="theme-toggle" 
        title="切换主题"
        @click="$emit('toggle-theme')"
      >
        <i :class="theme === 'dark' ? 'fas fa-sun' : 'fas fa-moon'"></i>
      </button>
      <button 
        class="icon-btn" 
        id="minimize-btn" 
        title="最小化"
        @click="handleMinimize"
      >
        <i class="fas fa-minus"></i>
      </button>
      <button 
        class="icon-btn" 
        id="maximize-btn" 
        title="全屏"
        @click="handleMaximize"
      >
        <i class="fas fa-expand"></i>
      </button>
      <button 
        class="icon-btn" 
        id="close-btn" 
        title="关闭"
        @click="handleClose"
      >
        <i class="fas fa-times"></i>
      </button>
    </div>
  </header>
</template>

<script setup lang="ts">
import { ref } from 'vue'

const props = defineProps<{
  statusMessage: string;
  theme: 'dark' | 'light';
}>();

defineEmits<{
  (e: 'toggle-theme'): void;
}>();

const handleMinimize = () => {
  if (window.electron) {
    window.electron.minimizeWindow();
  }
};

const handleClose = async () => {
  if (window.electron) {
    try {
      const minimizeToTrayResult = await window.api.getConfig<boolean>('launcher.minimizeToTray');
      if (minimizeToTrayResult.success && minimizeToTrayResult.value) {
        window.electron.hideWindow();
      } else {
        window.electron.closeWindow();
      }
    } catch (error) {
      window.electron.closeWindow();
    }
  }
};

const handleMaximize = () => {
  if (window.electron) {
    window.electron.maximizeWindow();
  }
};
</script>

<style scoped>
/* 组件级样式 */
.toolbar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  height: var(--toolbar-height);
  padding: 0 20px;
  background-color: var(--bg-secondary);
  border-bottom: 1px solid var(--border-color);
  box-shadow: var(--shadow-sm);
  -webkit-app-region: drag;
  user-select: none;
}

.toolbar-left {
  flex: 1;
  display: flex;
  align-items: center;
  gap: 16px;
}

.status-indicator {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 12px;
  background-color: var(--bg-tertiary);
  border-radius: var(--border-radius);
  white-space: nowrap;
  max-width: 400px;
}

.status-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background-color: var(--success-color);
}

.status-dot.disconnected {
  background-color: var(--danger-color);
}

.status-dot.connecting {
  background-color: var(--warning-color);
}

.status-text {
  font-size: 12px;
  color: var(--text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 350px;
}

.toolbar-right {
  display: flex;
  align-items: center;
  gap: 8px;
  -webkit-app-region: no-drag;
}

.icon-btn {
  width: 32px;
  height: 32px;
  display: flex;
  align-items: center;
  justify-content: center;
  background: none;
  border: none;
  color: var(--text-secondary);
  cursor: pointer;
  border-radius: var(--border-radius);
  transition: var(--transition);
  -webkit-app-region: no-drag;
}

.icon-btn:hover {
  background-color: var(--bg-hover);
  color: var(--text-primary);
}

#close-btn:hover {
  background-color: var(--danger-color);
  color: white;
}
</style>