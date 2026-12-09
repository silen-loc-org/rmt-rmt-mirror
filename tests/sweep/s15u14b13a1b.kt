// Row 15u14b13a1b: the members of a JDK 21 `List` that Kotlin's `List` hides (`reversed`, `getFirst`,
// `getLast`) resolve to the stdlib extensions; the ones Kotlin shows (`removeFirst`, `addLast`, ...) on
// `MutableList` are the JDK members.
fun main() {
    val list = listOf(1, 2, 3)
    println(list.reversed())
    println(list.first())
    println(list.last())
    val a = arrayListOf(4, 5, 6)
    println(a.reversed())
    val m = mutableListOf(1, 2, 3)
    println(m.reversed())
    println(m.removeFirst())
    println(m.removeLast())
    m.addFirst(9)
    m.addLast(8)
    println(m)
    println(m.reversed().first())
}
