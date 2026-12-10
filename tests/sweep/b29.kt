// Star projections and invariant mutable lists: copying with in-projections, reading through List<*>, and a generic cache.
interface Shape {
    fun area(): Double
}

data class Sq(val side: Double) : Shape {
    override fun area(): Double = side * side
}

data class Circ(val r: Double) : Shape {
    override fun area(): Double = 3.0 * r * r
}

class Cache<K : Any, V : Any> {
    private val store = LinkedHashMap<K, V>()
    private var hits = 0
    private var misses = 0

    fun get(key: K, compute: (K) -> V): V {
        val cached = store[key]
        if (cached != null) {
            hits++
            return cached
        }
        misses++
        val v = compute(key)
        store[key] = v
        return v
    }

    fun stats(): String = "hits=$hits misses=$misses size=${store.size}"
}

fun countKinds(items: List<*>): Map<String, Int> {
    val out = LinkedHashMap<String, Int>()
    for (it in items) {
        val k = if (it == null) "null" else it::class.simpleName ?: "anon"
        out[k] = (out[k] ?: 0) + 1
    }
    return out
}

fun fillFrom(dst: MutableList<in Sq>, src: List<Sq>) {
    dst.addAll(src)
}

fun totalArea(shapes: Collection<Shape>): Double = shapes.sumOf { it.area() }

fun firstOrDefault(xs: List<*>, d: Any): Any = xs.firstOrNull() ?: d

fun main() {
    val squares = mutableListOf<Shape>(Sq(1.0))
    fillFrom(squares, listOf(Sq(2.0), Sq(3.0)))
    println(squares.size)
    println(totalArea(squares))

    val anyList: MutableList<Any> = mutableListOf("start")
    fillFrom(anyList, listOf(Sq(4.0)))
    println(anyList.map { it::class.simpleName })

    val mixed: List<*> = listOf(1, "two", null, Circ(1.0), Sq(0.5))
    println(countKinds(mixed))
    println(mixed.filterIsInstance<Shape>().map { it.area() })
    println(firstOrDefault(emptyList<String>(), "fallback"))
    println(firstOrDefault(mixed, 0))

    val cache = Cache<String, Int>()
    val lengths = listOf("aa", "b", "aa", "ccc", "b", "aa").map { s ->
        cache.get(s) { it.length * 10 }
    }
    println(lengths)
    println(cache.stats())

    val shapes: List<Shape> = listOf(Sq(2.0), Circ(2.0))
    println(totalArea(shapes))
    val star: Collection<*> = setOf(1, 2, 2, 3)
    println(star.size)
    val boxes = listOf<MutableList<*>>(mutableListOf(1), mutableListOf("x", 'y'))
    println(boxes.map { it.size })
    println(boxes.sumOf { it.count { e -> e != null } })
}
