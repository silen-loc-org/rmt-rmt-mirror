import java.util.NavigableMap
import java.util.SortedMap
import java.util.TreeMap

class Q {
    fun a(m: SortedMap<String, Long>) { for (v in m.values) println(v) }
    fun b(m: SortedMap<String, Long>) { for (v in m.values) { println(v); println(v) } }
    fun c(m: SortedMap<String, Long>) { for (v in m.values) println(v + 1L) }
    fun d(m: NavigableMap<String, Double>) { for (v in m.values) println(v) }
    fun e(m: Map<String, Long>) { for (v in m.values) println(v) }
    fun f(m: TreeMap<String, Double>) { for (v in m.values) println(v) }
}

fun main() {
    val m = TreeMap<String, Long>()
    m["a"] = 1L
    Q().a(m)
    println(Q().e(m))
}
