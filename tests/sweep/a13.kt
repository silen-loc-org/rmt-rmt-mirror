// Generic containers with bounds, variance, where clauses, and reified inline helpers.
open class Animal(val name: String) : Comparable<Animal> {
    override fun compareTo(other: Animal): Int = name.compareTo(other.name)

    override fun toString(): String = "Animal($name)"
}

class Dog(name: String) : Animal(name)

class Cage<out T : Animal>(private val items: List<T>) {
    fun first(): T = items.first()

    fun all(): List<T> = items
}

class Sink<in T> {
    private val seen = mutableListOf<String>()

    fun accept(item: T) {
        seen.add(item.toString())
    }

    fun report(): String = seen.joinToString(";")
}

class SortedBag<T : Comparable<T>> {
    private val data = ArrayList<T>()

    fun add(item: T): SortedBag<T> {
        var i = 0
        while (i < data.size && data[i] < item) i++
        data.add(i, item)
        return this
    }

    fun min(): T? = data.firstOrNull()

    fun max(): T? = data.lastOrNull()

    val size: Int get() = data.size
}

fun <T> repeatItem(item: T, times: Int): List<T> = List(times) { item }

fun <K, V> invert(m: Map<K, V>): Map<V, K> where V : Any {
    val out = LinkedHashMap<V, K>()
    for ((k, v) in m) out[v] = k
    return out
}

inline fun <reified T> countOf(items: List<Any>): Int {
    var n = 0
    for (x in items) if (x is T) n++
    return n
}

fun <T : Animal> loudest(items: Collection<T>): String? =
    items.maxByOrNull { it.name }?.name?.uppercase()

fun main() {
    val cage = Cage(listOf(Dog("rex"), Dog("ace")))
    val a: Cage<Animal> = cage
    println(a.first())
    println(a.all().size)
    val sink = Sink<Dog>()
    sink.accept(Dog("bo"))
    sink.accept(Dog("mo"))
    println(sink.report())
    val bag = SortedBag<Int>().add(5).add(1).add(9).add(3)
    println("${bag.min()} ${bag.max()} ${bag.size}")
    val words = SortedBag<String>().add("pear").add("apple")
    println(words.min())
    println(repeatItem("ab", 3))
    println(invert(mapOf(1 to "one", 2 to "two")))
    println(countOf<Int>(listOf(1, "a", 2, 3.0)))
    println(countOf<String>(listOf(1, "a", "b")))
    println(loudest(listOf(Dog("zed"), Dog("amy"))))
    println(loudest(emptyList<Dog>()))
}
