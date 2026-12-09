fun f(): String {
    var s = "a"
    val g = { s = s + "b" }
    g()
    return s
}

fun main() {
    println(f())
}
