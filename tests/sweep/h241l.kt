class Box<T>(val item: T) {
    fun <R> map(f: (T) -> R): Box<R> = Box(f(item))

    override fun toString(): String = "Box($item)"
}

class SortedStack<T : Comparable<T>> {
    private val data = ArrayList<T>()

    fun push(x: T) {
        data.add(x)
        data.sort()
    }

    fun pop(): T? = if (data.isEmpty()) null else data.removeAt(data.size - 1)

    fun peek(): T? = data.lastOrNull()

    val size: Int get() = data.size
}

fun <T : Comparable<T>> maxOf3(a: T, b: T, c: T): T {
    var best = a
    if (b > best) best = b
    if (c > best) best = c
    return best
}

fun <T> pairUp(xs: List<T>): List<Pair<T, T>> {
    val out = mutableListOf<Pair<T, T>>()
    var i = 0
    while (i + 1 < xs.size) {
        out.add(xs[i] to xs[i + 1])
        i += 2
    }
    return out
}

fun <K, V : Any> indexBy(items: List<V>, key: (V) -> K): Map<K, V> {
    val m = LinkedHashMap<K, V>()
    for (it in items) m[key(it)] = it
    return m
}

fun <T> sumAll(vararg xs: T, zero: T, add: (T, T) -> T): T {
    var acc = zero
    for (x in xs) acc = add(acc, x)
    return acc
}

fun <T : Number> average(xs: Collection<T>): Double {
    if (xs.isEmpty()) return 0.0
    var s = 0.0
    for (x in xs) s += x.toDouble()
    return s / xs.size
}

fun main() {
    val b = Box(21).map { it * 2 }.map { "answer $it" }
    println(b)
    println(Box(listOf(1, 2)).item.size)

    val stack = SortedStack<String>()
    for (w in listOf("pear", "apple", "fig")) stack.push(w)
    println("size=${stack.size} peek=${stack.peek()}")
    println(stack.pop())
    println(stack.pop())
    println(stack.size)

    println(maxOf3(3, 9, 4))
    println(maxOf3("b", "a", "c"))
    println(pairUp(listOf('a', 'b', 'c', 'd', 'e')))
    val byId = indexBy(listOf("ab", "cde")) { it.length }
    println(byId.keys)
    println(sumAll(1, 2, 3, zero = 0, add = { x, y -> x + y }))
    println(sumAll("a", "b", zero = "", add = { x, y -> x + y }))
    println(average(listOf(1, 2, 4)))
    println(average(setOf(2.5, 3.5)))
    println(average(emptyList<Int>()))
}
