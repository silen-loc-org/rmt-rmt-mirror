// Generic containers with bounded type parameters (`T : Comparable<T>`) and their algorithms.
class SortedBox<T : Comparable<T>>(initial: List<T> = emptyList()) {
    private val items = ArrayList<T>()

    init {
        for (x in initial) insert(x)
    }

    fun insert(x: T) {
        var i = 0
        while (i < items.size && items[i] < x) i++
        items.add(i, x)
    }

    fun min(): T? = items.firstOrNull()
    fun max(): T? = items.lastOrNull()
    fun median(): T? = if (items.isEmpty()) null else items[items.size / 2]
    fun toList(): List<T> = items.toList()
}

fun <T : Comparable<T>> clamp(x: T, lo: T, hi: T): T = when {
    x < lo -> lo
    x > hi -> hi
    else -> x
}

fun <T : Comparable<T>> maxOfPair(a: T, b: T): T = if (a >= b) a else b

fun <T : Comparable<T>> isSorted(xs: List<T>): Boolean {
    for (i in 1 until xs.size) if (xs[i - 1] > xs[i]) return false
    return true
}

data class Version(val major: Int, val minor: Int) : Comparable<Version> {
    override fun compareTo(other: Version): Int =
        if (major != other.major) major.compareTo(other.major) else minor.compareTo(other.minor)

    override fun toString(): String = "v$major.$minor"
}

fun main() {
    val ints = SortedBox(listOf(5, 1, 4))
    ints.insert(3)
    println(ints.toList())
    println(ints.min())
    println(ints.max())
    println(ints.median())
    val words = SortedBox(listOf("pear", "apple", "fig"))
    println(words.toList())
    println(words.median())
    val empty = SortedBox<Long>()
    println(empty.min())
    println(empty.median())
    val chars = SortedBox(listOf('q', 'b', 'x'))
    println(chars.toList())
    println(chars.max())
    val versions = SortedBox(listOf(Version(1, 2), Version(0, 9), Version(1, 0)))
    println(versions.toList())
    println(versions.max())
    println(clamp(15, 0, 10))
    println(clamp(-2L, 0L, 10L))
    println(clamp(0.5, 0.0, 1.0))
    println(clamp("m", "a", "k"))
    println(clamp(Version(2, 0), Version(1, 0), Version(1, 5)))
    println(maxOfPair(3, 9))
    println(maxOfPair('a', 'Z'))
    println(maxOfPair(Version(3, 1), Version(3, 0)))
    println(isSorted(listOf(1, 2, 2, 3)))
    println(isSorted(listOf("b", "a")))
    println(isSorted(versions.toList()))
    println(isSorted(emptyList<Int>()))
    val mixed: List<Comparable<*>> = listOf(1, "two")
    println(mixed)
    println(listOf(Version(1, 1), Version(1, 1)).distinct().size)
    println(listOf(Version(2, 2), Version(0, 1)).sorted())
    println(listOf(Version(2, 2), Version(0, 1)).maxOrNull())
    println(listOf(3.5, -1.0).minOrNull())
    println(Pair(Version(1, 0), 'c').first < Version(1, 1))
    val sb = SortedBox(listOf("two", "one"))
    sb.insert("three")
    println(sb.toList())
    println(sb.min()?.length)
}
