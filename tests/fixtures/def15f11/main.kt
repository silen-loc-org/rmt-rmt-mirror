val base = 10
fun f(a: Int, b: Int = a + 1, c: Int = base * 2): Int = a + b + c
class K(val p: Int, val q: Int = p + 1) {
    fun g(z: Int = p * 2): String = "$z $p $q"
}
fun main() {
    println(f(1))
    println(f(1, c = 3))
    println(K(4).g())
    println(K(4, q = 9).g(1))
}
