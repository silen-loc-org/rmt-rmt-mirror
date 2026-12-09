fun f(b: Boolean) {
    if (b) run { 4 }
    println("done")
}

fun main() {
    f(true)
    f(false)
}
