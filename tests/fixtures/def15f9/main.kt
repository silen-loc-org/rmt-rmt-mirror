class K(val p: Int, val q: Int = 5) {
    fun g(z: Int = 3, w: String = "w"): String = "$z $w $p $q"
}
fun main() {
    println(K(4).g())
    println(K(4, 9).g(2))
}
