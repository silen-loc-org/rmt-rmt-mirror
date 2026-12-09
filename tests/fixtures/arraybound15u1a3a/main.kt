class Box(val k: Int) {
    fun f(i: Int): Int = i + k
}

fun main() {
    val a = Array(3, Box(4)::f)
    println(a.joinToString())
    var bx = Box(2)
    val b = Array(3, bx::f)
    println(b.joinToString())
    val c = IntArray(2, Box(7)::f)
    println(c.size)
}
