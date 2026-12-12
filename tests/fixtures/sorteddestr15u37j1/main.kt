import java.util.NavigableMap
import java.util.SortedMap
import java.util.TreeMap

class Q {
    fun a(m: SortedMap<String, Int>) { for ((k, v) in m) println(v) }
    fun b(m: SortedMap<String, Int>) { for ((k, v) in m) { println(v); println(v) } }
    fun c(m: SortedMap<String, Int>) { for ((k, v) in m) println(v + 1) }
    fun d(m: NavigableMap<String, Long>) { for ((k, v) in m) println(v) }
    fun e(m: SortedMap<String, Double>) { for ((k, v) in m) println(v) }
    fun g(m: TreeMap<String, Int>) { for ((k, v) in m) println(v) }
    fun h(m: NavigableMap<String, Int>) { for ((k, v) in m) println("$k=$v") }
    fun i(m: SortedMap<String, Int>) { for ((k, _) in m) println(k) }
}

fun main() {
    val m = TreeMap<String, Int>()
    m["a"] = 1
    m["b"] = 2
    Q().a(m)
    Q().b(m)
    Q().c(m)
    Q().g(m)
    Q().h(m)
    Q().i(m)
    val l = TreeMap<String, Long>()
    l["x"] = 5L
    Q().d(l)
    val dd = TreeMap<String, Double>()
    dd["y"] = 1.5
    Q().e(dd)
}
