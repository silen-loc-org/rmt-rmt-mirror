fun f(): Int {
    var c = 1
    val g = { c += 2 }
    g()
    g()
    c++
    return c
}

fun main() {
    println(f())
}
