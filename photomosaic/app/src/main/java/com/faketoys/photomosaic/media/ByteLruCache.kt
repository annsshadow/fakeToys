package com.faketoys.photomosaic.media

/**
 * Thread-safe LRU cache bounded both by an accounted byte budget and a maximum entry count.
 *
 * Byte sizes are supplied by [sizeOf]; eviction always removes the least-recently-used entries first and runs
 * [onEvict] for every removed value (used to recycle export bitmaps). Pure Kotlin so both the preview cache (L2)
 * and the export cache (L3) share the same JVM-tested accounting.
 */
class ByteLruCache<K : Any, V : Any>(
    maxBytes: Long,
    private val maxEntries: Int,
    private val sizeOf: (K, V) -> Long,
    private val onEvict: (K, V) -> Unit = { _, _ -> },
) {
    private val lock = Any()
    private val map = LinkedHashMap<K, V>(16, 0.75f, true)
    private var capacityBytes: Long = maxBytes.coerceAtLeast(0L)

    var currentBytes: Long = 0L
        private set

    val maxBytes: Long get() = synchronized(lock) { capacityBytes }

    val size: Int get() = synchronized(lock) { map.size }

    fun get(key: K): V? = synchronized(lock) { map[key] }

    /**
     * Stores [value] when it fits. Returns false when the single entry exceeds the byte budget or the cache allows
     * no entries; the cache is left untouched in that case.
     */
    fun put(key: K, value: V): Boolean {
        synchronized(lock) {
            val bytes = sizeOf(key, value)
            if (maxEntries <= 0 || bytes < 0L || bytes > capacityBytes) return false
            val existing = map.remove(key)
            if (existing != null) {
                currentBytes -= sizeOf(key, existing)
                onEvict(key, existing)
            }
            while (map.isNotEmpty() && (currentBytes + bytes > capacityBytes || map.size >= maxEntries)) {
                evictOldest()
            }
            map[key] = value
            currentBytes += bytes
            return true
        }
    }

    fun remove(key: K): V? {
        synchronized(lock) {
            val removed = map.remove(key) ?: return null
            currentBytes -= sizeOf(key, removed)
            onEvict(key, removed)
            return removed
        }
    }

    fun clear() {
        synchronized(lock) {
            if (map.isEmpty()) return
            val iterator = map.entries.iterator()
            while (iterator.hasNext()) {
                val entry = iterator.next()
                iterator.remove()
                onEvict(entry.key, entry.value)
            }
            currentBytes = 0L
        }
    }

    /** Changes the byte budget and immediately evicts LRU entries until the cache fits again. */
    fun setCapacityBytes(newCapacity: Long) {
        synchronized(lock) {
            capacityBytes = newCapacity.coerceAtLeast(0L)
            while (map.isNotEmpty() && (currentBytes > capacityBytes || map.size > maxEntries)) {
                evictOldest()
            }
        }
    }

    /** Evicts LRU entries until [currentBytes] is at most [targetBytes]. */
    fun trimTo(targetBytes: Long) {
        synchronized(lock) {
            val target = targetBytes.coerceAtLeast(0L)
            while (map.isNotEmpty() && currentBytes > target) {
                evictOldest()
            }
        }
    }

    /** Keys from least- to most-recently used (diagnostics/tests). */
    fun keysInAccessOrder(): List<K> = synchronized(lock) { map.keys.toList() }

    private fun evictOldest() {
        val iterator = map.entries.iterator()
        if (!iterator.hasNext()) return
        val entry = iterator.next()
        iterator.remove()
        currentBytes -= sizeOf(entry.key, entry.value)
        onEvict(entry.key, entry.value)
    }
}
