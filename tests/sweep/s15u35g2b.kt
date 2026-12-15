// Row 15u35g2b: unbound and bound references to member functions with primitive parameters and results
// (`Box::sz`, `Box::ret`, `Box::prim2`, `b::sz`) are classes of their own, as kotlinc writes them.
class Box(val base: Int) {
    fun sz(k: Int): Int = k + base
    fun ret(): Int = base
    fun obj(k: String): String = k + base
    fun prim2(a: Int, b: Long): Long = a + b + base
}

fun main() {
    val b = Box(10)
    val u1: (Box, Int) -> Int = Box::sz
    val u2: (Box) -> Int = Box::ret
    val u3: (Box, String) -> String = Box::obj
    val u4: (Box, Int, Long) -> Long = Box::prim2
    val u5: (Int) -> Int = b::sz
    println(u1(b, 5))
    println(u2(b))
    println(u3(b, "x"))
    println(u4(b, 1, 2L))
    println(u5(3))
    println(listOf(1, 2, 3).map { u5(it) })
}
