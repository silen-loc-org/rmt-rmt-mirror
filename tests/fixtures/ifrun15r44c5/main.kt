fun f(b: Boolean): Int {
    var x = 0
    if (b) run { x++ } else run { x-- }
    return x
}

fun main() {
    println(f(true))
    println(f(false))
}
