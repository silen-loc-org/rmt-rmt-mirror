// `for` over `values`, `keys` and `entries` of Java map classes (`LinkedHashMap`, `HashMap`, `TreeMap`), and over an
// `ArrayList`: kotlinc checks the platform `next()` (and `iterator()` of an `ArrayList`) with checkNotNullExpressionValue.
// Over a `Map` or `List` interface there is no check. Element types: `Long` (primitive), `String`, `Entry`.
import java.util.LinkedList
import java.util.TreeMap
import java.util.TreeSet

class Shelf {
    private val counts = LinkedHashMap<String, Long>()
    private val tags = TreeMap<String, Int>()

    fun add(name: String, n: Long) {
        counts[name] = (counts[name] ?: 0L) + n
        tags[name] = name.length
    }

    fun sums(): Long {
        var total = 0L
        for (v in counts.values) total += v
        return total
    }

    fun names(): String {
        val out = StringBuilder()
        for (k in counts.keys) out.append(k).append(';')
        for (t in tags.values) out.append(t)
        for (e in tags.entries) out.append(e.key)
        return out.toString()
    }
}

fun listed(items: ArrayList<String>): String {
    var s = ""
    for (x in items) s += x
    return s
}

fun sets(a: HashSet<String>, b: TreeSet<String>, c: LinkedList<String>): String {
    var s = ""
    for (x in a) s += x
    for (x in b) s += x
    for (x in c) s += x
    return s
}

fun viaMap(m: Map<String, Long>): Long {
    var total = 0L
    for (v in m.values) total += v
    return total
}

fun main() {
    val shelf = Shelf()
    shelf.add("apple", 3L)
    shelf.add("pear", 5L)
    shelf.add("apple", 4L)
    println(shelf.sums())
    println(shelf.names())
    println(listed(arrayListOf("a", "bc")))
    println(viaMap(mapOf("x" to 1L, "y" to 2L)))
    println(sets(hashSetOf("h"), TreeSet(listOf("t")), LinkedList(listOf("l"))))
}
