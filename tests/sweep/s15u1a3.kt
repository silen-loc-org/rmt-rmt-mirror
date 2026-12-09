class Box(val k: Int) {
    fun f(i: Int): Int = i * k
}

fun main() {
    val bx = Box(5)
    val a = Array(4, bx::f)
    println(a[3])
}
