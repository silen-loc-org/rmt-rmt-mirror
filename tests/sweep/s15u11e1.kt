// Sweep of row 15u11e1: `println` of a member of a generic class typed by its type argument is unboxed
// (`checkcast Number; intValue`) and printed with `println(I)`.
class Box<T>(val value: T)

fun main() {
    val p = Pair(1, 2)
    println(p.first)
    println(p.second + 1)
    val q = Pair("s", 3)
    println(q.second)
    val b = Box(7)
    println(b.value)
    val l = Pair(true, 4.5)
    println(l.first)
}
