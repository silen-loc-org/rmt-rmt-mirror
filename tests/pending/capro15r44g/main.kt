fun f(): Int {
    var c = 1
    val g = { c }
    return g()
}

fun main() {
    println(f())
}
