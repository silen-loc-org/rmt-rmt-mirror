fun f(a: Int, b: Int = 2, c: String = "x"): String = "$a $b $c"
class K(val p: Int, val q: Int = 5) {
    fun g(z: Int = 3, w: String = "w"): String = "$z $w $p $q"
}
fun main() {
    println(f(1, c = "y"))
    println(f(b = 5, a = 1))
    println(K(4).g(w = "h"))
    println(K(4, q = 9).g())
}
