import java.util.Optional
import java.util.concurrent.ConcurrentHashMap

fun add(a: Int, b: Int): Int = a + b

fun cmp(a: String, b: String): Int = a.length - b.length

fun isLong(s: String): Boolean = s.length > 2

fun mergeAdd(): Int? {
    val m = ConcurrentHashMap<String, Int>()
    m.put("k", 1)
    return m.merge("k", 1, ::add)
}

fun main() {
    println(mergeAdd())
    val l = mutableListOf("ccc", "a", "bb")
    l.sortWith(::cmp)
    println(l)
    val c = mutableListOf("bb", "a")
    java.util.Collections.sort(c, ::cmp)
    println(c)
    println(Optional.of("abcd").filter(::isLong).get())
    val r = mutableListOf("ab", "abcd")
    r.removeIf(::isLong)
    println(r)
}
