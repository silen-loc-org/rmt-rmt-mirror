inline fun k4(): () -> Int {
    val f: () -> Int = { 7 }
    return f
}
inline fun k5(): (Int) -> Boolean {
    val f: (Int) -> Boolean = { x -> x > 1 }
    return f
}
fun main() {
    println(k4()())
    println(k5()(2))
}
