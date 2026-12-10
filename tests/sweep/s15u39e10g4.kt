class Box(val base: Int) {
    fun sz(k: Int): Int = k + base
}
fun main() {
    val b = Box(10)
    val u: (Box, Int) -> Int = Box::sz
    println(u(b, 5))
}
