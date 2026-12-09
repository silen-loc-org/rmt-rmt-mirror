fun f(): Int {
    var c = 1
    val g = { c = c + 5 }
    g()
    return c
}

fun main() {
    println(f())
}
