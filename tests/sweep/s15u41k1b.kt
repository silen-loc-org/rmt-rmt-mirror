// `getOrElse` with a lambda of a constant body and of a call body, as a `val` initializer and as an argument
// (row 15u41k1b): the erased `Int` and `String` results are cast after the expansion.
class R {
    val xs: List<Int> = listOf(1, 2)
    fun a(): Int {
        val c = xs.getOrElse(3) { 7 }
        return c
    }
    fun b(): Int {
        val d = xs.getOrElse(3) { xs.size }
        return d
    }
}

fun main() {
    val xs = listOf(1, 2)
    val c = xs.getOrElse(3) { 7 }
    println(c)
    println(xs.getOrElse(3) { 8 })
    val s = listOf("a").getOrElse(4) { "z" }
    println(s)
    println(R().a() + R().b())
}
