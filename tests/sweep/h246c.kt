class SortedBox<T : Comparable<T>>(initial: List<T> = emptyList()) {
    private val items = ArrayList<T>()

    init {
        initial.forEach { add(it) }
    }

    fun add(x: T) {
        var i = items.size
        while (i > 0 && items[i - 1] > x) i--
        items.add(i, x)
    }

    fun min(): T? = items.firstOrNull()

    fun max(): T? = items.lastOrNull()

    fun range(lo: T, hi: T): List<T> = items.filter { it >= lo && it <= hi }

    override fun toString(): String = items.joinToString(prefix = "[", postfix = "]")
}

class Pair2<out A, out B>(val a: A, val b: B) {
    fun swap(): Pair2<B, A> = Pair2(b, a)

    override fun toString() = "<$a|$b>"
}

fun <K, V, R> Map<K, V>.mapAll(f: (K, V) -> R): List<R> = map { (k, v) -> f(k, v) }

fun <T : Comparable<T>, U> maxBy2(xs: List<T>, key: (T) -> U): Pair2<T, U>? where U : Comparable<U> {
    if (xs.isEmpty()) return null
    var best = xs[0]
    var bestKey = key(best)
    for (x in xs.drop(1)) {
        val k = key(x)
        if (k > bestKey) {
            best = x
            bestKey = k
        }
    }
    return Pair2(best, bestKey)
}

fun <A, B, C> zip3Custom(a: List<A>, b: List<B>, c: List<C>): List<Triple<A, B, C>> {
    val n = minOf(a.size, b.size, c.size)
    return (0 until n).map { Triple(a[it], b[it], c[it]) }
}

open class Animal(val name: String) : Comparable<Animal> {
    override fun compareTo(other: Animal): Int = name.compareTo(other.name)

    override fun toString() = "Animal($name)"
}

class Dog(name: String, val good: Boolean) : Animal(name)

fun <T> T.twice(f: (T) -> T): T = f(f(this))

fun <T : Number> sumAsDouble(xs: Iterable<T>): Double {
    var total = 0.0
    for (x in xs) total += x.toDouble()
    return total
}

fun main() {
    val box = SortedBox(listOf(5, 1, 4))
    box.add(3)
    box.add(-2)
    println(box)
    println("${box.min()} ${box.max()} ${box.range(1, 4)}")
    val words = SortedBox(listOf("pear", "apple"))
    words.add("fig")
    println(words)
    println(words.range("b", "g"))
    val empty = SortedBox<Char>()
    println(empty.min() ?: '?')

    val p = Pair2(1, "one")
    println(p)
    println(p.swap())
    println(p.swap().swap().a + 10)

    val m = mapOf("a" to 1, "b" to 2)
    println(m.mapAll { k, v -> "$k=${v * v}" })

    println(maxBy2(listOf("kiwi", "banana", "fig")) { it.length })
    println(maxBy2(emptyList<String>()) { it.length })
    println(maxBy2(listOf(3, 9, 2)) { -it })

    println(zip3Custom(listOf(1, 2, 3), listOf("x", "y"), listOf(true, false, true)))

    val dogs = listOf(Dog("rex", true), Dog("ace", false), Dog("max", true))
    println(dogs.sorted())
    println(dogs.maxOrNull())
    println(dogs.filter { it.good }.map { it.name })
    val sb = SortedBox(dogs)
    println(sb.min()?.name)

    println(3.twice { it * 4 })
    println("ab".twice { it + it })
    println(sumAsDouble(listOf(1, 2, 3)))
    println(sumAsDouble(listOf(1.5f, 2.25f)))
    println(sumAsDouble(setOf(10L, 20L)))
}
