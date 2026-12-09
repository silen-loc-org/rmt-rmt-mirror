// `println` of a member of a generic class typed by its type argument (row 15u11e1): kotlinc unboxes the
// erased `Object` (`getFirst; checkcast Number; intValue`) into a temporary and prints it with `println(I)`.
class Box<T>(val value: T)

fun main() {
    val p = Pair(1, 2)
    println(p.first)
    println(p.second)
    val q = Pair("s", 3)
    println(q.second)
    val b = Box(7)
    println(b.value)
    val l = Pair(true, 4.5)
    println(l.first)
    println(l.second)
    val n = Pair(8L, 9)
    println(n.first)
    val m = Pair(1, "x")
    println(m.second)
}
