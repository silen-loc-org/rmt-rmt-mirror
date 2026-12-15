// A platform local returned for a non-null type: checked with checkNotNull before its load, then unboxed or returned.
fun look(q: java.util.ArrayDeque<Int>): Int {
    val node = q.poll()
    return node
}

fun name(q: java.util.ArrayDeque<String>): String {
    val s = q.poll()
    return s
}

fun sum(q: java.util.ArrayDeque<Int>): Int {
    val node = q.poll()
    return node + 1
}

fun main() {
    val ints = java.util.ArrayDeque<Int>()
    ints.add(3)
    ints.add(4)
    val strings = java.util.ArrayDeque<String>()
    strings.add("x")
    println(look(ints))
    println(sum(ints))
    println(name(strings))
    try {
        println(look(java.util.ArrayDeque<Int>()))
    } catch (e: NullPointerException) {
        println("npe")
    }
}
