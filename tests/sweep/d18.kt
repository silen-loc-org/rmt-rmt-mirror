// buildMap and buildList with generic builders, value classes and nested collections.
@JvmInline
value class Key(val s: String)

@JvmInline
value class Level(val n: Long)

fun <T> pairsOf(xs: List<T>): List<Pair<T, T>> = buildList {
    for (i in 0 until xs.size - 1) add(xs[i] to xs[i + 1])
}

fun <K, V> groupValues(entries: List<Pair<K, V>>): Map<K, List<V>> = buildMap<K, MutableList<V>> {
    for ((k, v) in entries) {
        val bucket = getOrPut(k) { ArrayList() }
        bucket.add(v)
    }
}

fun levels(upTo: Long): List<Level> = buildList {
    var i = 1L
    while (i <= upTo) {
        add(Level(i * i))
        i *= 2
    }
}

fun index(words: List<String>): Map<Key, Int> = buildMap {
    words.forEachIndexed { i, w -> putIfAbsent(Key(w), i) }
}

fun main() {
    println(pairsOf(listOf(1, 2, 3)))
    println(pairsOf(listOf("a")))
    println(pairsOf(listOf(Key("p"), Key("q"), Key("r"))))
    println(groupValues(listOf("x" to 1, "y" to 2, "x" to 3)))
    println(groupValues(listOf(Level(1L) to 'a', Level(1L) to 'b')))
    println(levels(20))
    println(levels(0))
    println(levels(16).map { it.n })
    println(index(listOf("a", "b", "a")))
    println(index(listOf("a", "b", "a"))[Key("a")])
    val mutable = buildList<Any?> {
        add(null)
        add(Key("k"))
        add(3L)
        addAll(listOf('z', false))
    }
    println(mutable)
    println(mutable.count { it == null })
    val nested = buildList<List<Level>> {
        add(levels(2))
        add(emptyList())
    }
    println(nested)
    println(nested.map { it.size })
    val m = buildMap<String, Any> {
        put("n", 1)
        put("l", Level(5L))
        put("k", Key("kk"))
        put("nothing", listOf<Int>())
    }
    println(m)
    println(m.values.map { it::class.simpleName })
    val counted = buildMap<Char, Int> {
        for (c in "banana") put(c, (get(c) ?: 0) + 1)
    }
    println(counted)
    val built = buildList(3) {
        add(Level(9L))
        add(Level(10L))
    }
    println(built.map { it.n + 1 })
    val sets = buildMap<Int, Set<Key>> {
        put(1, setOf(Key("a"), Key("a")))
        put(2, emptySet())
    }
    println(sets)
    println(sets.getValue(1).size)
    val withDefault = buildMap<Level, String?> {
        put(Level(0L), null)
    }
    println(withDefault)
    println(withDefault[Level(0L)] ?: "absent")
    println(withDefault.containsKey(Level(0L)))
    val tripleList = buildList {
        add(Triple(Key("t"), 'c', 2.5))
    }
    println(tripleList)
    println(tripleList.single().first.s)
}
