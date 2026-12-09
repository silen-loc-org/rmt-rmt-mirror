fun f(): Int {
    var c = 1
    val g = { c }
    c = 5
    return g()
}

fun main() {
    println(f())
}
