<template>
  <aside class="sidebar">
    <div class="sidebar-header">
      <div class="logo">
        <i class="fas fa-gamepad"></i>
        <span>DayZ Launcher</span>
      </div>
    </div>
    <nav class="sidebar-nav">
      <button 
        class="nav-item" 
        :class="{ active: currentView === 'home' }"
        data-view="home"
        @click="$emit('switch-view', 'home')"
      >
        <i class="fas fa-home"></i>
        <span>主页</span>
      </button>
      <button 
        class="nav-item" 
        :class="{ active: currentView === 'mods' }"
        data-view="mods"
        @click="$emit('switch-view', 'mods')"
      >
        <i class="fas fa-puzzle-piece"></i>
        <span>模组</span>
      </button>
      <button 
        class="nav-item" 
        :class="{ active: currentView === 'servers' }"
        data-view="servers"
        @click="$emit('switch-view', 'servers')"
      >
        <i class="fas fa-server"></i>
        <span>服务器</span>
      </button>
      <button 
        class="nav-item" 
        :class="{ active: currentView === 'settings' }"
        data-view="settings"
        @click="$emit('switch-view', 'settings')"
      >
        <i class="fas fa-cog"></i>
        <span>设置</span>
      </button>
    </nav>
    <div class="sidebar-footer">
      <button 
        class="icon-btn" 
        id="theme-toggle" 
        title="切换主题"
        @click="$emit('toggle-theme')"
      >
        <i :class="theme === 'dark' ? 'fas fa-sun' : 'fas fa-moon'"></i>
      </button>
    </div>
  </aside>
</template>

<script setup lang="ts">
defineProps<{
  currentView: string;
  theme: 'dark' | 'light';
}>();

defineEmits<{
  (e: 'switch-view', view: string): void;
  (e: 'toggle-theme'): void;
}>();
</script>

<style scoped>
/* 组件级样式 */
.sidebar {
  width: var(--sidebar-width);
  background-color: var(--bg-secondary);
  color: var(--text-primary);
  border-right: 1px solid var(--border-color);
  display: flex;
  flex-direction: column;
  height: 100vh;
  position: relative;
}

.sidebar-header {
  padding: 24px 20px;
  border-bottom: 1px solid var(--border-color);
}

.logo {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 18px;
  font-weight: 600;
  color: var(--text-primary);
}

.logo i {
  font-size: 20px;
  color: var(--primary-color);
}

.sidebar-nav {
  flex: 1;
  padding: 16px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.nav-item {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  padding: 12px 16px;
  background: none;
  border: none;
  color: var(--text-secondary);
  cursor: pointer;
  border-radius: var(--border-radius);
  transition: var(--transition);
  text-align: left;
  font-size: 14px;
  font-weight: 500;
}

.nav-item:hover {
  background-color: var(--bg-hover);
  color: var(--text-primary);
}

.nav-item.active {
  background-color: var(--bg-active);
  color: white;
}

.nav-item i {
  font-size: 16px;
  width: 20px;
  text-align: center;
}

.sidebar-footer {
  padding: 16px;
  border-top: 1px solid var(--border-color);
  display: flex;
  justify-content: center;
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
}

.icon-btn:hover {
  background-color: var(--bg-hover);
  color: var(--text-primary);
}
</style>