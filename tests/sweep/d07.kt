// Generic interfaces with several implementations, dispatched through the interface type.
interface Repository<K, V> {
    fun find(key: K): V?
    fun store(key: K, value: V)
    fun all(): List<Pair<K, V>>
}

class MemoryRepo<K : Comparable<K>, V> : Repository<K, V> {
    private val data = sortedMapOf<K, V>()
    override fun find(key: K): V? = data[key]
    override fun store(key: K, value: V) {
        data[key] = value
    }
    override fun all(): List<Pair<K, V>> = data.map { it.key to it.value }
}

class LoggingRepo<K, V>(private val inner: Repository<K, V>) : Repository<K, V> {
    val log = ArrayList<String>()
    override fun find(key: K): V? {
        log.add("find $key")
        return inner.find(key)
    }
    override fun store(key: K, value: V) {
        log.add("store $key=$value")
        inner.store(key, value)
    }
    override fun all(): List<Pair<K, V>> = inner.all()
}

class CountingRepo<V> : Repository<String, V> {
    private val map = LinkedHashMap<String, V>()
    var misses = 0
        private set
    override fun find(key: String): V? {
        val v = map[key]
        if (v == null) misses++
        return v
    }
    override fun store(key: String, value: V) {
        map[key] = value
    }
    override fun all(): List<Pair<String, V>> = map.entries.map { Pair(it.key, it.value) }
}

fun <K, V> fill(repo: Repository<K, V>, entries: List<Pair<K, V>>) {
    for ((k, v) in entries) repo.store(k, v)
}

fun <K, V> lookupAll(repo: Repository<K, V>, keys: List<K>): List<V?> = keys.map { repo.find(it) }

fun main() {
    val mem = MemoryRepo<Int, String>()
    fill(mem, listOf(3 to "c", 1 to "a", 2 to "b"))
    println(mem.all())
    println(mem.find(2))
    println(mem.find(9))
    println(lookupAll(mem, listOf(1, 9, 3)))

    val logged = LoggingRepo<Int, String>(mem)
    logged.store(4, "d")
    println(logged.find(4))
    println(logged.find(5))
    println(logged.log)
    println(logged.all().last())

    val counting = CountingRepo<Double>()
    fill(counting, listOf("pi" to 3.14, "e" to 2.71))
    println(lookupAll(counting, listOf("pi", "tau", "e")))
    println(counting.misses)
    println(counting.all())

    val asRepo: Repository<String, Long> = object : Repository<String, Long> {
        private val seen = HashSet<String>()
        override fun find(key: String): Long? = if (key in seen) key.length.toLong() else null
        override fun store(key: String, value: Long) {
            seen.add(key)
        }
        override fun all(): List<Pair<String, Long>> = seen.sorted().map { it to it.length.toLong() }
    }
    fill(asRepo, listOf("hi" to 1L, "there" to 2L))
    println(lookupAll(asRepo, listOf("hi", "no", "there")))
    println(asRepo.all())

    val repos: List<Repository<Int, String>> = listOf(mem, MemoryRepo())
    for (r in repos) {
        r.store(10, "ten")
        println(r.find(10) + "/" + r.all().size)
    }
    val nullableRepo = MemoryRepo<String, Char?>()
    nullableRepo.store("x", null)
    nullableRepo.store("y", 'y')
    println(nullableRepo.all())
    println(nullableRepo.find("x"))
    println(nullableRepo.find("y"))
    println(nullableRepo.find("z"))
}
