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
    val strings = java.util.ArrayDeque<String>()
    strings.add("x")
    println(look(ints))
    println(name(strings))
    println(sum(ints))
}
