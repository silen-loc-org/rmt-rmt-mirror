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
}
