// Value class over Long as map keys and values, buildMap, getOrPut and nested generic maps.
@JvmInline
value class UserId(val raw: Long)

@JvmInline
value class Balance(val cents: Long) {
    fun add(delta: Long): Balance = Balance(cents + delta)
}

class Ledger {
    private val accounts = LinkedHashMap<UserId, Balance>()
    private val history = LinkedHashMap<UserId, MutableList<Long>>()

    fun open(id: UserId, initial: Long) {
        accounts[id] = Balance(initial)
    }

    fun post(id: UserId, delta: Long): Balance? {
        val current = accounts[id] ?: return null
        val next = current.add(delta)
        accounts[id] = next
        history.getOrPut(id) { mutableListOf() }.add(delta)
        return next
    }

    fun balances(): Map<UserId, Balance> = accounts

    fun deltas(id: UserId): List<Long> = history[id] ?: emptyList()
}

fun <K, V : Any> indexBy(values: List<V>, key: (V) -> K): Map<K, V> = buildMap {
    for (v in values) put(key(v), v)
}

fun <T> nestedMap(keys: List<T>): Map<T, Map<Int, T>> {
    val out = LinkedHashMap<T, Map<Int, T>>()
    for ((i, k) in keys.withIndex()) out[k] = mapOf(i to k)
    return out
}

fun main() {
    val ada = UserId(1L)
    val bob = UserId(42L)
    val ledger = Ledger()
    ledger.open(ada, 1000L)
    ledger.open(bob, 0L)
    println(ledger.post(ada, -250L))
    println(ledger.post(bob, 75L))
    println(ledger.post(UserId(9L), 1L))
    println(ledger.balances())
    println(ledger.deltas(ada))
    println(ledger.deltas(UserId(7L)))
    println(ledger.balances().keys.map { it.raw * 2 })

    val counts = HashMap<UserId, Int>()
    for (id in listOf(ada, bob, ada, ada)) counts[id] = (counts[id] ?: 0) + 1
    println(counts[ada])
    println(counts.getValue(bob))
    println(counts.keys.sortedBy { it.raw })

    val index = indexBy(listOf(ada, bob)) { it.raw.toString() }
    println(index)
    println(index["42"])
    println(index.containsKey("3"))

    val built = buildMap<UserId, Balance> {
        put(ada, Balance(5L))
        putIfAbsent(ada, Balance(6L))
        put(bob, Balance(-7L))
    }
    println(built)
    println(built.values.sumOf { it.cents })

    println(nestedMap(listOf(ada, bob)))
    println(nestedMap(listOf("x", "y")))
    val lookup: Map<UserId, Balance?> = mapOf(ada to null, bob to Balance(3L))
    println(lookup)
    println(lookup[ada])
    println(lookup[bob]?.cents)
    println(lookup.filterValues { it != null })
    println(Balance(10L).add(5L).add(-20L))
    println(listOf(Balance(1L), Balance(2L)).map { it.cents })
    println(mapOf(Balance(1L) to ada))
    println(ada.raw + bob.raw)
    println(Long.MAX_VALUE.let { UserId(it) })
    println(UserId(-1L).raw ushr 60)
    val pairs = listOf(ada to Balance(0L), bob to Balance(9L))
    println(pairs.toMap())
    println(pairs.unzip().second)
}
