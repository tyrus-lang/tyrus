<template>
  <div class="link-card">
    <h3><slot name="title"></slot></h3>
    <p><slot name="description"></slot></p>
  </div>
</template>

<script setup>
defineProps({
  url: { type: String, required: true }
})
</script>

<style scoped>
.link-card { border: 1px solid #3eaf7c; padding: 15px; border-radius: 8px; }
</style>
