fun f(b: Boolean) {
    var x = 0
    if (b) { run { x = 4 } }
    println(x)
}

fun main() {
    f(true)
    f(false)
}
