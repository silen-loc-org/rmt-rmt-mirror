inline fun k1(crossinline l: (Int) -> Int): (Int) -> Int {
    val f: (Int) -> Int = { x -> l(x) }
    return f
}
fun main() {
    println(k1 { it + 1 }(2))
}
