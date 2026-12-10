// Generic container with bounded type parameter and where clause: a sorted bag, a min-max range, and a bounded box.
class SortedBag<T : Comparable<T>>(initial: Collection<T> = emptyList()) : Iterable<T> {
    private val items = ArrayList<T>()

    init {
        for (x in initial) add(x)
    }

    fun add(x: T) {
        var i = items.size
        while (i > 0 && items[i - 1] > x) i--
        items.add(i, x)
    }

    fun removeMin(): T? = if (items.isEmpty()) null else items.removeAt(0)

    val size: Int get() = items.size

    override fun iterator(): Iterator<T> = items.iterator()

    override fun toString(): String = items.joinToString(prefix = "Bag(", postfix = ")")
}

data class Range<T>(val lo: T, val hi: T) where T : Comparable<T> {
    init {
        require(lo <= hi) { "bad range: $lo > $hi" }
    }

    operator fun contains(x: T): Boolean = x >= lo && x <= hi

    fun <R : Comparable<R>> mapBounds(f: (T) -> R): Range<R> = Range(f(lo), f(hi))
}

class Bounded<T>(val value: T) where T : Number, T : Comparable<T> {
    fun doubled(): Double = value.toDouble() * 2

    fun isAbove(other: Bounded<T>): Boolean = value.compareTo(other.value) > 0
}

fun <T> merge(a: SortedBag<T>, b: SortedBag<T>): SortedBag<T> where T : Comparable<T> {
    val out = SortedBag<T>()
    a.forEach { out.add(it) }
    b.forEach { out.add(it) }
    return out
}

fun main() {
    val bag = SortedBag(listOf(5, 1, 4))
    bag.add(3)
    println(bag)
    println(bag.size)
    println(bag.removeMin())
    println(bag)
    println(bag.map { it * it })

    val words = SortedBag<String>()
    for (w in listOf("pear", "apple", "fig")) words.add(w)
    println(words)
    println(words.first())

    val combined = merge(bag, SortedBag(listOf(10, 0)))
    println(combined)
    println(SortedBag<Int>().removeMin())

    val r = Range(1, 10)
    println(5 in r)
    println(11 in r)
    println(r.mapBounds { it * 3 })
    println(Range("b", "d").mapBounds { it.uppercase() })
    println(runCatching { Range(9, 2) }.exceptionOrNull()?.message)

    val b1 = Bounded(3)
    val b2 = Bounded(7)
    println(b1.doubled() + b2.doubled())
    println(b1.isAbove(b2))
    println(Bounded(2.5).doubled())
    println(Bounded(7L).isAbove(Bounded(1L)))
}
