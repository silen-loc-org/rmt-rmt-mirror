fun <T> id(x: T): T = x

fun pick(t: java.util.TreeMap<Int, Int>, l: java.util.ArrayList<Int>): Any =
    listOf(l.get(0), t.get(1)) to id(t.firstKey())

fun shown(q: java.util.ArrayDeque<Int>): List<Any> {
    val out = ArrayList<Any>()
    while (!q.isEmpty()) {
        val node = q.poll()
        out.add(id(node))
        out.add(listOf(q.size, id(node + 1)))
    }
    return out
}

fun main() {
    val t = java.util.TreeMap<Int, Int>()
    t[1] = 2
    t[3] = 4
    val l = java.util.ArrayList<Int>()
    l.add(7)
    println(pick(t, l))
    println(id(l.get(0)))
    println(shown(java.util.ArrayDeque<Int>(listOf(5, 6))))
    val a: Any = id(l.get(0))
    println(a)
}
