fun g(a: Int): Int = a
fun h(a: Int) {
    println(1); g(2)
    g(1); println(2)
    println(3); val b = 2
    val c = 2; g(c)
    g(a); g(a)
    println(a); a + 1
}
fun main() {
    h(1)
}
