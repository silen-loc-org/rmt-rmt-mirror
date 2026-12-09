// Generics with bounds, variance, and a generic box with comparable helpers.
class Box<out T>(val item: T) {
    fun <R> map(f: (T) -> R): Box<R> = Box(f(item))
    override fun toString(): String = "Box($item)"
}

class SortedBag<T : Comparable<T>>(items: Collection<T>) {
    private val sorted: List<T> = items.sorted()
    fun smallest(): T? = sorted.firstOrNull()
    fun largest(): T? = sorted.lastOrNull()
    fun between(lo: T, hi: T): List<T> = sorted.filter { it >= lo && it <= hi }
}

fun <T : Comparable<T>> clamp(value: T, lo: T, hi: T): T =
    if (value < lo) lo else if (value > hi) hi else value

fun <K, V : Any> indexBy(keys: List<K>, make: (K) -> V?): Map<K, V> {
    val out = LinkedHashMap<K, V>()
    for (k in keys) {
        val v = make(k)
        if (v != null) out[k] = v
    }
    return out
}

fun <T> List<T>.secondOrNull(): T? = if (size >= 2) this[1] else null

fun sumAll(items: List<out Number>): Double {
    var s = 0.0
    for (n in items) s += n.toDouble()
    return s
}

fun main() {
    val b = Box(21).map { it * 2 }.map { "v=$it" }
    println(b)
    println(Box("x").item.length)
    val bag = SortedBag(listOf(5, 3, 9, 1, 7))
    println(bag.smallest().toString() + " " + bag.largest())
    println(bag.between(3, 7))
    println(SortedBag<String>(emptyList()).smallest())
    println(clamp(15, 0, 10))
    println(clamp("m", "a", "k"))
    println(clamp(2.5, 1.0, 3.0))
    val idx = indexBy(listOf("a", "bb", "ccc")) { if (it.length % 2 == 1) it.length * 100 else null }
    println(idx)
    println(listOf(10, 20).secondOrNull())
    println(listOf<String>().secondOrNull())
    println(sumAll(listOf(1, 2.5f, 3L)))
    val boxes: List<Box<Number>> = listOf(Box(1), Box(2.0))
    println(boxes)
}
