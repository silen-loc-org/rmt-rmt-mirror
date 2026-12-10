inline fun k7(): (Int) -> Unit {
    val f: (Int) -> Unit = { x -> println(x) }
    return f
}
fun main() {
    k7()(3)
}
