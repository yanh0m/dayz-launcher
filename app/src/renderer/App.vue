<template>
  <div id="app" :class="theme === 'dark' ? 'dark-theme' : 'light-theme'">
    <Sidebar 
      :current-view="currentView" 
      @switch-view="switchView" 
      :theme="theme"
      @toggle-theme="toggleTheme"
    />
    <div class="main-content">
      <Toolbar 
        :status-message="statusMessage" 
        :theme="theme"
        @toggle-theme="toggleTheme"
      />
      <div class="content-area">
        <HomePage 
          @update-status="updateStatus"
          @update-game-status="updateGameStatus"
          :game-status="gameStatus"
          @switch-view="switchView"
          :is-active="currentView === 'home'"
          v-show="currentView === 'home'"
        />
        <ModsPage 
          ref="modsPageRef"
          @update-status="updateStatus"
          :is-active="currentView === 'mods'"
          v-show="currentView === 'mods'"
        />
        <ServersPage 
          @update-status="updateStatus"
          @server-connected="handleServerConnected"
          :is-active="currentView === 'servers'"
          v-show="currentView === 'servers'"
        />
        <SettingsPage 
          @update-status="updateStatus"
          :is-active="currentView === 'settings'"
          v-show="currentView === 'settings'"
        />
      </div>

    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted } from 'vue'
import Sidebar from './components/Sidebar.vue'
import Toolbar from './components/Toolbar.vue'
import HomePage from './components/pages/HomePage.vue'
import ModsPage from './components/pages/ModsPage.vue'
import SettingsPage from './components/pages/SettingsPage.vue'
import ServersPage from './components/pages/ServersPage.vue'

// 状态管理
const currentView = ref<string>('home')
const statusMessage = ref<string>('准备就绪')
const gameStatus = ref<'running' | 'stopped' | 'error'>('stopped')
const currentGamePID = ref<number | null>(null)
const theme = ref<'dark' | 'light'>('dark')

// 组件引用
const modsPageRef = ref<InstanceType<typeof ModsPage> | null>(null)

// 方法定义
const switchView = (view: string) => {
  currentView.value = view
}

const toggleTheme = () => {
  theme.value = theme.value === 'dark' ? 'light' : 'dark'
  // 保存主题到本地存储
  localStorage.setItem('theme', theme.value)
}

const updateStatus = (message: string) => {
  statusMessage.value = message
}

const updateGameStatus = (status: 'running' | 'stopped' | 'error', pid?: number) => {
  gameStatus.value = status
  currentGamePID.value = pid || null
}

// 处理服务器连接事件
const handleServerConnected = async () => {
  // 调用ModsPage的refreshModStates方法刷新模组开关状态
  if (modsPageRef.value) {
    await modsPageRef.value.refreshModStates()
  }
}

// 生命周期钩子
onMounted(() => {
  // 从本地存储加载主题
  const savedTheme = localStorage.getItem('theme') as 'dark' | 'light' | null
  if (savedTheme) {
    theme.value = savedTheme
  }
})
</script>

<style scoped>
/* 组件级样式 */
#app {
  display: flex;
  height: 100vh;
  width: 100vw;
  overflow: hidden;
}

.main-content {
  flex: 1;
  display: flex;
  flex-direction: column;
  min-width: 0;
  overflow: hidden;
}

.content-area {
  flex: 1;
  overflow: hidden;
  position: relative;
}

.content-area > * {
  height: 100%;
  overflow-y: auto;
  padding: 24px;
}
</style>