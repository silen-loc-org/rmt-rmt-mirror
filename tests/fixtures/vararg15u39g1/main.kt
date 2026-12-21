fun pick(t: java.util.TreeMap<Int, Int>, l: java.util.ArrayList<Int>): Any =
    listOf(l.get(0), t.get(1))

fun two(l: java.util.ArrayList<Int>): Any = listOf(l.get(0), 2)

fun main() {
    val t = java.util.TreeMap<Int, Int>()
    t[1] = 2
    t[3] = 4
    val l = java.util.ArrayList<Int>()
    l.add(7)
    println(pick(t, l))
    println(two(l))
    println(listOf(t.firstKey(), l.get(0)))
}
