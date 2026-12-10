// A cache of Long-valued value classes: getOrPut, computeIfAbsent-style helpers and generic memoization.
@JvmInline
value class Handle(val id: Long)

class Memo<K, V>(private val compute: (K) -> V) {
    private val cache = LinkedHashMap<K, V>()
    var computed = 0
        private set

    fun get(key: K): V = cache.getOrPut(key) {
        computed++
        compute(key)
    }

    fun keys(): List<K> = cache.keys.toList()
}

fun <K, V> memoPair(f: (K) -> V): Pair<Memo<K, V>, (K) -> V> {
    val memo = Memo(f)
    return Pair(memo, { k: K -> memo.get(k) })
}

fun slowSquare(h: Handle): Handle = Handle(h.id * h.id)

fun fibMemo(): Memo<Int, Long> {
    lateinit var self: Memo<Int, Long>
    self = Memo { n -> if (n < 2) n.toLong() else self.get(n - 1) + self.get(n - 2) }
    return self
}

fun main() {
    val squares = Memo(::slowSquare)
    println(squares.get(Handle(3)))
    println(squares.get(Handle(3)))
    println(squares.get(Handle(-4)))
    println(squares.computed)
    println(squares.keys())

    val lengths = Memo<String, Int> { it.length }
    println(listOf("aa", "b", "aa").map { lengths.get(it) })
    println(lengths.computed)

    val (memo, fn) = memoPair<Long, Handle> { Handle(it + 100L) }
    println(fn(1L))
    println(fn(1L))
    println(memo.computed)

    val fib = fibMemo()
    println(fib.get(30))
    println(fib.get(10))
    println(fib.computed)

    val byChar = Memo<Char, Handle?> { c -> if (c.isDigit()) Handle(c.digitToInt().toLong()) else null }
    println("a1b2".map { byChar.get(it) })
    println(byChar.keys())
    println(byChar.get('1')?.id)

    val boolMemo = Memo<Int, Boolean> { it % 3 == 0 }
    println((1..6).map { boolMemo.get(it) })
    println(boolMemo.computed)

    val counts = HashMap<Handle, Int>()
    for (h in listOf(Handle(5L), Handle(5L), Handle(6L))) {
        counts.merge(h, 1) { a, b -> a + b }
    }
    println(counts.values.sorted())
    println(counts[Handle(5L)])

    val doubles = Memo<Double, Double> { Math.sqrt(it) }
    println(doubles.get(16.0))
    println(doubles.get(2.25))
    println(doubles.keys())
    val longList = Memo<Int, List<Long>> { n -> List(n) { it.toLong() * 1_000_000_000L } }
    println(longList.get(3))
    println(longList.get(0).isEmpty())
    println(longList.computed)
}
